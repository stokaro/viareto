//! Ties the application to a shell and to the system.
//!
//! Four kinds of threads: the shell's own, which only passes signals on; the
//! application's, which takes one message after the other; one for each job,
//! so that a slow short link holds up neither a menu nor another link; and one
//! that looks at what the user copies, while an option needs it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use viareto_core::copied;
use viareto_core::event::{Event, Listener};
use viareto_core::feature::Platform;
use viareto_core::ports::{HeldKeys as _, NoAutomations, PortError, Ports, ProcessClock};
use viareto_core::request::Source;
use viareto_core::settings;
use viareto_script::Scripts;
use viareto_system::handover::{Click, Resident};
use viareto_system::store::FileStore;
use viareto_system::{Disk, LoginItem, Registrar, System, Web};
use viareto_ui_model::{Shell, Signal};

use crate::app::{App, Effect, Message};
use crate::work::{self, Arrival, Desk, Job, Outcome};

/// How long a change that the user makes in the system may take to show.
const WAKE: Duration = Duration::from_secs(2);

/// How often Viareto looks whether the user copied something, while an option
/// needs it. Copying and pasting by hand takes longer than this.
const LOOK: Duration = Duration::from_millis(400);

/// The way into the application's thread.
#[derive(Clone)]
pub struct Inbox(Sender<Message>);

impl Inbox {
    /// Passes on what the shell says. It does not wait.
    pub fn signal(&self, signal: Signal) {
        let keys = System::default().held();
        // The application has ended when nobody listens.
        let _ = self.0.send(Message::Signal(signal, keys));
    }

    /// Takes over the clicks of programs that the system starts.
    pub fn listen(&self, resident: Resident) {
        let inbox = self.0.clone();
        thread::spawn(move || {
            let why = resident.run(move |click| {
                let _ = inbox.send(match click.links.is_empty() {
                    true => Message::SettingsChanged,
                    false => Message::Arrived(arrival(&click)),
                });
            });
            eprintln!("viareto: links from other programs do not arrive any more: {why}");
        });
    }
}

fn arrival(click: &Click) -> Arrival {
    Arrival {
        texts: click.links.clone(),
        channel: click.channel,
        keys: click.keys(),
        source: Source::Unknown("the link came through a program of Viareto".to_owned()),
        force: click.force.clone(),
    }
}

/// Starts the application's thread. It ends the program through the shell.
pub fn start<S: Shell + Clone + Send + 'static>(
    store: FileStore,
    platform: Platform,
    shell: S,
) -> Inbox {
    let (sender, receiver) = channel();
    let inbox = Inbox(sender.clone());
    thread::spawn(move || {
        serve(
            App::new(store, Box::new(System::default()), platform),
            platform,
            &shell,
            &sender,
            &receiver,
        )
    });
    inbox
}

fn serve<S: Shell>(
    mut app: App<FileStore>,
    platform: Platform,
    shell: &S,
    sender: &Sender<Message>,
    receiver: &Receiver<Message>,
) {
    let mut next = None;
    let mut tidier = Tidier::default();
    while let Some(message) = next.take().or_else(|| receiver.recv().ok()) {
        let message = match message {
            // A script can write many lines at once. The log is drawn once
            // for all of them, so that nothing else waits.
            Message::Logged(mut events) => {
                while next.is_none()
                    && let Ok(more) = receiver.try_recv()
                {
                    match more {
                        Message::Logged(more) => events.extend(more),
                        other => next = Some(other),
                    }
                }
                Message::Logged(events)
            }
            other => other,
        };
        for effect in app.handle(message) {
            match effect {
                Effect::Show(frame) => shell.show(&frame),
                Effect::Hide(surface) => shell.hide(surface),
                Effect::Do(job) => start_job(job, platform, sender.clone()),
                Effect::Claim => {
                    if !shell.claim_links() {
                        start_job(Job::Register, platform, sender.clone());
                    }
                }
                Effect::Wake => {
                    let sender = sender.clone();
                    thread::spawn(move || {
                        thread::sleep(WAKE);
                        let _ = sender.send(Message::Woke);
                    });
                }
                Effect::Tidy(options) => tidier.set(options),
                Effect::Listen(shortcuts) => shell.listen(&shortcuts),
                Effect::OpenMenu => shell.open_menu(),
                Effect::Tell(message) => eprintln!("viareto: {message}"),
                Effect::Quit => {
                    shell.quit();
                    return;
                }
            }
        }
    }
}

/// The thread that changes what the user copies. It is there while one of the
/// options is on.
#[derive(Default)]
struct Tidier(Option<Sender<settings::Clipboard>>);

impl Tidier {
    fn set(&mut self, options: settings::Clipboard) {
        // The thread ends when the sender is gone.
        let running = self.0.take().filter(|_| options.is_used());
        if !options.is_used() {
            return;
        }
        let sender = running.unwrap_or_else(|| {
            let (sender, receiver) = channel();
            thread::spawn(move || {
                if let Err(why) = tidy(&receiver) {
                    eprintln!("viareto: copied links stay as they are: {why}");
                }
            });
            sender
        });
        // Nobody listens when the clipboard cannot be watched.
        let _ = sender.send(options);
        self.0 = Some(sender);
    }
}

fn tidy(receiver: &Receiver<settings::Clipboard>) -> Result<(), PortError> {
    let mut copies = viareto_system::copies()?;
    let mut options = settings::Clipboard::default();
    let mut last_problem = None;
    loop {
        match receiver.recv_timeout(LOOK) {
            Ok(new) => options = new,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let result = copies.tidy(&|text| copied::tidy(text, &options));
        let problem = result.err().map(|error| error.to_string());
        if let Some(problem) = &problem
            && last_problem.as_ref() != Some(problem)
        {
            eprintln!("viareto: the clipboard cannot be used: {problem}");
        }
        last_problem = problem;
    }
}

/// The way from a job to the log.
struct Reports(Sender<Message>);

impl Listener for Reports {
    fn event(&self, event: Event) {
        let _ = self.0.send(Message::Logged(vec![event]));
    }
}

fn start_job(job: Job, platform: Platform, sender: Sender<Message>) {
    thread::spawn(move || {
        let reports = Reports(sender.clone());
        // The application counts the answers, so a job that breaks has one
        // as well.
        let outcome = catch_unwind(AssertUnwindSafe(|| run(job, platform, &reports)))
            .unwrap_or_else(|_| {
                Outcome::Done(Err(
                    "Viareto made a mistake. The link may not be open.".to_owned()
                ))
            });
        let _ = sender.send(Message::Done(outcome));
    });
}

fn run(job: Job, platform: Platform, reports: &Reports) -> Outcome {
    let system = System::default();
    let program = std::env::current_exe().unwrap_or_default();
    let login_item = LoginItem::new(program.clone());
    let desk = Desk {
        ports: Ports {
            catalog: &system,
            launcher: &system,
            automations: &NoAutomations,
            session: &system,
            network: &Web::default(),
            scripts: &Scripts,
            clock: &ProcessClock::default(),
        },
        clipboard: &system,
        files: &Disk,
        registration: &Registrar::new(program),
        startup: &login_item,
        platform,
        listener: reports,
    };
    work::run(job, desk)
}

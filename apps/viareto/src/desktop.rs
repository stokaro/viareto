//! Ties the application to a shell and to the system.
//!
//! Four kinds of threads: the shell's own, which only passes signals on; the
//! application's, which takes one message after the other; one for each job
//! and each question to the desktop, so that a slow short link holds up neither
//! a menu nor another link; and one that looks at what the user copies, while
//! an option needs it.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, SystemTime};

use viareto_core::copied;
use viareto_core::event::{Event, Listener};
use viareto_core::feature::Platform;
use viareto_core::ports::{
    Availability, Calendar, DesktopKeys, HeldKeys, KeyNews, PortError, Ports, ProcessClock,
    SourceApps as _,
};
use viareto_core::request::{Confidence, Keys, Source};
use viareto_core::say;
use viareto_core::settings;
use viareto_core::went::GATHER;
use viareto_script::Scripts;
use viareto_system::handover::{About, Click, Door, Resident};
use viareto_system::store::{FileStore, Shared};
use viareto_system::{Disk, Hosts, LoginItem, Registrar, Surroundings, System, Web};
use viareto_ui_model::{self as ui, Shell, Signal};

use crate::app::{App, Effect, KeysWish, Message, Said};
use crate::click;
use crate::pages::{Noting, PAGES};
use crate::work::{self, Arrival, Desk, Job, Outcome};

/// How long a change that the user makes in the system may take to show.
const WAKE: Duration = Duration::from_secs(2);

/// How long a change on another computer may take to show, once it is in the
/// folder.
const LOOK: Duration = Duration::from_secs(15);

/// How long a click that was on its way may take when the application ends.
const LAST: Duration = Duration::from_millis(100);

/// How long a change of the default browser may take. A desktop and the user
/// change http and https one after the other.
const SETTLE: Duration = Duration::from_secs(2);

const NO_KEYS: Availability<Keys> = Availability::Available(Keys::NONE);

/// The way into the application's thread.
#[derive(Clone)]
pub struct Inbox(Sender<Message>);

impl Inbox {
    /// Passes on what the shell says. It does not wait.
    pub fn signal(&self, signal: Signal) {
        #[cfg(target_os = "macos")]
        if let Signal::CameForward(id) = &signal {
            viareto_system::came_forward(id);
            return;
        }
        let keys = keys_for(&signal, &System::default());
        // The application has ended when nobody listens.
        let _ = self.0.send(Message::Signal(with_sender(signal), keys));
    }

    /// Takes the click that started this program.
    #[cfg(not(target_os = "macos"))]
    pub fn take(&self, click: &Click) {
        let _ = self.0.send(message(click));
    }

    /// Takes over the clicks of programs that the system starts.
    fn listen(&self, resident: Resident) {
        let inbox = self.0.clone();
        let questions = self.0.clone();
        let resident = resident.asked(move |question, asker| {
            PAGES.answer(question, &asker, &questions);
        });
        thread::spawn(move || {
            let why = resident.run(move |click| {
                let _ = inbox.send(message(&click));
            });
            crate::report(&[say!("start-not-listening", why = why.to_string())]);
        });
    }
}

/// Only link arrivals, selections and menu commands can use the keyboard
/// state. Asking the system can block the shell even before its first draw.
fn keys_for(signal: &Signal, keyboard: &dyn HeldKeys) -> Availability<Keys> {
    match signal {
        Signal::Arrived(_)
        | Signal::Selected(_)
        | Signal::Used(ui::Event {
            surface: ui::Surface::TrayMenu,
            action: ui::Action::Used(_, ui::Change::Pressed(_)),
            ..
        }) => keyboard.held(),
        Signal::WithToken(_, signal) => keys_for(signal, keyboard),
        _ => NO_KEYS,
    }
}

fn message(click: &Click) -> Message {
    let message = match click.about {
        About::Links => Message::Arrived(arrival(click)),
        About::Settings => Message::SettingsChanged,
        About::Start => Message::Signal(Signal::Reopened, click.keys()),
    };
    with_token(click.activation_token.clone(), message)
}

/// Puts the app in the place of a process, which can be gone soon.
pub fn with_sender(signal: Signal) -> Signal {
    match signal {
        Signal::Arrived(mut arrived) => {
            if let ui::Sender::Process(process) = arrived.sender {
                let system = System::default();
                let source = system.source(Some(process));
                arrived.clicked |= system.is_awaited(Some(process), &source);
                arrived.sender = match source {
                    Source::Known(app) => ui::Sender::App {
                        id: app.id.to_string(),
                        name: app.name,
                        is_certain: app.confidence == Confidence::Certain,
                    },
                    Source::Unknown(why) => ui::Sender::Unknown(why),
                };
            }
            Signal::Arrived(arrived)
        }
        Signal::WithToken(token, signal) => {
            Signal::WithToken(token, Box::new(with_sender(*signal)))
        }
        signal => signal,
    }
}

fn with_token(token: Option<String>, message: Message) -> Message {
    match token {
        Some(token) => Message::WithToken(token, Box::new(message)),
        None => message,
    }
}

fn arrival(click: &Click) -> Arrival {
    Arrival {
        texts: click.links.clone(),
        channel: click.channel,
        keys: click.keys(),
        source: click.source.clone(),
        force: click.force.clone(),
        clicked: click.is_awaited,
        held: None,
    }
}

/// Starts the application's thread. It ends the program through the shell.
pub fn start<S: Shell + Clone + Send + 'static>(
    store: FileStore,
    shell: S,
    resident: Resident,
) -> Inbox {
    let platform = viareto_system::host().expect("a shell is for one of the platforms");
    let (sender, receiver) = channel();
    let inbox = Inbox(sender.clone());
    #[cfg(all(target_os = "macos", not(sells)))]
    let resident = resident.answering(crate::calls::answer);
    #[cfg(sells)]
    let resident = {
        let sender = sender.clone();
        resident.answering(move |call| {
            crate::calls::answer_within(call, |target| sale::may_open(&sender, target))
        })
    };
    let door = resident.door();
    inbox.listen(resident);
    watch_role(sender.clone());
    viareto_system::watch_front();
    let watcher = sender.clone();
    viareto_system::watch_focus_sessions(move |is_on| {
        let _ = watcher.send(Message::FocusSession(is_on));
    });
    // What was bought earlier is in the queue before the first click is.
    #[cfg(sells)]
    sale::open(sender.clone());
    #[cfg(paddle)]
    renewal::open(sender.clone());
    thread::spawn(move || {
        #[cfg_attr(not(sells), expect(unused_mut, reason = "nobody sells this build"))]
        let mut app = App::new(
            store.clone(),
            Box::new(calendar()),
            Box::new(System::default()),
            platform,
        );
        #[cfg(sells)]
        app.sell();
        #[cfg(paddle)]
        app.update_itself();
        serve(app, &store, platform, &shell, &door, &sender, &receiver)
    });
    inbox
}

/// The purchase adapter for this edition.
#[cfg(sells)]
pub mod sale {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::mpsc::{Sender, channel};
    use std::time::{Duration, SystemTime};

    use viareto_core::target::Target;
    use viareto_platform_macos::store::{self, Heard};

    use crate::app::Message;
    use crate::edition::Edition;
    use crate::edition::trial::Event;
    use crate::shop::{Answer, News, Wish};

    /// What the store said the last time, for a program that only opens one link
    /// and does not wait for it. To be called on the main thread.
    pub fn known(now: SystemTime) -> Edition {
        let edition = Rc::new(Cell::new(Edition::SOLD));
        let heard = Rc::clone(&edition);
        store::open(move |news| {
            if let Heard::Access { owns, trial } = news {
                let next = heard.get().purchased(owns);
                heard.set(match trial {
                    Some(start) => next.step(Event::Verified(start), now),
                    None => next,
                });
            }
        });
        edition.get()
    }

    pub fn open(sender: Sender<Message>) {
        store::open(move |heard| {
            let news = match heard {
                Heard::Access { owns, trial } => News::Access { owns, trial },
                Heard::Price(price) => News::Price(price),
                Heard::NoPrice(why) => News::NoPrice(why),
                Heard::Done => News::Answer(Answer::Done),
                Heard::Canceled => News::Answer(Answer::Canceled),
                Heard::Approval => News::Answer(Answer::Approval),
                Heard::Nothing => News::Answer(Answer::Nothing),
                Heard::Failed(why) => News::Answer(Answer::Failed(why)),
            };
            // The application has ended when nobody listens.
            let _ = sender.send(Message::Store(news));
        });
    }

    /// The application never waits for the store, so it answers at once. Without
    /// an answer it is about to end, and the free mode is the careful one.
    const SOON: Duration = Duration::from_secs(5);

    pub fn may_open(sender: &Sender<Message>, target: Option<Target>) -> bool {
        let (answer, answered) = channel();
        sender.send(Message::MayOpen(target, answer)).is_ok()
            && answered.recv_timeout(SOON).unwrap_or(false)
    }

    pub fn ask(wish: Wish) {
        store::ask(match wish {
            Wish::Price => store::Wish::Price,
            Wish::Trial => store::Wish::Trial,
            Wish::Buy => store::Wish::Buy,
            Wish::Restore => store::Wish::Restore,
        });
    }
}

/// The updater of the edition from the website.
#[cfg(paddle)]
mod renewal {
    use std::sync::mpsc::Sender;

    use viareto_platform_macos::updates::{self, Heard};

    use crate::app::Message;
    use crate::updates::{News, Wish};

    pub fn open(sender: Sender<Message>) {
        updates::open(move |heard| {
            let news = match heard {
                Heard::Checks { automatic, last } => News::Checks { automatic, last },
                Heard::Available(version) => News::Available(version),
                Heard::Settled => News::Settled,
                Heard::Failed(why) => News::Failed(why),
            };
            // The application has ended when nobody listens.
            let _ = sender.send(Message::Updater(news));
        });
    }

    pub fn ask(wish: Wish) {
        updates::ask(match wish {
            Wish::Check => updates::Wish::Check,
            Wish::Automatic(on) => updates::Wish::Automatic(on),
        });
    }
}

/// Lets the application look when another app may have become the default
/// browser.
fn watch_role(sender: Sender<Message>) {
    thread::spawn(move || {
        let watch = || {
            let mut changes = viareto_system::role_changes()?;
            loop {
                changes.wait()?;
                thread::sleep(SETTLE);
                if sender.send(Message::RoleChanged).is_err() {
                    return Ok(());
                }
            }
        };
        let result: Result<(), PortError> = watch();
        if let Err(why) = result {
            crate::report(&[say!("start-role", why = why.to_string())]);
        }
    });
}

#[cfg(not(target_os = "linux"))]
fn calendar() -> impl Calendar {
    System::default()
}

/// The language settings belong to the library of the windows on Linux.
#[cfg(target_os = "linux")]
fn calendar() -> impl Calendar {
    struct Language;

    impl Calendar for Language {
        fn now(&self) -> SystemTime {
            SystemTime::now()
        }

        fn day(&self, at: SystemTime) -> String {
            crate::start::shell::day(
                at,
                self.now(),
                || say!("day-today"),
                || say!("day-yesterday"),
            )
        }

        fn time(&self, at: SystemTime, with_seconds: bool) -> String {
            crate::start::shell::time(at, with_seconds)
        }
    }

    Language
}

fn serve<S: Shell>(
    mut app: App<FileStore>,
    store: &FileStore,
    platform: Platform,
    shell: &S,
    door: &Door,
    sender: &Sender<Message>,
    receiver: &Receiver<Message>,
) {
    let mut next = None;
    let tidier = Tidier::default();
    let keys = KeyDesk {
        desk: Arc::default(),
        sender: sender.clone(),
    };
    if viareto_system::desktop_assigns_keys() {
        app.leave_keys_to_desktop();
    }
    let mut token = None;
    let mut is_over = false;
    let mut is_closed = false;
    loop {
        let message = match next.take() {
            Some(message) => Some(message),
            None if is_over => receiver.recv_timeout(LAST).ok(),
            None => receiver.recv().ok(),
        };
        let Some(message) = message else { break };
        // The application says it again when it still has to end after this.
        is_over = false;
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
                Effect::Pass(passed) => token = Some(passed),
                Effect::Show(mut frame) => {
                    frame.is_rtl = viareto_core::text::language().is_rtl;
                    if let Some(token) = token.take() {
                        shell.pass(&token);
                    }
                    shell.show(&frame);
                }
                Effect::Hide(surface) => shell.hide(surface),
                Effect::Prepare(picker) => shell.prepare(&picker),
                Effect::Do(job) => {
                    start_job(job, token.take(), platform, store.clone(), sender.clone());
                }
                Effect::Claim => {
                    if !shell.claim_links() {
                        start_job(Job::Register, None, platform, store.clone(), sender.clone());
                    }
                }
                Effect::GiveBack { path, successors } => {
                    if !path.is_some_and(|path| shell.give_links_to(&path)) {
                        let job = Job::GiveBack(successors);
                        start_job(job, None, platform, store.clone(), sender.clone());
                    }
                }
                Effect::AskForNotices => shell.ask_for_notices(),
                Effect::Notify(notice) => shell.notify(&notice),
                Effect::Withdraw(notice) => shell.withdraw(&notice),
                Effect::Wake => {
                    let sender = sender.clone();
                    thread::spawn(move || {
                        thread::sleep(WAKE);
                        let _ = sender.send(Message::Woke);
                    });
                }
                Effect::Gather => {
                    let sender = sender.clone();
                    thread::spawn(move || {
                        thread::sleep(GATHER);
                        let _ = sender.send(Message::Gathered);
                    });
                }
                Effect::LookLater => {
                    let sender = sender.clone();
                    thread::spawn(move || {
                        thread::sleep(LOOK);
                        let _ = sender.send(Message::Look);
                    });
                }
                Effect::Tick(number, wait) => {
                    let sender = sender.clone();
                    thread::spawn(move || {
                        thread::sleep(wait);
                        let _ = sender.send(Message::Ticked(number));
                    });
                }
                Effect::Tidy(options) => tidier.set(options),
                Effect::Listen(shortcuts) => shell.listen(&shortcuts),
                Effect::AskDesktop(wish) => keys.ask(wish, token.take()),
                Effect::OpenMenu => {
                    if let Some(token) = token.take() {
                        shell.pass(&token);
                    }
                    shell.open_menu();
                }
                Effect::Size(sizes) => shell.size(&sizes),
                Effect::Say(surface, words) => shell.say(surface, &words),
                Effect::Tell(message) => crate::report(&[message]),
                #[cfg(sells)]
                Effect::AskStore(wish) => sale::ask(wish),
                // Only this build has a store. The tests have none.
                #[cfg(all(test, not(sells)))]
                Effect::AskStore(_) => {}
                #[cfg(paddle)]
                Effect::AskUpdater(wish) => renewal::ask(wish),
                #[cfg(all(test, not(paddle)))]
                Effect::AskUpdater(_) => {}
                Effect::Quit => {
                    is_over = true;
                    // From now on a click starts a program of its own. One
                    // that is on its way still opens here.
                    if !is_closed {
                        is_closed = true;
                        door.close();
                        shell.close();
                    }
                }
            }
        }
    }
    viareto_system::end_watch();
    shell.quit();
}

/// The thread that changes what the user copies. It starts with the first of
/// the options and ends after the last one is off.
#[derive(Clone, Default)]
struct Tidier(Arc<Mutex<Wanted>>);

#[derive(Default)]
struct Wanted {
    options: settings::Clipboard,
    has_thread: bool,
}

impl Tidier {
    fn wanted(&self) -> MutexGuard<'_, Wanted> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn set(&self, options: settings::Clipboard) {
        let mut wanted = self.wanted();
        wanted.options = options;
        if !wanted.options.is_used() || wanted.has_thread {
            return;
        }
        wanted.has_thread = true;
        let tidier = self.clone();
        thread::spawn(move || {
            if let Err(why) = tidier.run() {
                crate::report(&[say!("start-clipboard", why = why.to_string())]);
                tidier.wanted().has_thread = false;
            }
        });
    }

    /// The options, or `None` when the thread has to end.
    fn options(&self) -> Option<settings::Clipboard> {
        let mut wanted = self.wanted();
        wanted.has_thread = wanted.options.is_used();
        wanted.has_thread.then(|| wanted.options.clone())
    }

    fn run(&self) -> Result<(), PortError> {
        let mut copies = viareto_system::copies()?;
        let mut last_problem = None;
        loop {
            copies.wait()?;
            // Without an option nobody looks at what was copied.
            let Some(options) = self.options() else {
                return Ok(());
            };
            let result = copies.tidy(&|text| copied::tidy(text, &options));
            let problem = result.err().map(|error| error.to_string());
            if let Some(problem) = &problem
                && last_problem.as_ref() != Some(problem)
            {
                crate::report(&[say!("start-copy", why = problem)]);
            }
            last_problem = problem;
        }
    }
}

/// The way to a desktop that assigns the keys of the shortcuts.
#[derive(Clone)]
struct KeyDesk {
    desk: Arc<Mutex<Option<Arc<dyn DesktopKeys>>>>,
    sender: Sender<Message>,
}

impl KeyDesk {
    /// Every question has its own thread, because the user may have to answer
    /// a dialog.
    fn ask(&self, wish: KeysWish, token: Option<String>) {
        let keys = self.clone();
        thread::spawn(move || {
            if let Some(said) = keys.answer(&wish, token.as_deref()) {
                let _ = keys.sender.send(Message::Keys(said));
            }
        });
    }

    fn answer(&self, wish: &KeysWish, token: Option<&str>) -> Option<Said> {
        let known = || self.desk.lock().unwrap_or_else(PoisonError::into_inner);
        if *wish == KeysWish::Look {
            let sender = self.sender.clone();
            let desk = viareto_system::desktop_keys(move |news| {
                let _ = sender.send(from_desktop(news));
            });
            return Some(match desk {
                Ok(desk) => {
                    let can_change = desk.can_change();
                    *known() = Some(desk.into());
                    Said::Ready { can_change }
                }
                Err(why) => Said::Absent(why.to_string()),
            });
        }
        let desk = known().clone()?;
        match wish {
            KeysWish::Look => None,
            KeysWish::Assign(commands) => {
                let assigned = desk.assign(commands, token);
                Some(Said::Assigned(assigned.map_err(|why| why.to_string())))
            }
            KeysWish::Recall(commands) => {
                let assigned = desk.recall(commands);
                Some(Said::Assigned(assigned.map_err(|why| why.to_string())))
            }
            KeysWish::Change => {
                let why = desk.change(token).err()?;
                Some(Said::NotChanged(why.to_string()))
            }
        }
    }
}

fn from_desktop(news: KeyNews) -> Message {
    match news {
        KeyNews::Changed(keys) => Message::Keys(Said::Changed(keys)),
        KeyNews::Pressed { command, token } => {
            let signal = Signal::Shortcut {
                key: command.as_str().into(),
                closed_menu: false,
            };
            // The keys of the shortcut itself do not count.
            with_token(token, Message::Signal(signal, NO_KEYS))
        }
    }
}

/// The way from a job to the log.
struct Reports(Sender<Message>);

impl Listener for Reports {
    fn event(&self, event: Event) {
        let _ = self.0.send(Message::Logged(vec![event]));
    }
}

fn start_job(
    job: Job,
    token: Option<String>,
    platform: Platform,
    store: FileStore,
    sender: Sender<Message>,
) {
    thread::spawn(move || {
        let reports = Reports(sender.clone());
        // The application counts the answers, so a job that breaks has one
        // as well.
        let system = click::system(token.clone());
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            run(job, &system, &store, platform, &reports)
        }))
        .unwrap_or_else(|_| Outcome::Done(Err(say!("crash-now"))));
        // The picker needs the token when the answer is a question.
        let _ = sender.send(with_token(token, Message::Done(outcome)));
    });
}

fn run(
    job: Job,
    system: &System,
    store: &FileStore,
    platform: Platform,
    reports: &Reports,
) -> Outcome {
    let program = crate::program().to_owned();
    let login_item = LoginItem::new(program.clone());
    let surroundings = Surroundings::standard();
    let desk = Desk {
        ports: Ports {
            catalog: system,
            launcher: &Noting {
                launcher: system,
                pages: &PAGES,
            },
            automations: system,
            clipboard: system,
            session: system,
            titles: system,
            network: &Web::default(),
            scripts: &Scripts,
            clock: &ProcessClock::default(),
        },
        clipboard: system,
        files: &Disk,
        registration: &Registrar::new(program.clone()),
        startup: &login_item,
        keys: system,
        source_apps: system,
        store,
        folders: &Shared,
        surroundings: &surroundings,
        trials: &surroundings,
        page_hosts: &Hosts::new(&program),
        #[cfg(windows)]
        windows_share: viareto_platform_windows::has_share_target(),
        #[cfg(not(windows))]
        windows_share: false,
        platform,
        now: SystemTime::now(),
        zone: system,
        listener: reports,
    };
    work::run(job, desk)
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::FakeSystem;
    use viareto_core::request::Key;

    #[test]
    fn only_routing_signals_read_the_keyboard() {
        let keyboard = FakeSystem::default();
        let held = Availability::Available(Keys::NONE.with(Key::Alt));
        *keyboard.keys.borrow_mut() = held.clone();
        let event = |surface| {
            let screen = ui::Screen::new(surface, ui::samples::content(surface)).unwrap();
            Signal::Used(ui::Event {
                surface,
                serial: screen.frame().serial,
                action: ui::Action::Used("open".into(), ui::Change::Pressed(Vec::new())),
            })
        };
        // Any call to held() would try to borrow the keyboard here.
        {
            let _busy = keyboard.keys.borrow_mut();
            for signal in [
                Signal::Started,
                Signal::Opening(ui::Surface::TrayMenu),
                event(ui::Surface::Picker),
                event(ui::Surface::Settings),
            ] {
                assert_eq!(keys_for(&signal, &keyboard), NO_KEYS);
            }
        }
        let click = Signal::Arrived(ui::Arrived::default());
        for signal in [
            click.clone(),
            Signal::WithToken("token".into(), Box::new(click)),
            Signal::Selected(ui::Selected::default()),
            event(ui::Surface::TrayMenu),
        ] {
            assert_eq!(keys_for(&signal, &keyboard), held);
        }
    }
}

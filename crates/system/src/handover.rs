//! The way of a click from the program that the system starts to the
//! application that is already running.
//!
//! Windows and most Linux desktops start a program for every link. That
//! program hands the click to the resident application and ends. If there is
//! none, or it does not answer, the program opens the links itself.
//!
//! A link must open once: not twice, and not never. So the two sides agree in
//! three steps over a socket. The sender describes the click, the resident
//! answers that it is ready, and the sender lets go. Only the last step moves
//! the click. A sender that gives up before it still owns the click, and a
//! resident that waits for it in vain forgets the click.
//!
//! Another part of Viareto can ask for a command in the same way. The resident
//! runs it after the last step and answers with what it printed.
//!
//! The socket is a file in a folder of the user, on Windows too, so the
//! permissions of the folder keep other users out.

use std::fs::{self, File, TryLockError};
use std::io::{self, BufRead as _, BufReader, IsTerminal as _, Read as _, Write as _};
use std::net::Shutdown;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use viareto_core::held::{Ask, Reply};
use viareto_core::ports::{Availability, PortError, Reach};
use viareto_core::request::{Channel, Force, Key, Keys, Source};
use viareto_core::say;

#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};

use crate::store::create_folder;
use crate::surroundings::tests_in;

/// The version of the messages. A resident of another version does not take a
/// click, and the sender opens it.
const VERSION: u32 = 5;
const SOCKET: &str = "links.sock";
const LOCK: &str = "links.lock";
/// The resident's answer, with its process number behind it.
const READY: &str = "ready ";
const YOURS: &str = "yours";
/// The answer to what needs a window from a resident that has none.
const NO_WINDOWS: &str = "no windows";
/// The answer of a resident that ends.
const CLOSED: &str = "closed";

/// How long the sender waits for the resident. The user waits as well.
const PATIENCE: Duration = Duration::from_millis(500);
/// How long the resident waits for a sender. Longer than the sender waits,
/// so that the resident is never the one to give up on a click.
const RESIDENT_PATIENCE: Duration = Duration::from_secs(5);
/// More than any click has.
const LIMIT: u64 = 4 * 1024 * 1024;

/// What the resident is told.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum About {
    /// The links are to open.
    Links,
    /// Another program changed the settings.
    Settings,
    /// The user started Viareto once more.
    Start,
}

/// A click as the started program saw it, or another message to the resident.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Click {
    version: u32,
    pub about: About,
    /// The arguments, each one a link or the path of a file.
    pub links: Vec<String>,
    pub channel: Channel,
    /// The app that the user clicked in. It is looked up when the click
    /// arrives, because the process that says it can end at any time.
    pub source: Source,
    /// What the sender asks for regardless of the rules.
    pub force: Force,
    /// The keys held when the click arrived, or why they are not known.
    keys: Result<Vec<Key>, String>,
    /// What lets the browser come to the front on Wayland.
    pub activation_token: Option<String>,
    /// The user waits for the links, as far as anybody can tell. Programs also
    /// open links on their own.
    pub is_awaited: bool,
}

impl Click {
    pub fn new(
        links: Vec<String>,
        keys: &Availability<Keys>,
        source: Source,
        activation_token: Option<String>,
    ) -> Click {
        Click {
            version: VERSION,
            about: About::Links,
            links,
            channel: Channel::Click,
            source,
            force: Force::default(),
            keys: match keys {
                Availability::Available(keys) => Ok(keys.iter().collect()),
                Availability::Unavailable(why) => Err(why.to_string()),
            },
            activation_token,
            is_awaited: true,
        }
    }

    #[must_use]
    pub fn awaited(self, is_awaited: bool) -> Click {
        Click { is_awaited, ..self }
    }

    /// Links that a command brings. Nobody held a key for them. A person who
    /// gave the command has a terminal, and a program reads what it says.
    pub fn from_command(links: Vec<String>, force: Force) -> Click {
        let nobody = Source::Unknown(say!("handover-command"));
        Click {
            channel: Channel::CommandLine,
            force,
            is_awaited: io::stdout().is_terminal() || io::stderr().is_terminal(),
            ..Click::new(links, &Availability::Available(Keys::NONE), nobody, None)
        }
    }

    /// A second start by the user, with the right to show a window.
    pub fn from_start(activation_token: Option<String>) -> Click {
        Click {
            about: About::Start,
            activation_token,
            is_awaited: true,
            ..Click::from_command(Vec::new(), Force::default())
        }
    }

    const fn needs_window(&self) -> bool {
        self.force.prompt || matches!(self.about, About::Start)
    }

    pub fn keys(&self) -> Availability<Keys> {
        match &self.keys {
            Ok(keys) => Availability::Available(keys.iter().copied().collect()),
            Err(why) => Availability::Unavailable(why.clone().into()),
        }
    }
}

/// A command of `viareto-cli` that another part of Viareto asks for, because
/// it may not do much itself. The extension for the Shortcuts app is one, and
/// its messages are in `crates/platform-macos/shortcuts/Application.swift`.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Call {
    version: u32,
    /// The arguments, with the name of the command first.
    pub command: Vec<String>,
    /// What the command reads from its standard input.
    #[serde(default)]
    pub input: String,
}

/// A link that a page holds until somebody says where it goes, see
/// [`viareto_core::held`]. The browser has started the sender for it.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Question {
    version: u32,
    pub ask: Ask,
    /// The browser that asks.
    pub source: Source,
}

impl Question {
    pub fn new(ask: Ask, source: Source) -> Question {
        Question {
            version: VERSION,
            ask,
            source,
        }
    }
}

/// The way back to whoever asked.
pub struct Asker(UnixStream);

impl Asker {
    /// An answer to somebody who went away is lost, and nobody misses it.
    pub fn say(&self, reply: &Reply) {
        if let Ok(mut text) = serde_json::to_string(reply) {
            text.push('\n');
            let _ = write(&self.0, &text);
        }
    }
}

/// What a command did.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Answer {
    /// The exit status. Zero says that everything was done.
    pub status: i32,
    pub output: String,
    pub problem: String,
}

type Answering = Arc<dyn Fn(Call) -> Answer + Send + Sync>;
type Asked = Arc<dyn Fn(Question, Asker) + Send + Sync>;

/// What comes in.
enum Message {
    Click(Click),
    Call(Call),
    Question(Question),
}

/// What became of a click that was sent.
#[derive(Debug, Eq, PartialEq)]
pub enum Sent {
    /// The resident application opens the links.
    Taken,
    /// No application is running. The links are still with the sender.
    NoResident,
    /// The application did not take the click. The links are still with the
    /// sender.
    Refused(String),
}

/// Tells the application that uses this folder that another program changed
/// the settings. One that does not run needs no message.
pub fn announce_settings(folder: &Path) {
    let click = Click {
        about: About::Settings,
        ..Click::from_command(Vec::new(), Force::default())
    };
    send(folder, &click);
}

/// Offers a click to the application that uses this folder.
pub fn send(folder: &Path, click: &Click) -> Sent {
    let socket = folder.join(SOCKET);
    // Windows reports a missing folder as a broken network.
    if fs::symlink_metadata(&socket).is_err() {
        return Sent::NoResident;
    }
    let stream = match UnixStream::connect(socket) {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Sent::NoResident;
        }
        Err(error) => return Sent::Refused(error.to_string()),
    };
    match offer(&stream, click) {
        Ok(()) => Sent::Taken,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Sent::NoResident,
        Err(error) => Sent::Refused(error.to_string()),
    }
}

/// Asks the application that uses this folder. `hear` gets each answer and
/// says whether another one can follow. An error means that nobody has the
/// link.
pub fn question(
    folder: &Path,
    question: &Question,
    hear: &mut dyn FnMut(Reply) -> bool,
) -> io::Result<()> {
    let socket = folder.join(SOCKET);
    // Windows reports a missing folder as a broken network.
    fs::symlink_metadata(&socket)?;
    let stream = UnixStream::connect(socket)?;
    let process = ask(&stream, question)?;
    // The user can take any time in the picker. Clear the timeout before
    // handing over the link. A fast reply can leave the socket closed
    // with data still to read, and macOS then rejects the option change.
    stream.set_read_timeout(None)?;
    let_come_forward(process);
    write(&stream, &format!("{YOURS}\n"))?;
    read_replies(&stream, hear)
}

fn read_replies(stream: &UnixStream, hear: &mut dyn FnMut(Reply) -> bool) -> io::Result<()> {
    let mut lines = BufReader::new(stream).lines();
    while let Some(line) = lines.next().transpose()? {
        if !hear(serde_json::from_str(&line)?) {
            return Ok(());
        }
    }
    Err(io::ErrorKind::UnexpectedEof.into())
}

/// Goes the way of a click up to the last step. Nothing moves before it, so
/// the application takes nothing.
pub fn look(folder: &Path) -> Reach {
    let socket = folder.join(SOCKET);
    if fs::symlink_metadata(&socket).is_err() {
        return Reach::NotRunning;
    }
    let click = Click::from_command(Vec::new(), Force::default());
    let ready = UnixStream::connect(socket).and_then(|stream| ask(&stream, &click));
    match ready {
        Ok(_) => Reach::Answers,
        Err(error) => match error.kind() {
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => Reach::NotRunning,
            // Nothing else ends without an answer.
            io::ErrorKind::UnexpectedEof => Reach::Silent(say!("handover-version")),
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                Reach::Silent(say!("handover-silent"))
            }
            _ => Reach::Silent(error.to_string()),
        },
    }
}

fn offer(stream: &UnixStream, click: &Click) -> io::Result<()> {
    let process = ask(stream, click)?;
    let_come_forward(process);
    // From here on the click belongs to the resident. One write has it or
    // not, there is no half of it.
    write(stream, &format!("{YOURS}\n"))?;
    let _ = stream.shutdown(Shutdown::Write);
    Ok(())
}

/// Describes the click and waits until the resident is ready for it. Returns
/// the number of its process.
fn ask(stream: &UnixStream, message: &impl Serialize) -> io::Result<u32> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut message = serde_json::to_string(message)?;
    message.push('\n');
    write(stream, &message)?;
    let answer = line(stream, 64)?;
    if answer == NO_WINDOWS {
        return Err(io::Error::other(say!("handover-no-window")));
    }
    if answer == CLOSED {
        return Err(io::ErrorKind::NotFound.into());
    }
    answer
        .strip_prefix(READY)
        .and_then(|number| number.parse().ok())
        .ok_or_else(|| io::Error::other(say!("handover-no-answer")))
}

/// The system started this program for the click, so it may put a window in
/// front. The resident gets that right, and passes it on to the browser.
#[cfg(windows)]
fn let_come_forward(process: u32) {
    crate::windows::give_foreground(process);
}

/// Elsewhere the token of the click does this.
#[cfg(not(windows))]
fn let_come_forward(_: u32) {}

fn write(mut stream: &UnixStream, text: &str) -> io::Result<()> {
    stream.write_all(text.as_bytes())
}

/// Reads a whole line. A stream that ends before it is an error.
fn line(stream: &UnixStream, limit: u64) -> io::Result<String> {
    let mut text = String::new();
    BufReader::new(stream.take(limit)).read_line(&mut text)?;
    match text.strip_suffix('\n') {
        Some(line) => Ok(line.to_owned()),
        None => Err(io::ErrorKind::UnexpectedEof.into()),
    }
}

/// The one application of a user that takes the clicks.
pub struct Resident {
    listener: UnixListener,
    has_windows: bool,
    answering: Option<Answering>,
    asked: Option<Asked>,
    door: Door,
    /// Held as long as the application runs. The system lets go of it even
    /// after a crash, which a socket file does not show.
    _lock: File,
}

impl Resident {
    /// Becomes the resident application, or returns `None` when there is one.
    pub fn start(folder: &Path) -> Result<Option<Resident>, PortError> {
        let failed = |error: io::Error| PortError::new(crate::explain(folder.display(), error));
        create_folder(folder)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(folder.join(LOCK))
            .map_err(failed)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(error)) => return Err(failed(error)),
        }
        // Whoever left this file is gone, because the lock was free.
        let socket = folder.join(SOCKET);
        match fs::remove_file(&socket) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(failed(error)),
            _ => {}
        }
        let listener = UnixListener::bind(&socket).map_err(failed)?;
        #[cfg(unix)]
        fs::set_permissions(&socket, std::os::unix::fs::PermissionsExt::from_mode(0o600))
            .map_err(failed)?;
        Ok(Some(Resident {
            listener,
            has_windows: true,
            answering: None,
            asked: None,
            door: Door {
                folder: folder.to_owned(),
                is_closed: Arc::default(),
            },
            _lock: lock,
        }))
    }

    /// For a program that has no windows. It does not take links whose sender
    /// asks for the picker, and no second start.
    pub fn without_windows(self) -> Resident {
        Resident {
            has_windows: false,
            ..self
        }
    }

    /// Runs commands for other parts of Viareto. Without this a call is
    /// refused.
    pub fn answering(self, answer: impl Fn(Call) -> Answer + Send + Sync + 'static) -> Resident {
        Resident {
            answering: Some(Arc::new(answer)),
            ..self
        }
    }

    /// Decides about links that pages hold. Without this a question is
    /// refused, and the page opens its link.
    pub fn asked(self, asked: impl Fn(Question, Asker) + Send + Sync + 'static) -> Resident {
        Resident {
            asked: Some(Arc::new(asked)),
            ..self
        }
    }

    pub fn door(&self) -> Door {
        self.door.clone()
    }

    /// Takes clicks until the program ends. Each one has a thread of its own,
    /// so a slow link does not hold up the next.
    pub fn run(self, take: impl Fn(Click) + Send + Sync + 'static) -> PortError {
        let take = Arc::new(take);
        loop {
            match self.listener.accept() {
                Ok((stream, _)) => {
                    let take = Arc::clone(&take);
                    let has_windows = self.has_windows;
                    let answering = self.answering.clone();
                    let asked = self.asked.clone();
                    let is_closed = Arc::clone(&self.door.is_closed);
                    thread::spawn(move || {
                        let can = |message: &Message| match message {
                            Message::Click(click) => !click.needs_window() || has_windows,
                            Message::Call(_) => answering.is_some(),
                            Message::Question(_) => asked.is_some(),
                        };
                        // A sender that went away has kept its click.
                        let Ok(message) = accept(&stream, &can, &is_closed) else {
                            return;
                        };
                        match (message, answering, asked) {
                            (Message::Click(click), ..) => take(click),
                            (Message::Call(call), Some(answer), _) => {
                                // Whoever asked may not wait any more.
                                let _ = say(&stream, &answer(call));
                            }
                            (Message::Question(question), _, Some(asked)) => {
                                asked(question, Asker(stream));
                            }
                            _ => {}
                        }
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(error) => {
                    return PortError::new(say!("handover-stopped", error = error.to_string()));
                }
            }
        }
    }
}

/// Removes the files of a resident that has ended and returns what they were.
/// Those of one that still runs stay, because clicks go through them.
pub(crate) fn remove(folder: &Path) -> Result<Vec<String>, PortError> {
    let path = folder.join(LOCK);
    let lock = match File::options().write(true).open(&path) {
        Ok(lock) => lock,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(PortError::new(crate::explain(path.display(), error))),
    };
    match lock.try_lock() {
        Ok(()) => clear(folder),
        Err(TryLockError::WouldBlock) => Ok(Vec::new()),
        Err(TryLockError::Error(error)) => {
            Err(PortError::new(crate::explain(path.display(), error)))
        }
    }
}

/// Where the clicks come in.
#[derive(Clone, Debug)]
pub struct Door {
    folder: PathBuf,
    is_closed: Arc<AtomicBool>,
}

impl Door {
    /// From now on every sender keeps its click, and the files of the resident
    /// are gone. A click that it has said yes to still comes, within a moment.
    pub fn close(&self) {
        self.is_closed.store(true, Ordering::SeqCst);
        // The next resident takes files that are still there.
        let _ = clear(&self.folder);
    }
}

fn clear(folder: &Path) -> Result<Vec<String>, PortError> {
    let mut removed = Vec::new();
    crate::containers::clear(folder, None);
    for path in tests_in(folder) {
        if fs::remove_file(&path).is_ok() {
            removed.push(path.display().to_string());
        }
    }
    // The lock goes last: until then no other program becomes the resident.
    for path in [folder.join(SOCKET), folder.join(LOCK)] {
        match fs::remove_file(&path) {
            Ok(()) => removed.push(path.display().to_string()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(PortError::new(crate::explain(path.display(), error))),
        }
    }
    let above = folder.parent();
    let above = above.filter(|above| {
        let name = above.file_name().and_then(|name| name.to_str());
        name.is_some_and(|name| name.eq_ignore_ascii_case("viareto"))
    });
    // Only an empty folder goes.
    for folder in [Some(folder), above].into_iter().flatten() {
        if fs::remove_dir(folder).is_ok() {
            removed.push(folder.display().to_string());
        }
    }
    Ok(removed)
}

fn say(stream: &UnixStream, answer: &Answer) -> io::Result<()> {
    let mut text = serde_json::to_string(answer)?;
    text.push('\n');
    write(stream, &text)
}

fn message(text: &str) -> io::Result<Message> {
    let value: serde_json::Value = serde_json::from_str(text)?;
    let message = if value.get("command").is_some() {
        Message::Call(serde_json::from_value(value)?)
    } else if value.get("ask").is_some() {
        Message::Question(serde_json::from_value(value)?)
    } else {
        Message::Click(serde_json::from_value(value)?)
    };
    let (Message::Click(Click { version, .. })
    | Message::Call(Call { version, .. })
    | Message::Question(Question { version, .. })) = &message;
    if *version != VERSION {
        return Err(io::Error::other(say!("handover-message")));
    }
    Ok(message)
}

/// The resident's side of the three steps.
fn accept(
    stream: &UnixStream,
    can: &dyn Fn(&Message) -> bool,
    is_closed: &AtomicBool,
) -> io::Result<Message> {
    stream.set_read_timeout(Some(RESIDENT_PATIENCE))?;
    stream.set_write_timeout(Some(RESIDENT_PATIENCE))?;
    let message = message(&line(stream, LIMIT)?)?;
    if !can(&message) {
        if matches!(message, Message::Click(_)) {
            write(stream, &format!("{NO_WINDOWS}\n"))?;
        }
        return Err(io::Error::other(say!("handover-cannot")));
    }
    if is_closed.load(Ordering::SeqCst) {
        write(stream, &format!("{CLOSED}\n"))?;
        return Err(io::Error::other(say!("handover-next")));
    }
    write(stream, &format!("{READY}{}\n", std::process::id()))?;
    if line(stream, 64)? == YOURS {
        Ok(message)
    } else {
        Err(io::Error::other(say!("handover-stuck")))
    }
}

/// The folder of the socket, by the variables of the system. It is on a local
/// disk, which a socket needs.
pub fn folder() -> Result<PathBuf, PortError> {
    folder_from(&|name| std::env::var_os(name).filter(|value| !value.is_empty()))
}

pub(crate) fn folder_from(
    variable: &dyn Fn(&str) -> Option<std::ffi::OsString>,
) -> Result<PathBuf, PortError> {
    if let Some(folder) = variable(crate::store::FOLDER_VARIABLE) {
        return Ok(Path::new(&folder).join("run"));
    }
    let (name, below) = if cfg!(windows) {
        ("LOCALAPPDATA", r"Viareto\run")
    } else if cfg!(all(target_os = "macos", feature = "mac-app-sandbox")) {
        // HOME already includes the container. With the settings path as
        // well, the name of the socket can be too long for sockaddr_un.
        ("HOME", ".viareto")
    } else if cfg!(target_os = "macos") {
        ("HOME", "Library/Application Support/Viareto/run")
    } else if variable("XDG_RUNTIME_DIR").is_some() {
        ("XDG_RUNTIME_DIR", "viareto")
    } else {
        ("HOME", ".local/state/viareto/run")
    };
    variable(name)
        .map(|base| Path::new(&base).join(below))
        .ok_or_else(|| PortError::new(say!("system-missing-variable", name = name)))
}

/// Whether this is so in a moment. A program that another test starts now has a
/// copy of every open file and socket until it runs, so what a test closes can
/// be in use a little longer.
#[cfg(test)]
pub fn is_soon(mut check: impl FnMut() -> bool) -> bool {
    (0..200).any(|_| {
        let is_so = check();
        if !is_so {
            thread::sleep(Duration::from_millis(5));
        }
        is_so
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Instant;

    fn click(link: &str) -> Click {
        Click::new(
            vec![link.to_owned()],
            &Availability::Available(Keys::NONE.with(Key::Shift)),
            Source::Unknown("a test".to_owned()),
            Some("token".into()),
        )
    }

    /// Starts a resident that passes on what it takes.
    fn resident(folder: &Path) -> mpsc::Receiver<Click> {
        forward(Resident::start(folder).unwrap().unwrap())
    }

    fn forward(resident: Resident) -> mpsc::Receiver<Click> {
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            resident.run(move |click| {
                let _ = sender.send(click);
            })
        });
        receiver
    }

    #[test]
    fn a_click_arrives_as_it_was_seen() {
        let folder = tempfile::tempdir().unwrap();
        let clicks = resident(folder.path());
        let mut sent = click("https://a.example/?q=\"ü\n--x");
        assert_eq!(send(folder.path(), &sent), Sent::Taken);
        let got = clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
        assert_eq!(got, sent);
        assert_eq!(
            got.keys(),
            Availability::Available(Keys::NONE.with(Key::Shift))
        );

        sent = Click::new(
            Vec::new(),
            &Availability::unavailable("Wayland"),
            sent.source.clone(),
            None,
        );
        assert_eq!(send(folder.path(), &sent), Sent::Taken);
        let got = clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
        assert_eq!(got.keys(), Availability::unavailable("Wayland"));
    }

    #[test]
    fn a_look_takes_nothing_and_leaves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(look(folder.path()), Reach::NotRunning);
        // The file of one that has crashed.
        drop(UnixListener::bind(folder.path().join(SOCKET)).unwrap());
        assert!(is_soon(|| look(folder.path()) == Reach::NotRunning));
        let clicks = resident(folder.path());
        assert_eq!(look(folder.path()), Reach::Answers);
        let sent = click("https://a.example/");
        assert_eq!(send(folder.path(), &sent), Sent::Taken);
        assert_eq!(clicks.recv_timeout(RESIDENT_PATIENCE).unwrap(), sent);
        assert!(clicks.try_recv().is_err());
    }

    #[test]
    fn a_resident_that_hangs_is_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let listener = UnixListener::bind(folder.path().join(SOCKET)).unwrap();
        assert!(matches!(look(folder.path()), Reach::Silent(_)));
        drop(listener);
    }

    #[test]
    fn what_needs_a_window_stays_with_the_sender_when_there_is_none() {
        let folder = tempfile::tempdir().unwrap();
        let (sender, clicks) = mpsc::channel();
        let resident = Resident::start(folder.path()).unwrap().unwrap();
        thread::spawn(move || {
            resident.without_windows().run(move |click| {
                let _ = sender.send(click);
            })
        });
        let mut force = Force {
            prompt: true,
            ..Force::default()
        };
        let links = || vec!["https://a.example/".to_owned()];
        let asked = Click::from_command(links(), force.clone());
        for click in [asked, Click::from_start(None)] {
            let sent = send(folder.path(), &click);
            assert!(
                matches!(&sent, Sent::Refused(why) if why.contains("without windows")),
                "{sent:?}"
            );
        }
        force.prompt = false;
        let plain = Click::from_command(links(), force);
        assert_eq!(send(folder.path(), &plain), Sent::Taken);
        let got = clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
        assert_eq!(got, plain);
        assert_eq!(got.channel, Channel::CommandLine);
        assert!(clicks.try_recv().is_err());
    }

    /// The three steps from the other side, as the extension for the
    /// Shortcuts app does them.
    fn call(folder: &Path, text: &str) -> io::Result<Answer> {
        let stream = UnixStream::connect(folder.join(SOCKET))?;
        write(&stream, &format!("{text}\n"))?;
        assert!(line(&stream, 64)?.starts_with(READY));
        write(&stream, &format!("{YOURS}\n"))?;
        Ok(serde_json::from_str(&line(&stream, LIMIT)?)?)
    }

    #[test]
    fn a_command_is_answered() {
        let folder = tempfile::tempdir().unwrap();
        let (sender, clicks) = mpsc::channel();
        let resident = Resident::start(folder.path()).unwrap().unwrap();
        let resident = resident.answering(|call| Answer {
            status: 2,
            output: call.command.join("\n"),
            problem: call.input,
        });
        thread::spawn(move || {
            resident.run(move |click| {
                let _ = sender.send(click);
            })
        });
        let text = r#"{"version":5,"command":["primary","--json"],"input":"ü\n"}"#;
        let answer = call(folder.path(), text).unwrap();
        assert_eq!(
            (answer.status, &*answer.output, &*answer.problem),
            (2, "primary\n--json", "ü\n")
        );
        // The version and the socket are written in the extension too.
        assert!(text.contains(&format!("\"version\":{VERSION},")));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let code = "crates/platform-macos/shortcuts/Application.swift";
        let code = fs::read_to_string(root.join(code)).unwrap();
        assert!(code.contains(&format!("let version = {VERSION}\n")));
        let rights = "apps/viareto/macos/Shortcuts.entitlements";
        let rights = fs::read_to_string(root.join(rights)).unwrap();
        for text in [code, rights] {
            assert!(text.contains(&format!(
                "\"/Library/Application Support/Viareto/run/{SOCKET}\""
            )));
        }
        assert!(call(folder.path(), &text.replace(":5,", ":4,")).is_err());
        assert!(clicks.try_recv().is_err());
        // Clicks go on as before.
        let sent = click("https://a.example/");
        assert_eq!(send(folder.path(), &sent), Sent::Taken);
        assert_eq!(clicks.recv_timeout(RESIDENT_PATIENCE).unwrap(), sent);
    }

    #[test]
    fn a_command_is_refused_where_nobody_answers() {
        let folder = tempfile::tempdir().unwrap();
        let clicks = resident(folder.path());
        let text = r#"{"version":5,"command":["primary"]}"#;
        assert!(call(folder.path(), text).is_err());
        assert!(clicks.try_recv().is_err());
    }

    #[test]
    fn a_resident_that_ends_leaves_nothing() {
        let above = tempfile::tempdir().unwrap();
        let folder = above.path().join("Viareto/run");
        let first = Resident::start(&folder).unwrap().unwrap();
        assert_eq!(remove(&folder), Ok(Vec::new()));
        assert!(folder.join(SOCKET).exists());
        // It still runs while it does this.
        assert_eq!(clear(&folder).unwrap().len(), 4);
        assert!(!above.path().join("Viareto").exists());
        assert_eq!(
            send(&folder, &click("https://a.example/")),
            Sent::NoResident
        );
        let second = Resident::start(&folder).unwrap();
        assert!(second.is_some());
        drop((first, second));
        // Another test may be starting a program, which has the lock too until
        // it runs.
        assert!(is_soon(|| remove(&folder).unwrap().len() == 4));
        assert_eq!(remove(&folder), Ok(Vec::new()));
    }

    /// A sender that has just connected when the resident ends.
    #[test]
    fn a_closed_door_leaves_the_click_with_the_sender() {
        let folder = tempfile::tempdir().unwrap();
        let resident = Resident::start(folder.path()).unwrap().unwrap();
        let door = resident.door();
        let (sender, clicks) = mpsc::channel();
        let stream = UnixStream::connect(folder.path().join(SOCKET)).unwrap();
        door.close();
        assert!(!folder.path().join(SOCKET).exists());
        thread::spawn(move || resident.run(move |click| sender.send(click).unwrap()));
        let error = offer(&stream, &click("https://a.example/")).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
        assert!(clicks.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn a_change_of_the_settings_is_a_message_without_links() {
        let folder = tempfile::tempdir().unwrap();
        // Nobody listens, and that is no problem.
        announce_settings(folder.path());
        let clicks = resident(folder.path());
        announce_settings(folder.path());
        let got = clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
        assert_eq!(got.about, About::Settings);
        assert!(got.links.is_empty());
    }

    #[test]
    fn a_second_start_reaches_the_first() {
        let folder = tempfile::tempdir().unwrap();
        let clicks = resident(folder.path());
        let start = Click::from_start(Some("token".into()));
        assert_eq!(send(folder.path(), &start), Sent::Taken);
        let got = clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
        assert_eq!(got.about, About::Start);
        assert_eq!(got.activation_token.as_deref(), Some("token"));
    }

    #[test]
    fn many_clicks_at_once_arrive_once_each() {
        let folder = tempfile::tempdir().unwrap();
        let clicks = resident(folder.path());
        let senders: Vec<_> = (0..40)
            .map(|index| {
                let folder = folder.path().to_owned();
                thread::spawn(move || send(&folder, &click(&format!("https://a.example/{index}"))))
            })
            .collect();
        for sender in senders {
            assert_eq!(sender.join().unwrap(), Sent::Taken);
        }
        let mut links: Vec<String> = (0..40)
            .map(|_| {
                clicks
                    .recv_timeout(RESIDENT_PATIENCE)
                    .unwrap()
                    .links
                    .remove(0)
            })
            .collect();
        links.sort();
        links.dedup();
        assert_eq!(links.len(), 40);
        assert!(clicks.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[test]
    fn without_a_resident_the_sender_keeps_the_click() {
        let folder = tempfile::tempdir().unwrap();
        let start = Instant::now();
        let missing = folder.path().join("never/made");
        assert_eq!(
            send(&missing, &click("https://a.example/")),
            Sent::NoResident
        );
        assert_eq!(
            send(folder.path(), &click("https://a.example/")),
            Sent::NoResident
        );
        // One that ended leaves its socket behind.
        drop(Resident::start(folder.path()).unwrap().unwrap());
        assert!(folder.path().join(SOCKET).exists());
        assert!(is_soon(|| {
            let sent = send(folder.path(), &click("https://a.example/"));
            assert_ne!(sent, Sent::Taken);
            sent == Sent::NoResident
        }));
        assert!(start.elapsed() < PATIENCE, "{:?}", start.elapsed());
        // The socket can close before the last copy of the lock has
        // gone. Keep the resident that gets it, without a second start.
        let mut next = None;
        assert!(is_soon(|| {
            next = Resident::start(folder.path()).unwrap();
            next.is_some()
        }));
        let clicks = forward(next.unwrap());
        let again = click("https://a.example/");
        assert_eq!(send(folder.path(), &again), Sent::Taken);
        assert_eq!(clicks.recv_timeout(RESIDENT_PATIENCE).unwrap(), again);
        assert!(clicks.recv_timeout(Duration::from_millis(100)).is_err());
    }

    #[test]
    fn there_is_one_resident() {
        let folder = tempfile::tempdir().unwrap();
        let first = Resident::start(folder.path()).unwrap().unwrap();
        assert!(Resident::start(folder.path()).unwrap().is_none());
        drop(first);
        assert!(is_soon(|| Resident::start(folder.path())
            .unwrap()
            .is_some()));
    }

    #[test]
    fn a_click_that_the_sender_took_back_does_not_open() {
        let folder = tempfile::tempdir().unwrap();
        let listener = UnixListener::bind(folder.path().join(SOCKET)).unwrap();
        // The resident hangs until the sender has given up.
        let sent = send(folder.path(), &click("https://a.example/"));
        assert!(matches!(sent, Sent::Refused(_)), "{sent:?}");
        let (stream, _) = listener.accept().unwrap();
        assert!(accept(&stream, &|_| true, &AtomicBool::new(false)).is_err());
    }

    #[test]
    fn a_question_is_answered_until_the_last_word() {
        let folder = tempfile::tempdir().unwrap();
        let ask = Ask::Link {
            link: "https://a.example/".to_owned(),
            install: "one".to_owned(),
            container: Some(2),
            until: 0,
        };
        let nobody = Source::Unknown("nobody".to_owned());
        let asked = Question::new(ask.clone(), nobody);
        let mut heard = Vec::new();
        let mut hear = |reply: Reply| {
            let waits = reply == Reply::Wait;
            heard.push(reply);
            waits
        };
        let error = question(folder.path(), &asked, &mut hear).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);

        // An application that takes no questions leaves the link to the page.
        let clicks = resident(folder.path());
        assert!(question(folder.path(), &asked, &mut hear).is_err());
        assert!(clicks.try_recv().is_err());

        let other = tempfile::tempdir().unwrap();
        let resident = Resident::start(other.path()).unwrap().unwrap();
        let resident = resident.asked(move |question, asker| {
            assert_eq!(question.ask, ask);
            for reply in [Reply::Wait, Reply::Leave, Reply::Wait] {
                asker.say(&reply);
            }
        });
        thread::spawn(move || resident.run(|_| {}));
        question(other.path(), &asked, &mut hear).unwrap();
        assert_eq!(heard, [Reply::Wait, Reply::Leave]);
    }

    #[cfg(unix)]
    #[test]
    fn a_fast_answer_survives_the_resident_closing_before_the_first_read() {
        let (client, resident) = UnixStream::pair().unwrap();
        let asker = Asker(resident);
        asker.say(&Reply::Wait);
        asker.say(&Reply::Leave);
        drop(asker);

        let mut heard = Vec::new();
        read_replies(&client, &mut |reply| {
            let waits = reply == Reply::Wait;
            heard.push(reply);
            waits
        })
        .unwrap();
        assert_eq!(heard, [Reply::Wait, Reply::Leave]);
    }

    #[test]
    fn a_message_that_is_not_a_click_is_not_taken() {
        let folder = tempfile::tempdir().unwrap();
        let clicks = resident(folder.path());
        let mut newer = click("https://a.example/");
        newer.version = VERSION + 1;
        assert!(matches!(send(folder.path(), &newer), Sent::Refused(_)));
        let stream = UnixStream::connect(folder.path().join(SOCKET)).unwrap();
        write(&stream, "hello\nyours\n").unwrap();
        assert!(clicks.recv_timeout(Duration::from_millis(200)).is_err());
        assert_eq!(
            send(folder.path(), &click("https://a.example/")),
            Sent::Taken
        );
        clicks.recv_timeout(RESIDENT_PATIENCE).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn other_users_cannot_reach_the_socket() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let run = folder.path().join("run");
        let _resident = Resident::start(&run).unwrap().unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&run), 0o700);
        assert_eq!(mode(&run.join(SOCKET)), 0o600);
    }

    #[cfg(all(target_os = "macos", feature = "mac-app-sandbox"))]
    #[test]
    fn a_resident_in_a_sandbox_home_can_receive_a_click() {
        // Use the short spelling of /tmp so the test folder stands in for
        // /Users and a login name, regardless of the runner's temp folder.
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let home = root
            .path()
            .join("Library/Containers/com.stokaro.viareto/Data");
        let run = folder_from(&|name| (name == "HOME").then(|| home.clone().into())).unwrap();
        assert!(run.starts_with(&home));
        let resident = Resident::start(&run).unwrap().unwrap();
        let door = resident.door();
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || resident.run(move |click| sender.send(click).unwrap()));
        let sent = click("https://sandbox.example/next");
        assert_eq!(send(&run, &sent), Sent::Taken);
        assert_eq!(receiver.recv_timeout(RESIDENT_PATIENCE).unwrap(), sent);
        door.close();
        assert!(!run.exists());
        assert_eq!(send(&run, &sent), Sent::NoResident);
    }

    #[test]
    fn a_trial_folder_has_a_resident_of_its_own() {
        let folder =
            folder_from(&|name| (name == crate::store::FOLDER_VARIABLE).then(|| "/trial".into()));
        assert_eq!(folder.unwrap(), Path::new("/trial").join("run"));
        assert!(folder_from(&|_| None).is_err());
    }
}

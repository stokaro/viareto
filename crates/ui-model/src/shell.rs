//! What a shell and the application say to each other.
//!
//! The application runs beside the thread of the windows, so a slow browser
//! list or a short link that is being followed never freezes a menu. Both
//! directions are messages, and none of them waits for an answer.

use std::path::{Path, PathBuf};

use crate::{Button, Event, Frame, Key, Picker, Shortcut, Surface};

/// Why a request failed. The application supplies the explanation. The system's
/// own words pass through unchanged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ShellProblem {
    System(String),
    Handoff(String),
    Bus(String),
    DefaultNeedsBundle,
    NoticesNeedBundle,
    MacNoticesOff,
    WindowsNoticesOff,
    WindowsAllNoticesOff,
    NoticesByPolicy,
    NoWindowsNotices,
    NoDesktopNotices,
}

/// What a shell tells the application.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Signal {
    /// The shell can draw. This is the first signal, except that links which
    /// started the program can come before it.
    Started,
    /// The system handed over links, on platforms where it gives them to the
    /// application and not to a new process.
    Arrived(Arrived),
    /// The user wants the links in a selection to open.
    Selected(Selected),
    /// The user used a control.
    Used(Event),
    /// The surface is about to appear because the user asked for it. The
    /// application can bring it up to date.
    Opening(Surface),
    /// The user started the application while it runs.
    Reopened,
    /// Another app has come to the front. Only the shell of macOS tells it,
    /// because the system tells it to a program with windows only.
    CameForward(String),
    /// The system or the user ends the program. It goes on until the
    /// application calls [`Shell::quit`].
    Ending,
    /// The answer to [`Shell::claim_links`]: the user has agreed or refused,
    /// or the system reported an error. An error does not prove that nothing
    /// changed, so the application looks in every case.
    Claimed(Result<(), ShellProblem>),
    /// The user pressed the shortcut with this key, in any app. When the menu
    /// of the tray was open, it has closed for that.
    Shortcut { key: Key, closed_menu: bool },
    /// The answer to [`Shell::listen`]: what became of each shortcut.
    Listening(Vec<Listened>),
    /// Whether the desktop has a place for the icon. The shell tells it only
    /// where there may be none, as on GNOME.
    HasTray(bool),
    /// The size of a window, when it closes or another one comes to the
    /// front. A shell whose platform remembers it does not tell.
    Sized(Surface, Extent),
    /// The user pressed a notice, or one of its buttons.
    Noticed { notice: Key, button: Option<Key> },
    /// Whether the system shows the notices of Viareto, or why it does not.
    /// The shell tells it only where the user decides that.
    Notices(Result<(), ShellProblem>),
    /// Something the application asked for did not work.
    Failed(ShellProblem),
    /// This happened, and a Linux desktop gave out a token for it: the right
    /// to bring one window to the front, of this program or of another one.
    WithToken(String, Box<Signal>),
}

/// A message of the system beside the windows. The user sees it whatever they
/// do, it never takes the keyboard, and it goes away by itself.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Notice {
    /// A new notice takes the place of the one with the same key.
    pub key: Key,
    /// The action on the whole notice, where the system asks for a label.
    pub action: String,
    pub title: String,
    pub text: String,
    /// At most two. A press on the notice itself does something too, because
    /// not every system shows the buttons at once.
    pub buttons: Vec<Button>,
}

/// The size of a window in the points of the platform.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Extent {
    pub width: u32,
    pub height: u32,
}

/// Whether the system listens for a shortcut now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Listened {
    pub key: Key,
    pub shortcut: Shortcut,
    pub result: Result<(), Taken>,
}

/// Why a shortcut does not work.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Taken {
    /// The system has a command of its own with these keys.
    BySystem,
    /// Another app was first.
    ByApp,
    /// The keyboard does not have the key.
    NoKey,
    /// macOS has no key code for it.
    NoKeyCode,
    /// The status that macOS returned.
    Status(i32),
    /// The shortcut needs a connection to an X server.
    NoXServer,
    /// Something else, in the words of the system.
    Otherwise(String),
}

/// Links or files from the system.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Arrived {
    /// As the system passed them, not checked.
    pub links: Vec<String>,
    pub files: Vec<PathBuf>,
    pub sender: Sender,
    pub origin: Origin,
    /// The user has just asked for it, as far as the system can tell.
    /// Programs also open links on their own. A picker takes the keyboard only
    /// from a user who waits for it.
    pub clicked: bool,
}

/// How a link came to this computer, as far as the system says it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Origin {
    /// Another program asked for it.
    #[default]
    Click,
    /// The user goes on with a page from another device.
    Handoff,
    Airdrop,
}

/// What the user selected in another app to open the links in it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Selected {
    /// In the order of the selection.
    pub pieces: Vec<Piece>,
    /// The user wants to choose where the links open.
    pub ask: bool,
    pub sender: Sender,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Piece {
    /// Words that can have links between them.
    Text(String),
    /// The address behind words or a picture.
    Link(String),
}

/// The program a link came from.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Sender {
    /// The system did not name the sender.
    #[default]
    Unnamed,
    OtherDevice,
    AirDrop,
    /// A program with no app of its own.
    Program,
    App {
        id: String,
        name: String,
        /// The system named it. Otherwise it is a guess.
        is_certain: bool,
    },
    /// The process that asked for the links to open. It can be a helper of
    /// the app, and it can end at once.
    Process(u32),
    /// Why nobody knows it.
    Unknown(String),
}

/// The way from the application to its windows. The calls return at once and
/// can come from any thread.
pub trait Shell {
    /// Draws a frame, and shows its surface if it was hidden. The frame that
    /// is there already, with the same serial number, puts the controls back
    /// to what the description says and brings the window to the front.
    fn show(&self, frame: &Frame);

    fn hide(&self, surface: Surface);

    /// Gets a picker ready and shows nothing. The first one of a program takes
    /// some systems much longer than the next ones, and a user would wait.
    fn prepare(&self, _picker: &Picker) {}

    /// The sizes that the windows had last, from [`Signal::Sized`]. They take
    /// the place of all that the shell knows.
    fn size(&self, _sizes: &[(Surface, Extent)]) {}

    /// Lets the window of the next frame come to the front with a token, see
    /// [`Signal::WithToken`].
    fn pass(&self, _token: &str) {}

    /// Asks the system to make Viareto the default browser, where only the
    /// application with the windows can ask. `false` where it is done another
    /// way.
    fn claim_links(&self) -> bool {
        false
    }

    /// Asks the system to give the links to the app at this path instead of
    /// Viareto, where only the application with the windows can ask. The
    /// answer is [`Signal::Claimed`].
    fn give_links_to(&self, _app: &Path) -> bool {
        false
    }

    /// Asks the user whether the system may show notices, where it wants to
    /// know that. The answer is [`Signal::Notices`]. The system asks only
    /// once, so this belongs to something that the user has just done.
    fn ask_for_notices(&self) {}

    /// Shows a notice. A press on it is a [`Signal::Noticed`].
    fn notify(&self, _notice: &Notice) {}

    /// Takes a notice away, because its reason is gone.
    fn withdraw(&self, _notice: &Key) {}

    /// From now on these shortcuts work in every app, and no others. Nothing
    /// changes for one that is there already. The answer is
    /// [`Signal::Listening`].
    fn listen(&self, _shortcuts: &[(Key, Shortcut)]) {}

    /// Opens the menu of the tray, wherever the user is.
    fn open_menu(&self) {}

    /// A screen reader says these words now, after what it is saying. They
    /// are about something that the user did in this window, and that nobody
    /// hears otherwise.
    fn say(&self, _surface: Surface, _words: &str) {}

    /// Takes no more links from the system, because the program ends soon.
    /// Those that have come already are reported.
    fn close(&self) {}

    /// Ends the program.
    fn quit(&self);
}

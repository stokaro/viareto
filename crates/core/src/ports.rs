//! What the core asks the operating system for.
//!
//! `viareto-system` implements these traits per platform. A system that
//! cannot answer says so with [`Availability::Unavailable`], which is a
//! normal answer and not an error. [`fake`] has in-memory ports for tests.

use std::borrow::Cow;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use base64::prelude::{BASE64_STANDARD, Engine as _};
use serde::Serialize;

use crate::automation::Context;
use crate::browsers;
use crate::import::Setup;
use crate::link::Link;
use crate::request::{Keys, Source, SourceApp};
use crate::target::{
    AppId, AutomationTarget, Browser, Container, Family, OpenOptions, ProfileId, Target, Workspace,
    Workspaces,
};
use crate::trial::{Receipt, Trial};
use crate::{say, word};

#[cfg(any(test, feature = "fakes"))]
pub mod fake;

/// An answer, or the reason this system cannot give one.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Availability<T> {
    Available(T),
    Unavailable(Cow<'static, str>),
}

impl<T> Availability<T> {
    pub const fn unavailable(why: &'static str) -> Availability<T> {
        Availability::Unavailable(Cow::Borrowed(why))
    }

    pub fn available(self) -> Option<T> {
        match self {
            Availability::Available(value) => Some(value),
            Availability::Unavailable(_) => None,
        }
    }
}

/// A failure the system reported, in its own words.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortError(pub String);

impl PortError {
    pub fn new(message: impl Into<String>) -> PortError {
        PortError(message.into())
    }
}

impl fmt::Display for PortError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for PortError {}

/// An installed app that is not a browser.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct App {
    pub id: AppId,
    pub name: String,
    /// The application bundle, program or desktop entry.
    #[serde(skip)]
    pub path: PathBuf,
    /// A browser made it from a web page, so it takes links of that site only.
    #[serde(skip)]
    pub is_web_app: bool,
    /// The workspaces that it is signed in to.
    #[serde(skip)]
    pub workspaces: Workspaces,
}

/// Which data the user wants to let Viareto read. macOS has different
/// settings for the two.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DataAccess {
    BrowserProfiles,
    SlackWorkspaces,
}

/// The script with which a sandboxed edition starts a browser with arguments,
/// and its folder.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum LaunchScript {
    /// This edition starts browsers itself.
    #[default]
    NotNeeded,
    /// The user can let Viareto save it there.
    Missing(PathBuf),
    /// There is one with this name that Viareto has not written so. It does not
    /// run that.
    Changed(PathBuf),
    Ready(PathBuf),
}

/// The installed browsers and apps.
pub trait Catalog {
    /// Every browser on the machine, without Viareto and other link routers,
    /// in a stable order.
    fn browsers(&self) -> Result<Vec<Browser>, PortError>;

    /// The app with this identity, if it is installed.
    fn app(&self, id: &AppId) -> Option<App>;

    /// Whether this app is installed, even if it takes no links.
    fn has_app(&self, id: &AppId) -> bool {
        self.app(id).is_some()
    }

    /// The app that the user chose by its file: an application bundle, a
    /// program or a desktop entry. `None` when a link could not be sent there
    /// later, because the system does not know the app.
    fn app_at(&self, path: &Path) -> Option<App>;

    /// The installed apps that take links with this scheme, which is one of an
    /// app's own and not http or https. The one that the system starts comes
    /// first. [`Catalog::app`] finds each by its identity too.
    fn apps_for(&self, scheme: &str) -> Vec<App>;

    /// Opens the relevant page in System Settings without granting access.
    fn open_permissions(&self, _access: DataAccess) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-settings")))
    }

    /// The user has chosen a folder in a panel of the system, so that Viareto
    /// can read the profiles of a browser. `wanted` is the folder with the
    /// browser's data. Only an edition in a sandbox needs that, see
    /// [`ProfilesUnknown::NotChosen`](crate::target::ProfilesUnknown).
    fn allow_folder(&self, _wanted: &Path, _chosen: &Path) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-folder")))
    }

    /// The script that starts browsers with arguments, where one is needed.
    fn launch_script(&self) -> LaunchScript {
        LaunchScript::NotNeeded
    }

    /// Saves the script in the folder that the user has confirmed in a panel of
    /// the system.
    fn add_launch_script(&self, _chosen: &Path) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-folder")))
    }

    /// Shows the script where the user can delete it.
    fn show_launch_script(&self) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-folder")))
    }

    /// The user wants the profiles that a browser shows only in its menu. The
    /// system may ask for a permission then, and nobody tells the answer. See
    /// [`ProfilesUnknown::MenuUnused`](crate::target::ProfilesUnknown).
    fn use_menus(&self) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-menu")))
    }

    /// Looks into the menus of the browsers that run, if the user wants that.
    /// It waits for these browsers, so it is not for the way of a link.
    fn look_into_menus(&self) {}
}

/// A destination that was found on this machine.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Place {
    Browser {
        browser: Browser,
        #[serde(skip_serializing_if = "Option::is_none")]
        profile: Option<ProfileId>,
    },
    Private {
        browser: Browser,
    },
    App {
        app: App,
        /// The only one whose links go there, when the user chose one.
        #[serde(skip_serializing_if = "Option::is_none")]
        workspace: Option<Workspace>,
    },
}

impl Place {
    pub const fn app(app: App) -> Place {
        Place::App {
            app,
            workspace: None,
        }
    }

    pub fn app_id(&self) -> &AppId {
        match self {
            Place::Browser { browser, .. } | Place::Private { browser } => &browser.id,
            Place::App { app, .. } => &app.id,
        }
    }

    /// The name to show: the browser, with its profile or window.
    pub fn name(&self) -> String {
        match self {
            Place::Browser {
                browser,
                profile: Some(id),
            } => {
                let profile = browser
                    .profile(id)
                    .map_or(id.as_str(), |profile| profile.name.as_str());
                say!("name-profile", name = &browser.name, profile = profile)
            }
            Place::Browser { browser, .. } => browser.name.clone(),
            Place::Private { browser } => say!("name-private", name = &browser.name),
            Place::App {
                app,
                workspace: Some(workspace),
            } => say!(
                "name-workspace",
                name = &app.name,
                workspace = &workspace.name
            ),
            Place::App { app, .. } => app.name.clone(),
        }
    }

    /// The container of Firefox that this is, and the place around it.
    pub fn in_container(&self) -> Option<(&Container, Place)> {
        let Place::Browser { browser, profile } = self else {
            return None;
        };
        let id = profile.as_ref()?;
        let container = browser.profile(id)?.container.as_ref()?;
        let around = Place::Browser {
            profile: browser.without_container(id),
            browser: browser.clone(),
        };
        Some((container, around))
    }

    /// Where a link opens when this place does not take it: the profile around
    /// a container, and Safari without the profile. A link for a private window
    /// does not go into an ordinary one of the same browser.
    pub fn around(&self) -> Option<Place> {
        if let Some((_, around)) = self.in_container() {
            return Some(around);
        }
        match self {
            Place::Browser {
                browser,
                profile: Some(_),
            } if browser.family == Family::Safari => Some(Place::Browser {
                browser: browser.clone(),
                profile: None,
            }),
            _ => None,
        }
    }

    /// The options that have an effect here.
    pub fn takes(&self) -> Takes {
        match self {
            Place::Browser { browser, .. } => Takes {
                background: browser.capabilities.background,
                new_window: browser.capabilities.new_window,
                app_window: browser.capabilities.app_window,
                arguments: browser.capabilities.arguments,
            },
            Place::Private { browser } => Takes {
                background: browser.capabilities.background,
                arguments: browser.capabilities.arguments,
                ..Takes::default()
            },
            Place::App { .. } => Takes {
                background: true,
                ..Takes::default()
            },
        }
    }

    /// Whether a window that is open can stand for the place when it starts
    /// without a link. A private window is always a new one, and no window
    /// says which profile it belongs to.
    pub fn is_any_window(&self) -> bool {
        match self {
            Place::Browser { profile, .. } => profile.is_none(),
            Place::Private { .. } => false,
            Place::App { .. } => true,
        }
    }

    pub fn target(&self) -> Target {
        match self {
            Place::Browser {
                browser,
                profile: Some(profile),
            } => Target::profile(browser.id.clone(), profile.as_str()),
            Place::Browser { browser, .. } => Target::browser(browser.id.clone()),
            Place::Private { browser } => Target::private(browser.id.clone()),
            Place::App {
                app,
                workspace: Some(workspace),
            } => Target::workspace(app.id.clone(), &*workspace.id),
            Place::App { app, .. } => Target::app(app.id.clone()),
        }
    }
}

/// The options that have an effect at a destination.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Takes {
    pub background: bool,
    pub new_window: bool,
    pub app_window: bool,
    pub arguments: bool,
}

/// A launch that did not open every link.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NotOpened {
    /// How many links are open already, counted from the first. An app that
    /// takes one link at a time can fail in the middle, and those links must
    /// not open again somewhere else.
    pub opened: usize,
    pub error: PortError,
}

impl From<PortError> for NotOpened {
    fn from(error: PortError) -> NotOpened {
        NotOpened { opened: 0, error }
    }
}

/// Starts browsers and apps.
pub trait Launcher {
    /// Opens the links, in one launch where the app takes several. A
    /// container that does not take them is an error, and the links can then
    /// open in the profile around it. Without
    /// links it starts the browser or app, or brings it forward when it runs.
    /// A link is passed as data: no part of it can become a switch or a
    /// second argument.
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened>;

    /// Opens a link with a scheme of its own in the app that handles it.
    fn open_with_handler(&self, link: &Link) -> Result<(), PortError>;
}

/// Runs the user's automations.
pub trait Automations {
    /// A permanent limit of this edition. A missing shortcut or a temporary
    /// failure of the service still allows choosing another one.
    fn unavailable(&self) -> Option<&'static str> {
        None
    }

    /// Runs one for a link and waits for its end, for at most
    /// [`DEADLINE`](crate::automation::DEADLINE). An error means that the link
    /// has to open somewhere else.
    fn run(&self, automation: &AutomationTarget, context: &Context) -> Result<(), PortError>;

    /// The automations that the user can choose from, by name. Unavailable
    /// where a program and its arguments are typed instead.
    fn list(&self) -> Availability<Vec<String>> {
        Availability::unavailable(word!("port-no-automations"))
    }
}

/// The automations of a build that cannot run any.
pub struct NoAutomations;

impl Automations for NoAutomations {
    fn unavailable(&self) -> Option<&'static str> {
        Some(word!("port-no-run"))
    }

    fn run(&self, _: &AutomationTarget, _: &Context) -> Result<(), PortError> {
        Err(PortError::new(word!("port-no-run")))
    }
}

/// Which apps open web links on this system, where it names them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DefaultBrowser {
    /// The app for the links with http.
    pub http: Option<AppId>,
    pub https: Option<AppId>,
}

impl DefaultBrowser {
    pub fn is_viareto(&self) -> bool {
        self.has_http() && self.has_https()
    }

    /// Viareto gets the links with http.
    pub fn has_http(&self) -> bool {
        self.http.as_ref().is_some_and(browsers::is_own)
    }

    pub fn has_https(&self) -> bool {
        self.https.as_ref().is_some_and(browsers::is_own)
    }
}

/// What the user has to do to finish a change of the default browser.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NextStep {
    Done,
    /// The system asks the user in its own dialog.
    Consent,
    /// The system opened a page of its settings, where the user chooses.
    Settings,
    /// The user has to run this command.
    Command(String),
}

/// What the desktop program gets before the links the system hands it. No
/// argument after it is a switch, whatever it looks like.
pub const OPEN_SWITCH: &str = "--open-link";

/// Starts the desktop program without a window: it stays, and opens the links
/// that later starts hand to it.
pub const STAY_SWITCH: &str = "--resident";

/// The installer for Windows starts the desktop program with this before it
/// removes the files. What happens with the settings follows: `keep`, `delete`
/// or `ask`.
pub const LEAVE_SWITCH: &str = "--before-removal";

/// The installer for Windows starts the old desktop program with this before
/// an update with windows. It ends the one that runs.
pub const UPDATE_SWITCH: &str = "--before-update";

/// Starts the desktop program for the session bus of a Linux desktop, which
/// then passes it the links and the starts that wait there.
pub const BUS_SWITCH: &str = "--dbus-service";

/// The share menu of KDE Plasma starts the desktop program with this. What
/// follows says where the links are.
pub const SHARE_SWITCH: &str = "--kde-share";

/// Whether the system can start Viareto for a link at all.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Registered {
    Yes,
    No,
    /// The system lists it and cannot start it, for this reason.
    Broken(String),
}

/// Registration as the default browser.
pub trait Registration {
    fn status(&self) -> Result<Availability<DefaultBrowser>, PortError>;

    /// Whether the system lists Viareto among the browsers.
    fn registered(&self) -> Result<Availability<Registered>, PortError>;

    /// Whether Viareto gets the links of its own scheme, which the browser
    /// extension and other programs send.
    fn takes_own_links(&self) -> Result<Availability<bool>, PortError>;

    /// Asks the system to make Viareto the default browser.
    fn request(&self) -> Result<NextStep, PortError>;

    /// Removes every trace of the registration. Where the system lets an app
    /// decide, the successors get the links that came to Viareto.
    fn remove(&self, successors: &DefaultBrowser) -> Result<(), PortError>;
}

/// Whether the system starts Viareto when the user logs in.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AtLogin {
    #[default]
    Off,
    On,
    /// Viareto is on the system's list, and the user or an administrator
    /// switched it off there. Only they can switch it on again.
    Refused,
}

/// The list of programs that the system starts when the user logs in.
pub trait Startup {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError>;

    /// Puts Viareto on the list or takes it off, and returns what the system
    /// says after that. When the answer is [`AtLogin::Refused`], the system's
    /// settings are open at the place where the user can allow it.
    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError>;
}

/// Names the app a link came from, for an entry that carries no sender.
pub trait SourceApps {
    /// The app that the process belongs to, or the one that started it.
    /// Without a process it is the one that started this program.
    fn source(&self, process: Option<u32>) -> Source;

    /// Whether the user waits for what this process opens: it belongs to the
    /// app in front, or they gave the command in a terminal. Other programs
    /// open links while the user does something else. `source` is what
    /// [`SourceApps::source`] says about the process.
    fn is_awaited(&self, _process: Option<u32>, _source: &Source) -> bool {
        true
    }

    /// The app that the user chose by its file, with the identity that
    /// [`SourceApps::source`] gives it. It does not have to take links.
    fn source_at(&self, path: &Path) -> Option<App>;

    /// How often the answer is a guess here.
    fn guesses(&self) -> Guesses {
        Guesses::Sometimes
    }
}

/// How often the app of a click is a guess from the window in front.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Guesses {
    /// Nobody tells which window that is.
    Never,
    #[default]
    Sometimes,
    /// The desktop hides the sender of most links.
    Mostly,
}

/// Whether Viareto can read the titles of other apps' windows.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TitleAccess {
    #[default]
    Open,
    /// The user has to allow it first, under this name in the settings of the
    /// system.
    Asks(&'static str),
    /// This system shows them to nobody, with the reason as a clause.
    Never(&'static str),
}

/// The titles of windows. They can hold private things, so nobody reads one
/// unless a rule looks at it, and it goes nowhere.
pub trait WindowTitles {
    /// The title of the window that a click in this app comes from.
    fn title(&self, source: &Source) -> Availability<String>;

    fn access(&self) -> TitleAccess;

    /// Lets the system ask the user for the permission.
    fn ask_for_access(&self) -> Result<(), PortError>;
}

/// Reads the modifier keys the user holds now.
pub trait HeldKeys {
    fn held(&self) -> Availability<Keys>;
}

/// The state of the user's session.
pub trait Session {
    fn is_locked(&self) -> Availability<bool>;

    /// Which of these apps are open. A browser without a window can still
    /// have processes, so where the system tells about windows, the app needs
    /// one.
    fn running(&self, apps: &[AppId]) -> Availability<Vec<AppId>>;

    /// Those of these apps that were in front since the application started,
    /// the last one first. Only the application that stays running knows it,
    /// and only on a system that tells which app comes to the front.
    fn last_used(&self, apps: &[AppId]) -> Availability<Vec<AppId>>;

    /// Whether a focus session is on, a time in which the user does not want
    /// to be disturbed. Only Windows has them.
    fn focus_session(&self) -> Availability<bool>;
}

/// The system's clipboard.
pub trait Clipboard {
    fn text(&self) -> Result<Option<String>, PortError>;

    fn set_text(&self, text: &str) -> Result<(), PortError>;

    /// Whether [`Copies`] works here.
    fn shows_copies(&self) -> Availability<()>;
}

/// What the user copies in any app.
pub trait Copies {
    /// Waits until the user may have copied something. A system that tells
    /// nobody about it lets some time pass instead.
    fn wait(&mut self) -> Result<(), PortError>;

    /// Looks whether the user copied something since the last call. If it is
    /// a text, `tidy` says what it becomes, or `None` when it stays.
    /// The other formats of the same content stay on the clipboard. `tidy`
    /// sees no content that is marked as a secret, and not the change that
    /// this port made. Returns whether there was one.
    fn tidy(&mut self, tidy: &dyn Fn(&str) -> Option<String>) -> Result<bool, PortError>;
}

/// The keys that a desktop gave to a command, in the words of the desktop.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assigned {
    pub command: String,
    pub keys: String,
}

/// What a desktop that assigns keys tells on its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum KeyNews {
    /// The user has pressed the keys of this command. The token lets a window
    /// come to the front.
    Pressed {
        command: String,
        token: Option<String>,
    },
    /// These commands have keys now, and no others.
    Changed(Vec<Assigned>),
}

/// Keys that work in every app, on a desktop that lets no program take them.
/// The user chooses them in a dialog of the desktop. They work as long as this
/// is there.
pub trait DesktopKeys: Send + Sync {
    /// Asks the user for keys for these commands, each with its description,
    /// and returns the ones that have keys. This can take minutes. `None` when
    /// the user has closed the dialog. An answer without any key is an answer
    /// too, and the desktop does not ask again.
    fn assign(
        &self,
        commands: &[(String, String)],
        token: Option<&str>,
    ) -> Result<Option<Vec<Assigned>>, PortError>;

    /// The same after an answer at an earlier start. The dialog stays away
    /// unless the desktop has forgotten the commands.
    fn recall(&self, commands: &[(String, String)]) -> Result<Option<Vec<Assigned>>, PortError>;

    /// Whether [`DesktopKeys::change`] works. Otherwise the keys change only in
    /// the settings of the desktop.
    fn can_change(&self) -> bool;

    /// Opens the dialog again after an answer. What comes of it is in [`KeyNews::Changed`].
    fn change(&self, token: Option<&str>) -> Result<(), PortError>;
}

/// Files that the user names in a panel or opens with Viareto.
pub trait Files {
    /// The content of a file. When there is more than `most` bytes, one byte
    /// more than that comes back.
    fn read(&self, path: &Path, most: usize) -> Result<Vec<u8>, PortError>;

    /// Creates the file or replaces its content.
    fn write(&self, path: &Path, content: &[u8]) -> Result<(), PortError>;

    /// The files of other link routers in their usual places. None of them is
    /// read for that.
    fn setups(&self) -> Vec<Setup> {
        Vec::new()
    }
}

/// The way of the browser extension to Viareto. A browser starts a program for
/// it only when a file says so. Each answer has the name of a browser, and why
/// its extension cannot ask.
pub trait PageHosts {
    /// Lets the extension in these browsers ask.
    fn set(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)>;

    /// Whether it can. Nothing changes.
    fn look(&self, browsers: &[Browser]) -> Vec<(String, Result<(), String>)>;

    /// Removes everything that [`PageHosts::set`] has made, and says what it
    /// was.
    fn remove(&self) -> Result<Vec<String>, PortError>;
}

/// What a server answered to a request for a shortened link.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Answer {
    /// The address it redirects to, as the server wrote it.
    Redirect(String),
    /// A page, with the start of its text. The page may redirect by itself.
    Page(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NetworkError {
    TimedOut,
    Failed(String),
}

impl fmt::Display for NetworkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NetworkError::TimedOut => formatter.write_str(word!("port-timeout")),
            NetworkError::Failed(why) => formatter.write_str(why),
        }
    }
}

/// The only network access of the core: one step of a shortened link.
pub trait Network {
    /// Asks the link's server where it redirects to. The request carries no
    /// cookies and nothing that identifies the user, does not follow the
    /// redirect, and reads at most a small part of a page.
    fn ask(&self, link: &Link, deadline: Duration) -> Result<Answer, NetworkError>;
}

/// What a script gets.
#[derive(Clone, Copy, Debug)]
pub struct ScriptInput<'a> {
    pub script: &'a str,
    pub link: &'a Link,
    pub source: Option<&'a SourceApp>,
    pub deadline: Duration,
}

/// What a script left behind.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScriptOutput {
    /// The link as the script wrote it, not checked yet.
    pub link: Result<String, ScriptError>,
    /// The lines from before a failure count too: they help to find it.
    pub console: Vec<String>,
}

impl ScriptOutput {
    /// A script that did not come to its end.
    pub const fn failed(error: ScriptError) -> ScriptOutput {
        ScriptOutput {
            link: Err(error),
            console: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ScriptError {
    /// The script was interrupted.
    TimedOut,
    /// The script threw this.
    Threw(String),
    /// This build has no engine.
    Unavailable,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ScriptError::TimedOut => formatter.write_str(word!("port-script-time")),
            ScriptError::Threw(message) => {
                formatter.write_str(&say!("port-script-threw", message = message))
            }
            ScriptError::Unavailable => formatter.write_str(word!("port-no-scripts")),
        }
    }
}

/// Runs the user's link transformation scripts.
pub trait ScriptEngine {
    fn run(&self, input: ScriptInput<'_>) -> ScriptOutput;
}

/// An engine for a build without one.
pub struct NoScripts;

impl ScriptEngine for NoScripts {
    fn run(&self, _: ScriptInput<'_>) -> ScriptOutput {
        ScriptOutput::failed(ScriptError::Unavailable)
    }
}

/// Time since a fixed moment, for deadlines and the log.
pub trait Clock {
    fn now(&self) -> Duration;
}

/// The regional format for a count on screen. Without an answer the
/// application still shows the number with its digits together.
pub trait Numbers: Send + Sync {
    fn integer(&self, value: u64) -> Option<String>;
}

/// The date and the time of day, the way the user has set them up in the
/// system.
pub trait Calendar {
    fn now(&self) -> SystemTime;

    /// The day in words, such as "Today" or "23 December 2026".
    fn day(&self, at: SystemTime) -> String;

    /// The time of day to the minute, such as "10:02", or to the second.
    fn time(&self, at: SystemTime, with_seconds: bool) -> String;
}

/// The time zone of the user.
pub trait Zone {
    /// How many seconds the clocks of the user are ahead of UTC at this second
    /// since 1970.
    fn offset(&self, second: i64) -> i64;
}

/// The zone for a system that cannot tell its own.
pub struct Utc;

impl Zone for Utc {
    fn offset(&self, _: i64) -> i64 {
        0
    }
}

/// The clock of the process.
pub struct ProcessClock(std::time::Instant);

impl Default for ProcessClock {
    fn default() -> ProcessClock {
        ProcessClock(std::time::Instant::now())
    }
}

impl Clock for ProcessClock {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

/// A file Viareto keeps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Record {
    Settings,
    History,
    /// See [`crate::memory`].
    Memory,
    /// See [`crate::waiting`].
    Waiting,
    /// What this computer knows of settings in a folder, see [`crate::sync`].
    /// While it is there, it takes the place of [`Record::Settings`].
    Shared,
    /// What an organization has set, see [`crate::managed`]. Viareto only
    /// reads it, from where the system keeps such things.
    Managed,
    /// Where Viareto has made a mistake, see [`crate::report::Crash`].
    Crash,
    /// The profiles that Safari had in its menu the last time. It is there
    /// when the user wants them.
    Safari,
    /// The folders of browsers that the user lets a sandboxed edition read, see
    /// [`Catalog::allow_folder`]. It is worth nothing on another computer.
    Access,
    /// Browsers that Viareto does not know, see
    /// [`add_local`](crate::browsers::add_local). Only the user writes it.
    Browsers,
}

impl Record {
    /// The files that Viareto writes.
    pub const ALL: [Record; 8] = [
        Record::Settings,
        Record::History,
        Record::Memory,
        Record::Waiting,
        Record::Shared,
        Record::Crash,
        Record::Safari,
        Record::Access,
    ];

    pub const fn file_name(self) -> &'static str {
        match self {
            Record::Settings => "settings.json",
            Record::History => "history.json",
            Record::Memory => "memory.json",
            Record::Waiting => "waiting.json",
            Record::Shared => "shared.json",
            Record::Managed => "managed.json",
            Record::Crash => "crash.json",
            Record::Safari => "safari.json",
            Record::Access => "access.json",
            Record::Browsers => "browsers.json",
        }
    }
}

/// Why a file is kept beside the one that takes its place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Aside {
    /// It cannot be read.
    Damaged,
    /// The settings in a folder count from now on.
    Replaced,
}

impl Aside {
    /// What the name of the file gets, before the time.
    pub const fn suffix(self) -> &'static str {
        match self {
            Aside::Damaged => ".damaged-",
            Aside::Replaced => ".before-",
        }
    }
}

/// Whether the application takes a click that another program hands it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reach {
    Answers,
    NotRunning,
    /// It runs and does not take the click.
    Silent(String),
}

/// Where the picker appears.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PickerPlace {
    /// Above every window, at the pointer, or in the middle when nobody tells
    /// where that is.
    AtPointer,
    /// It is a normal window, and the desktop decides.
    ByDesktop,
}

/// What only the self-check asks, see [`crate::checks`].
pub trait Surroundings {
    /// Takes the way of a click up to the point where the application would
    /// get it. Nothing opens.
    fn resident(&self) -> Reach;

    fn picker(&self) -> Availability<PickerPlace>;

    /// The computer, for a report about a problem.
    fn machine(&self) -> Machine;
}

/// What a report says about the computer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Machine {
    /// The system with its version, such as `macOS 27.3`.
    pub name: String,
    /// Such as `aarch64`.
    pub architecture: String,
    /// The desktop and how it draws, where a system has several.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desktop: Option<String>,
}

/// The test links, see [`crate::trial`].
pub trait Trials {
    /// Starts to wait for a new link.
    fn begin(&self) -> Result<Trial, PortError>;

    /// Notes that the link has arrived. `false` when it belongs to no test.
    fn arrived(&self, trial: &Trial, receipt: &Receipt) -> bool;

    /// What was noted, or `None` when the link has not come after this time.
    fn wait(&self, trial: &Trial, patience: Duration) -> Option<Receipt>;

    /// Forgets the test. Its link is an ordinary one from now on.
    fn end(&self, trial: &Trial);
}

/// Changes whenever the file does. Two equal stamps mean the same content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Stamp(pub String);

/// Where Viareto keeps its files.
pub trait Store {
    /// The content, or `None` when nothing was stored.
    fn read(&self, record: Record) -> Result<Option<Vec<u8>>, PortError>;

    /// Replaces the content in one step: a reader sees the old content or the
    /// new one, also after a crash.
    fn replace(&self, record: Record, content: &[u8]) -> Result<(), PortError>;

    /// Moves a file out of the way and returns its new location.
    fn set_aside(&self, record: Record, why: Aside) -> Result<String, PortError>;

    /// Whether and when the file changed. `None` when it does not exist.
    fn stamp(&self, record: Record) -> Option<Stamp>;

    /// Runs the work while no other process of Viareto changes a file.
    fn exclusive(&self, work: &mut dyn FnMut() -> Result<(), PortError>) -> Result<(), PortError>;

    /// Deletes one file, if it is there.
    fn remove(&self, record: Record) -> Result<(), PortError>;

    /// Deletes every file Viareto created and returns what was deleted.
    fn remove_all(&self) -> Result<Vec<String>, PortError>;
}

/// An opaque permission for one folder on this computer. Never include it in
/// the document for other computers, an export or a diagnostic.
#[derive(Clone, Eq, PartialEq)]
pub struct FolderGrant(pub Vec<u8>);

impl FolderGrant {
    /// The form for a file.
    pub fn to_text(&self) -> String {
        BASE64_STANDARD.encode(&self.0)
    }

    /// `None` when a file has something else there.
    pub fn from_text(text: &str) -> Option<FolderGrant> {
        BASE64_STANDARD.decode(text).ok().map(FolderGrant)
    }
}

impl fmt::Debug for FolderGrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("FolderGrant(..)")
    }
}

/// Keep this alive through the read and any write. Dropping it ends access.
pub trait FolderAccess {
    /// A replacement for a stale grant that is still valid.
    fn renewed(&self) -> Option<&FolderGrant> {
        None
    }
}

impl FolderAccess for () {}

/// The folders for settings that several computers share, see
/// [`crate::sync`].
pub trait Folders {
    /// Keep a grant from the user's choice for the next launch, if needed.
    fn remember(&self, _folder: &Path) -> Result<Option<FolderGrant>, PortError> {
        Ok(None)
    }

    /// Reopen only this folder, without prompting or mounting a volume.
    fn reopen(
        &self,
        _folder: &Path,
        _grant: Option<&FolderGrant>,
    ) -> Result<Box<dyn FolderAccess + '_>, PortError> {
        Ok(Box::new(()))
    }

    /// The content of the file, or `None` when the folder has none. A folder
    /// that is not there is an error.
    fn read(&self, folder: &Path) -> Result<Option<Vec<u8>>, PortError>;

    /// Publish the first complete file. If another writer got there first,
    /// return an error and leave its file alone.
    fn create(&self, folder: &Path, content: &[u8]) -> Result<(), PortError>;

    /// Replaces the file in one step, as [`Store::replace`] does.
    fn replace(&self, folder: &Path, content: &[u8]) -> Result<(), PortError>;

    /// A new number that tells this computer from the others with the same
    /// settings. It is random and says nothing about the computer.
    fn new_computer(&self) -> Result<String, PortError>;
}

/// The ports a route needs.
#[derive(Clone, Copy)]
pub struct Ports<'a> {
    pub catalog: &'a dyn Catalog,
    pub launcher: &'a dyn Launcher,
    pub automations: &'a dyn Automations,
    pub clipboard: &'a dyn Clipboard,
    pub session: &'a dyn Session,
    pub titles: &'a dyn WindowTitles,
    pub network: &'a dyn Network,
    pub scripts: &'a dyn ScriptEngine,
    pub clock: &'a dyn Clock,
}

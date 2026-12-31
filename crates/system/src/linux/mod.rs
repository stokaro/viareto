//! Linux: desktop entries for the list of apps, their commands for starting
//! them.

mod clipboard;
mod display;
mod ffi;
mod front;
mod global_keys;
mod kwin;
mod login;
mod picker;
mod portal;
mod purpose;
mod registration;
mod role;
mod shell;
mod source;
mod toplevels;
mod windows;

pub use clipboard::copies;
pub use display::only_display;
pub(super) use ffi::integer;
pub use global_keys::{desktop_assigns_keys, desktop_keys};
pub use shell::{linux_program, start_linux_shell};

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use viareto_core::automation::{Context, DEADLINE};
use viareto_core::browsers::{self, Known};
use viareto_core::feature::Platform;
use viareto_core::link::Link;
use viareto_core::ports::{
    App, Automations, Availability, Catalog, HeldKeys, Launcher, NotOpened, Place, PortError,
    Session,
};
use viareto_core::request::{Key, Keys};
use viareto_core::target::{AppId, AutomationTarget, Browser, Family, OpenOptions, Workspaces};
use viareto_core::{say, word};
use x11rb::connection::Connection as _;
use x11rb::protocol::xproto::{ConnectionExt as _, KeyButMask};

use crate::automation;
use crate::containers;
use crate::desktop::{self, Entry};
use crate::found::{self, Found};
use crate::mimeapps;
use crate::profiles::DataFolder;
use crate::workspaces;
use source::Process;
use windows::Owner;

const WEB: &str = "x-scheme-handler/https";

/// How long a program that fails at once is waited for. A browser that starts
/// or hands the link to a running one is not held up by this.
const EARLY_FAILURE: Duration = Duration::from_millis(500);

/// Where Flatpak and Snap put the entries of their apps. A session that was
/// started before one of them was installed does not have it in
/// `XDG_DATA_DIRS`.
const EXPORTS: &[&str] = &["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"];

pub use login::LoginItem;
pub(crate) use picker::picker_place;
pub use purpose::{Shared, start_resident};
pub use registration::Registrar;
pub use role::role_changes;
pub use windows::{end_watch, watch_front};

/// The right to bring a window to the front that came with the click.
///
/// GTK takes the variable away while the program loads, before `main`, so
/// that no child inherits it. The environment that the program was started
/// with still has it.
pub fn activation_token() -> Option<String> {
    let name = "XDG_ACTIVATION_TOKEN";
    std::env::var(name)
        .ok()
        .or_else(|| from_start(&fs::read("/proc/self/environ").ok()?, name))
        .filter(|token| !token.is_empty())
}

fn from_start(environment: &[u8], name: &str) -> Option<String> {
    environment
        .split(|byte| *byte == 0)
        .filter_map(|entry| std::str::from_utf8(entry).ok()?.split_once('='))
        .find(|(key, _)| *key == name)
        .map(|(_, value)| value.to_owned())
}

/// Use the language list for messages, independent of the formats for dates
/// and numbers. An explicit C locale turns off translation.
pub fn languages() -> Vec<String> {
    message_languages(|key| std::env::var(key).ok())
}

fn message_languages(read: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let value = |key: &str| read(key).filter(|s| !s.is_empty());
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(value);
    let Some(locale) = locale else {
        return Vec::new();
    };
    let plain = |tag: &str| matches!(tag.split('.').next(), Some("C" | "POSIX"));
    if plain(&locale) {
        return Vec::new();
    }
    let Some(preferences) = value("LANGUAGE") else {
        return vec![locale];
    };
    preferences
        .split(':')
        .filter(|tag| !tag.is_empty())
        .take_while(|tag| !plain(tag))
        .map(str::to_owned)
        .collect()
}

/// The distribution with its version, and the desktop.
pub fn machine() -> (Option<String>, Option<String>) {
    let release = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
    let name = release
        .lines()
        .find_map(|line| line.strip_prefix("PRETTY_NAME="))
        .map(|name| name.trim_matches('"').to_owned());
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let desktop = variable("XDG_CURRENT_DESKTOP").unwrap_or_else(|| "no name".to_owned());
    let draws = match (variable("WAYLAND_DISPLAY"), variable("DISPLAY")) {
        (Some(_), _) => "Wayland",
        (None, Some(_)) => "X11",
        (None, None) => "no display",
    };
    (name, Some(format!("{desktop}, {draws}")))
}

/// Where a management tool puts the files with policies. Only an administrator
/// can write there.
const POLICIES: &str = "/etc/viareto/policies";

/// What an organization has set.
pub fn policies() -> Result<serde_json::Map<String, serde_json::Value>, PortError> {
    crate::policies::from_folder(Path::new(POLICIES))
}

/// The services of this desktop session.
#[derive(Clone, Debug)]
pub struct System {
    /// The folders with desktop entries. An entry in an earlier one replaces
    /// the entry with the same name in a later one.
    folders: Vec<PathBuf>,
    /// The folders of `PATH`.
    programs: Vec<PathBuf>,
    locales: Vec<String>,
    home: Option<PathBuf>,
    /// The folder with the configuration of the user's apps.
    config: Option<PathBuf>,
    /// The lists of default apps, the most important one first.
    lists: Vec<PathBuf>,
    /// The programs that the session bus starts find the display.
    has_bus: bool,
    is_plasma: bool,
    /// The names of this desktop, the most specific one first.
    desktops: Vec<String>,
    /// The right to come to the front that came with the click.
    activation_token: Option<String>,
}

impl Default for System {
    fn default() -> System {
        System::from_variables(&|name| std::env::var_os(name).filter(|value| !value.is_empty()))
    }
}

impl System {
    fn from_variables(variable: &dyn Fn(&str) -> Option<OsString>) -> System {
        let home = variable("HOME").map(PathBuf::from);
        let data_home = variable("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(home.as_ref()?.join(".local/share")));
        let data_dirs =
            variable("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        let mut folders: Vec<PathBuf> = Vec::new();
        let bases = data_home
            .iter()
            .cloned()
            .chain(std::env::split_paths(&data_dirs))
            .chain(
                data_home
                    .iter()
                    .map(|data| data.join("flatpak/exports/share")),
            )
            .chain(EXPORTS.iter().map(PathBuf::from));
        for base in bases.filter(|base| base.is_absolute()) {
            let folder = base.join("applications");
            if !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .find_map(|name| variable(name))
            .unwrap_or_default();
        let config = variable("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(home.as_ref()?.join(".config")));
        let config_dirs = variable("XDG_CONFIG_DIRS").unwrap_or_else(|| "/etc/xdg".into());
        let desktops: Vec<String> = variable("XDG_CURRENT_DESKTOP")
            .unwrap_or_default()
            .to_string_lossy()
            .split(':')
            .filter(|name| !name.is_empty() && !name.contains('/'))
            .map(str::to_owned)
            .collect();
        let mut names: Vec<String> = desktops
            .iter()
            .map(|name| format!("{}-mimeapps.list", name.to_lowercase()))
            .collect();
        names.push("mimeapps.list".to_owned());
        let is_plasma = desktops.iter().any(|name| name == "KDE");
        // These two tell the bus where the display is when they start.
        let has_bus = is_plasma || desktops.iter().any(|name| name == "GNOME");
        let lists = config
            .iter()
            .cloned()
            .chain(std::env::split_paths(&config_dirs).filter(|path| path.is_absolute()))
            .chain(folders.iter().cloned())
            .flat_map(|folder| {
                names
                    .iter()
                    .map(|name| folder.join(name))
                    .collect::<Vec<_>>()
            })
            .collect();
        System {
            folders,
            lists,
            programs: variable("PATH")
                .map(|path| std::env::split_paths(&path).collect())
                .unwrap_or_default(),
            locales: desktop::locales(&locale.to_string_lossy()),
            config,
            home,
            has_bus,
            is_plasma,
            desktops,
            activation_token: activation_token(),
        }
    }

    /// Only the desktop entries in these folders, the first one first.
    pub fn in_folders(folders: Vec<PathBuf>) -> System {
        System {
            folders,
            ..System::default()
        }
    }

    /// Hands this token to the next app instead of the one in the
    /// environment. A resident application gets one with every click.
    #[must_use]
    pub fn with_activation_token(mut self, token: Option<String>) -> System {
        self.activation_token = token;
        self
    }

    /// The homes that an app may have, as it was installed: each with its
    /// configuration folder and with the name that the app knows it by.
    fn homes(&self, id: &str, exec: &[String]) -> Vec<(PathBuf, PathBuf, PathBuf)> {
        let Some(home) = &self.home else {
            return Vec::new();
        };
        match Package::of(id, exec) {
            Package::None => vec![(
                home.clone(),
                self.config.clone().unwrap_or_else(|| home.join(".config")),
                home.clone(),
            )],
            Package::Flatpak(app) => {
                let own = home.join(".var/app").join(app);
                vec![(own.clone(), own.join("config"), home.clone())]
            }
            Package::Snap(name) => {
                let own = home.join("snap").join(name);
                let common = own.join("common");
                let current = own.join("current");
                vec![
                    (common.clone(), common.clone(), common),
                    (current.clone(), current.join(".config"), current),
                ]
            }
        }
    }

    /// The folders a browser may keep its data in.
    fn data_folders(&self, known: &Known, id: &str, exec: &[String]) -> Vec<DataFolder> {
        let bases = self.homes(id, exec);
        let folders = known.data(Platform::Linux);
        bases
            .iter()
            .flat_map(|(home, config, inside)| {
                folders.iter().map(move |folder| {
                    folder.strip_prefix("~/").map_or_else(
                        || config.join(folder).into(),
                        |below| DataFolder {
                            path: home.join(below),
                            inside: inside.join(below),
                        },
                    )
                })
            })
            .collect()
    }

    /// Every entry with its identity and file, the hidden ones too.
    fn entries(&self) -> Vec<(String, PathBuf, Entry)> {
        let mut seen = HashSet::new();
        let mut entries = Vec::new();
        for folder in &self.folders {
            let mut files = Vec::new();
            collect(folder, &mut files, 0);
            files.sort();
            for path in files {
                let Some(id) = identity(folder, &path) else {
                    continue;
                };
                if seen.contains(&id) {
                    continue;
                }
                let Ok(text) = fs::read(&path) else {
                    continue;
                };
                let text = String::from_utf8_lossy(&text);
                if let Some(entry) = Entry::parse(&text, &self.locales) {
                    seen.insert(id.clone());
                    entries.push((id, path, entry));
                }
            }
        }
        entries
    }

    /// The app for a kind of link, by the rules of the specification.
    fn default_app(&self, kind: &str) -> Option<String> {
        let lists: Vec<String> = self
            .lists
            .iter()
            .filter_map(|file| fs::read_to_string(file).ok())
            .collect();
        let entries = self.entries();
        mimeapps::default_app(&lists, kind, &|app| {
            let id = app.strip_suffix(".desktop").unwrap_or(app);
            entries
                .iter()
                .any(|(found, _, entry)| found == id && self.is_installed(entry))
        })
        .map(|app| app.strip_suffix(".desktop").unwrap_or(&app).to_owned())
    }

    /// The installed app with this identity.
    fn entry(&self, id: &AppId) -> Option<Entry> {
        self.entries()
            .into_iter()
            .find(|(found, _, entry)| id == &AppId::new(found.as_str()) && self.is_installed(entry))
            .map(|(_, _, entry)| entry)
    }

    /// The installed apps that fit.
    fn installed(&self, fits: impl Fn(&str, &Path, &Entry) -> bool) -> Vec<App> {
        self.entries()
            .into_iter()
            .filter(|(id, path, entry)| fits(id, path, entry) && self.is_installed(entry))
            .map(|(id, path, entry)| App {
                workspaces: self.workspaces(&id, &entry),
                id: AppId::new(id),
                is_web_app: entry.is_web_app(),
                name: entry.name,
                path,
            })
            .collect()
    }

    /// The workspaces of Slack, from the package for the system, from Snap or
    /// from Flathub.
    fn workspaces(&self, id: &str, entry: &Entry) -> Workspaces {
        if !["slack", "slack_slack", "com.slack.Slack"].contains(&id) {
            return Workspaces::None;
        }
        let homes = self.homes(id, &entry.exec);
        let folders = homes.into_iter().map(|(_, config, _)| config.join("Slack"));
        workspaces::newest(folders)
    }

    fn is_installed(&self, entry: &Entry) -> bool {
        !entry.hidden
            && entry
                .try_exec
                .as_ref()
                .is_none_or(|program| self.program(program).is_some())
    }

    /// The file a command starts.
    fn program(&self, name: &str) -> Option<PathBuf> {
        let is_program = |path: &Path| {
            fs::metadata(path)
                .is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
        };
        if name.contains('/') {
            return Some(PathBuf::from(name)).filter(|path| is_program(path));
        }
        self.programs
            .iter()
            .map(|folder| folder.join(name))
            .find(|path| is_program(path))
    }

    /// The start of a program in the user's home, without Viareto's streams.
    fn command(&self, name: &str, background: bool) -> Result<Command, PortError> {
        let program = self
            .program(name)
            .ok_or_else(|| PortError::new(say!("linux-no-program", name = name)))?;
        let mut start = Command::new(&program);
        start
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // A signal to Viareto's terminal is not for the program.
            .process_group(0)
            .env_remove("XDG_ACTIVATION_TOKEN")
            .env_remove("DESKTOP_STARTUP_ID");
        // Without a token a compositor leaves the new window behind.
        if !background && let Some(token) = &self.activation_token {
            start
                .env("XDG_ACTIVATION_TOKEN", token)
                .env("DESKTOP_STARTUP_ID", token);
        }
        if let Some(home) = std::env::home_dir().filter(|home| home.is_dir()) {
            start.current_dir(home);
        }
        Ok(start)
    }

    fn start(&self, command: &[String], background: bool) -> Result<(), PortError> {
        let (name, arguments) = command
            .split_first()
            .ok_or_else(|| PortError::new(say!("linux-no-command")))?;
        let mut start = self.command(name, background)?;
        start.args(arguments);
        let program = PathBuf::from(start.get_program());
        let failed =
            |why: &dyn std::fmt::Display| PortError::new(crate::explain(program.display(), why));
        let mut child = start.spawn().map_err(|error| failed(&error))?;
        let started = Instant::now();
        while started.elapsed() < EARLY_FAILURE {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(failed(&status)),
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                Err(error) => return Err(failed(&error)),
            }
        }
        // The system keeps a program that ended until its parent asks.
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}

impl Automations for System {
    fn run(&self, automation: &AutomationTarget, context: &Context) -> Result<(), PortError> {
        automation::run(context, DEADLINE, |file| {
            let mut command = self.command(&automation.run, context.background)?;
            command.args(automation.arguments_for(file));
            Ok(command)
        })
    }
}

/// How an app was installed. Flatpak and Snap give each app a home of its
/// own.
#[derive(Debug, Eq, PartialEq)]
enum Package<'a> {
    None,
    Flatpak(&'a str),
    Snap(&'a str),
}

impl<'a> Package<'a> {
    fn of(id: &'a str, exec: &[String]) -> Package<'a> {
        let is_flatpak = exec
            .first()
            .is_some_and(|program| Path::new(program).ends_with("flatpak"));
        if is_flatpak {
            return Package::Flatpak(id);
        }
        // The command starts with `env` and a hint for the task bar.
        if exec.iter().any(|word| word.starts_with("/snap/bin/")) {
            return Package::Snap(id.split('_').next().unwrap_or(id));
        }
        Package::None
    }
}

/// The desktop entries below a folder.
fn collect(folder: &Path, files: &mut Vec<PathBuf>, depth: u8) {
    // Deeper than anyone nests, and an end for a link that leads in a circle.
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for path in entries.flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            collect(&path, files, depth + 1);
        } else if path.extension().is_some_and(|name| name == "desktop") {
            files.push(path);
        }
    }
}

/// `kde/browser.desktop` has the identity `kde-browser`.
fn identity(folder: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(folder).ok()?.to_str()?;
    Some(relative.strip_suffix(".desktop")?.replace('/', "-"))
}

impl Catalog for System {
    fn browsers(&self) -> Result<Vec<Browser>, PortError> {
        let mut commands: HashMap<AppId, Vec<String>> = HashMap::new();
        let found = self
            .entries()
            .into_iter()
            .filter(|(_, _, entry)| {
                entry.opens(WEB) && entry.is_shown(&self.desktops) && self.is_installed(entry)
            })
            .inspect(|(id, _, entry)| {
                commands.insert(AppId::new(id.as_str()), entry.exec.clone());
            })
            .map(|(id, path, entry)| Found {
                program: entry
                    .exec
                    .first()
                    .and_then(|name| self.program(name))
                    .and_then(|program| Some(program.canonicalize().ok()?.parent()?.to_owned())),
                name: if entry.name.is_empty() {
                    id.clone()
                } else {
                    entry.name
                },
                id: AppId::new(id),
                path,
                is_browser: entry.categories.iter().any(|name| name == "WebBrowser"),
                declares_shortcuts: false,
            })
            .collect();
        let data = |found: &Found, known: &Known| {
            let exec = commands.get(&found.id).map_or(&[][..], Vec::as_slice);
            self.data_folders(known, found.id.as_str(), exec)
        };
        Ok(found::list(found, Platform::Linux, true, &data))
    }

    fn app(&self, id: &AppId) -> Option<App> {
        self.installed(|found, _, _| *id == AppId::new(found)).pop()
    }

    fn app_at(&self, path: &Path) -> Option<App> {
        self.installed(|_, found, _| found == path).pop()
    }

    fn apps_for(&self, scheme: &str) -> Vec<App> {
        let kind = format!("x-scheme-handler/{scheme}");
        let default = self.default_app(&kind);
        let is_default = |id: &str| default.as_deref() == Some(id);
        // A list can name an app that does not declare the scheme itself.
        let mut apps = self.installed(|id, _, entry| is_default(id) || entry.opens(&kind));
        apps.sort_by_key(|app| !is_default(app.id.as_str()));
        apps
    }
}

impl Launcher for System {
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened> {
        if let Some((container, around)) = place.in_container() {
            return containers::open(self, container, &around, links, options);
        }
        let entry = self
            .entry(place.app_id())
            .ok_or_else(|| PortError::new(say!("system-not-installed", name = place.name())))?;
        let family = match place {
            Place::Browser { browser, .. } | Place::Private { browser } => browser.family,
            Place::App { .. } => Family::Other,
        };
        // A browser that runs would open another window.
        if links.is_empty()
            && place.is_any_window()
            && std::env::var_os("WAYLAND_DISPLAY").is_none()
            && front::bring_forward(&window_classes(place.app_id(), &entry))
        {
            return Ok(());
        }
        let launches = browsers::launches(place, links, options, Platform::Linux);
        let takes_all = family != Family::Other;
        let commands: Vec<_> = launches
            .iter()
            .flat_map(|arguments| entry.commands(arguments, takes_all))
            .collect();
        for (opened, command) in commands.iter().enumerate() {
            self.start(command, options.background)
                .map_err(|error| NotOpened { opened, error })?;
        }
        Ok(())
    }

    fn open_with_handler(&self, link: &Link) -> Result<(), PortError> {
        self.start(&["xdg-open".to_owned(), link.to_string()], false)
    }
}

/// The classes that windows of an app can have. An entry that names none
/// leaves the names that toolkits take on their own.
fn window_classes(id: &AppId, entry: &Entry) -> Vec<String> {
    match &entry.window_class {
        Some(class) => vec![class.clone()],
        None => {
            let program = entry.exec.first().map(Path::new);
            let program = program.and_then(|program| program.file_name());
            let program = program.map(|name| name.to_string_lossy().into_owned());
            program.into_iter().chain([id.to_string()]).collect()
        }
    }
}

impl HeldKeys for System {
    fn held(&self) -> Availability<Keys> {
        // XWayland only knows the keys while one of its own windows has the
        // focus, so its answer would be wrong most of the time.
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return Availability::unavailable(word!("linux-keys"));
        }
        held_on_x11().map_or_else(
            |_| Availability::unavailable(word!("linux-no-x")),
            Availability::Available,
        )
    }
}

fn held_on_x11() -> Result<Keys, Box<dyn std::error::Error>> {
    let (connection, screen) = x11rb::connect(None)?;
    let root = connection.setup().roots[screen].root;
    let mask = connection.query_pointer(root)?.reply()?.mask;
    Ok(keys(mask))
}

/// `Mod1` is Alt and `Mod4` is Super in every common keyboard layout.
fn keys(mask: KeyButMask) -> Keys {
    [
        (KeyButMask::SHIFT, Key::Shift),
        (KeyButMask::CONTROL, Key::Control),
        (KeyButMask::MOD1, Key::Alt),
        (KeyButMask::MOD4, Key::Meta),
    ]
    .into_iter()
    .filter(|(flag, _)| mask.contains(*flag))
    .map(|(_, key)| key)
    .collect()
}

impl Session for System {
    fn is_locked(&self) -> Availability<bool> {
        let session = std::env::var("XDG_SESSION_ID").unwrap_or_else(|_| "auto".to_owned());
        let answer = Command::new("loginctl")
            .args(["show-session", &session, "--property=LockedHint", "--value"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output();
        match answer.as_ref().map(|answer| answer.stdout.trim_ascii()) {
            Ok(b"yes") => Availability::Available(true),
            Ok(b"no") => Availability::Available(false),
            _ => Availability::unavailable(word!("linux-session-unknown")),
        }
    }

    /// A browser without a window can go on running. Where the desktop names
    /// no windows, a process has to do.
    fn running(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        if let Some(owners) = self.open_windows() {
            return Availability::Available(self.owners_among(&owners, apps));
        }
        let processes = processes();
        if processes.is_empty() {
            return Availability::unavailable(word!("system-no-processes"));
        }
        let entries = self.entries();
        let runs = |id: &AppId| {
            entries
                .iter()
                .find(|(found, _, _)| id == &AppId::new(found.as_str()))
                .is_some_and(|(id, _, entry)| {
                    let program = entry.exec.first().and_then(|name| self.program(name));
                    let file = program.as_deref().and_then(source::real);
                    processes.iter().any(|process| {
                        process.is_in_group_of(id)
                            || process.is_program(program.as_deref())
                            || process.is_from(file.as_deref())
                            || process.is_beside(file.as_deref())
                    })
                })
        };
        Availability::Available(apps.iter().filter(|id| runs(id)).cloned().collect())
    }

    fn last_used(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        match self.fronts() {
            Availability::Available(owners) => {
                Availability::Available(self.owners_among(&owners, apps))
            }
            Availability::Unavailable(why) => Availability::Unavailable(why),
        }
    }

    fn focus_session(&self) -> Availability<bool> {
        Availability::unavailable(word!("linux-no-focus"))
    }
}

impl System {
    /// Those of these apps that own one of the windows, each once, in the
    /// order of the windows.
    fn owners_among(&self, owners: &[Owner], apps: &[AppId]) -> Vec<AppId> {
        let entries = self.entries().into_iter();
        let entries: Vec<(AppId, Entry)> = entries
            .map(|(id, _, entry)| (AppId::new(id), entry))
            .filter(|(id, _)| apps.contains(id))
            .collect();
        let mut found: Vec<AppId> = Vec::new();
        for owner in owners {
            let mut own = entries.iter().filter(|(id, entry)| owner.is_app(id, entry));
            if let Some((id, _)) = own.next()
                && !found.contains(id)
            {
                found.push(id.clone());
            }
        }
        found
    }
}

fn processes() -> Vec<Process> {
    let Ok(entries) = fs::read_dir("/proc") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            name.as_encoded_bytes().iter().all(u8::is_ascii_digit)
        })
        .filter_map(|entry| Process::read_from(&entry.path()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_language_of_messages_has_its_own_order() {
        let list = |vars: &[(&str, &str)]| {
            message_languages(|name| {
                vars.iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| (*v).to_owned())
            })
        };
        assert_eq!(
            list(&[
                ("LANG", "en_US"),
                ("LC_MESSAGES", "ru_RU.UTF-8"),
                ("LC_ALL", "")
            ]),
            ["ru_RU.UTF-8"]
        );
        assert_eq!(
            list(&[("LC_ALL", "en_US"), ("LC_MESSAGES", "ru_RU")]),
            ["en_US"]
        );
        assert_eq!(
            list(&[("LANG", "en"), ("LANGUAGE", ":de:ru::en")]),
            ["de", "ru", "en"]
        );
        assert_eq!(list(&[("LANG", "ru"), ("LANGUAGE", "de:C:ru")]), ["de"]);
        for name in ["C", "POSIX", "C.UTF-8"] {
            assert!(list(&[("LC_ALL", name), ("LANGUAGE", "ru"), ("LANG", "ru")]).is_empty());
        }
        assert!(list(&[]).is_empty());
    }
    use std::collections::BTreeMap;

    fn system(variables: &[(&str, &str)]) -> System {
        let variables: BTreeMap<&str, &str> = variables.iter().copied().collect();
        System::from_variables(&|name| variables.get(name).map(OsString::from))
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[test]
    fn a_variable_is_found_in_the_environment_of_the_start() {
        let environment = b"HOME=/home/me\0TOKEN2=no\0BAD=\xff\0TOKEN=a=b\0";
        assert_eq!(from_start(environment, "TOKEN").as_deref(), Some("a=b"));
        assert_eq!(from_start(environment, "OTHER"), None);
        assert_eq!(from_start(b"", "TOKEN"), None);
    }

    #[test]
    fn the_folders_are_searched_in_the_order_of_the_specification() {
        let found = system(&[
            ("HOME", "/home/me"),
            ("XDG_DATA_DIRS", "/a:relative:/usr/share:/a"),
        ]);
        assert_eq!(
            found.folders,
            [
                "/home/me/.local/share/applications",
                "/a/applications",
                "/usr/share/applications",
                "/home/me/.local/share/flatpak/exports/share/applications",
                "/var/lib/flatpak/exports/share/applications",
                "/var/lib/snapd/desktop/applications",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn an_app_is_found_by_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let apps = folder.path().join("applications");
        let entry = |name: &str, command: &str| {
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec={command}\n")
        };
        let chat = apps.join("org.example.Chat.desktop");
        write(&chat, &entry("Chat", "/bin/true %u"));
        let page = apps.join("chrome-abc-Default.desktop");
        write(
            &page,
            &entry(
                "Mail",
                "/bin/true --profile-directory=Default --app-id=abc %U",
            ),
        );
        let elsewhere = folder.path().join("other/org.example.Chat.desktop");
        write(&elsewhere, &entry("Chat", "/bin/true"));

        let system = system(&[("XDG_DATA_DIRS", folder.path().to_str().unwrap())]);
        let found = system.app_at(&chat).expect("the app is installed");
        assert_eq!(found.id.as_str(), "org.example.Chat");
        assert_eq!((found.name.as_str(), found.is_web_app), ("Chat", false));
        assert!(system.app_at(&page).unwrap().is_web_app);
        assert_eq!(system.app_at(&elsewhere), None);
        assert_eq!(system.app_at(&apps.join("gone.desktop")), None);
    }

    #[test]
    fn the_apps_for_a_scheme_begin_with_the_default_one() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("config");
        let apps = folder.path().join("applications");
        let entry = |name: &str, command: &str, kinds: &str| {
            let text = format!(
                "[Desktop Entry]\nType=Application\nName={name}\nTryExec={command}\nExec={command} %u\n\
                 MimeType={kinds}\n"
            );
            write(&apps.join(format!("{name}.desktop")), &text);
        };
        entry("Chat", "/bin/true", "x-scheme-handler/chat;text/plain;");
        entry("Other", "/bin/true", "text/plain;x-scheme-handler/chat;");
        entry("Gone", "/no/such/program", "x-scheme-handler/chat;");
        entry("Mail", "/bin/true", "x-scheme-handler/mailto;");
        let system = system(&[
            ("XDG_DATA_DIRS", folder.path().to_str().unwrap()),
            ("XDG_CONFIG_HOME", config.to_str().unwrap()),
            ("XDG_CONFIG_DIRS", "/none"),
        ]);
        let names = |scheme: &str| -> Vec<String> {
            let apps = system.apps_for(scheme);
            apps.into_iter().map(|app| app.name).collect()
        };
        assert_eq!(names("chat").len(), 2);
        assert!(names("tg").is_empty());

        for first in ["Other", "Chat"] {
            write(
                &config.join("mimeapps.list"),
                &format!("[Default Applications]\nx-scheme-handler/chat={first}.desktop\n"),
            );
            assert_eq!(names("chat")[0], first);
            assert_eq!(names("chat").len(), 2);
        }
        for app in system.apps_for("chat") {
            assert_eq!(system.app(&app.id), Some(app));
        }
    }

    #[test]
    fn browsers_come_from_the_entries_that_open_web_links() {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().join("home");
        let shared = folder.path().join("shared");
        let entry = |name: &str, more: &str| {
            format!(
                "[Desktop Entry]\nType=Application\nName={name}\nExec=/bin/true %u\n\
                 MimeType=x-scheme-handler/https;\n{more}"
            )
        };
        let web = "Categories=Network;WebBrowser;\n";
        let apps = shared.join("applications");
        write(&apps.join("firefox.desktop"), &entry("Firefox", web));
        write(
            &apps.join("google-chrome.desktop"),
            &entry("Google Chrome", web),
        );
        write(
            &apps.join("google-chrome-beta.desktop"),
            &entry("Google Chrome", web),
        );
        write(
            &apps.join("kde/konqueror.desktop"),
            &entry("Konqueror", web),
        );
        write(
            &apps.join("chat.desktop"),
            &entry("Chat", "Categories=Network;\n"),
        );
        write(
            &apps.join("helper.desktop"),
            &entry("Helper", "NoDisplay=true\n"),
        );
        // The snap of Chromium has such an entry, and it starts nothing.
        write(
            &apps.join("chromium_daemon.desktop"),
            &entry("Chromium", &format!("{web}OnlyShowIn=UbuntuFrame;\n")),
        );
        write(&apps.join("removed.desktop"), &entry("Removed", web));
        write(
            &apps.join("gone.desktop"),
            &entry("Gone", "TryExec=/no/such/program\n"),
        );
        write(
            &apps.join("re.sonny.Junction.desktop"),
            &entry("Junction", web),
        );
        write(
            &apps.join("editor.desktop"),
            "[Desktop Entry]\nType=Application\nName=Editor\nExec=/bin/true %F\nMimeType=text/plain;\n",
        );
        // The user's folder replaces an entry and hides another.
        let own = home.join(".local/share/applications");
        write(&own.join("firefox.desktop"), &entry("My Firefox", web));
        write(
            &own.join("removed.desktop"),
            "[Desktop Entry]\nHidden=true\n",
        );
        let system = system(&[
            ("HOME", home.to_str().unwrap()),
            ("XDG_DATA_DIRS", shared.to_str().unwrap()),
        ]);

        let listed = system.browsers().unwrap();
        let own_entries: Vec<_> = listed
            .iter()
            .filter(|browser| browser.path.starts_with(folder.path()))
            .map(|browser| {
                (
                    browser.id.as_str(),
                    browser.name.as_str(),
                    browser.is_browser,
                )
            })
            .collect();
        assert_eq!(
            own_entries,
            [
                ("chat", "Chat", false),
                ("google-chrome", "Google Chrome", true),
                ("google-chrome-beta", "Google Chrome", true),
                ("kde-konqueror", "Konqueror", true),
                ("firefox", "My Firefox", true),
            ]
        );
        assert_eq!(system.app(&"editor".into()).unwrap().name, "Editor");
        assert_eq!(system.app(&"removed".into()), None);
        assert_eq!(system.app(&"gone".into()), None);
    }

    #[test]
    fn each_kind_of_package_has_its_data_in_another_place() {
        let system = system(&[("HOME", "/home/me")]);
        let folders = |id: &str, exec: &str| -> Vec<(String, String)> {
            let exec: Vec<String> = exec.split(' ').map(str::to_owned).collect();
            let known = browsers::known(&id.into(), Path::new(""), Platform::Linux).unwrap();
            system
                .data_folders(known, id, &exec)
                .into_iter()
                .map(|folder| {
                    (
                        folder.path.display().to_string(),
                        folder.inside.display().to_string(),
                    )
                })
                .collect()
        };
        let same = |path: &str| (path.to_owned(), path.to_owned());
        assert_eq!(
            folders("google-chrome", "/usr/bin/google-chrome-stable %U"),
            [same("/home/me/.config/google-chrome")]
        );
        assert_eq!(
            folders("firefox", "firefox %u"),
            [
                same("/home/me/.mozilla/firefox"),
                same("/home/me/.config/mozilla/firefox"),
            ]
        );
        // The browser finds this folder in its home, because Flatpak puts it
        // there.
        assert_eq!(
            folders(
                "org.mozilla.firefox",
                "/usr/bin/flatpak run --branch=stable org.mozilla.firefox @@u %u @@"
            ),
            [
                (
                    "/home/me/.var/app/org.mozilla.firefox/.mozilla/firefox".to_owned(),
                    "/home/me/.mozilla/firefox".to_owned()
                ),
                same("/home/me/.var/app/org.mozilla.firefox/config/mozilla/firefox"),
            ]
        );
        assert_eq!(
            folders(
                "chromium_chromium",
                "env BAMF_DESKTOP_FILE_HINT=/x.desktop /snap/bin/chromium %U"
            ),
            [
                same("/home/me/snap/chromium/common/chromium"),
                same("/home/me/snap/chromium/current/.config/chromium"),
            ]
        );
    }

    #[test]
    fn a_running_app_is_known_by_its_group_or_its_program() {
        let process = |name: &str, file: &str, group: &str| Process {
            arguments: vec![name.to_owned()],
            file: Some(PathBuf::from(file)),
            group: group.to_owned(),
            ..Process::default()
        };
        let is_of = |process: &Process, id: &str, program: Option<&Path>| {
            process.is_in_group_of(id) || process.is_program(program)
        };
        let gnome = process("/x", "/x", "app-gnome-google\\x2dchrome-1234.scope");
        assert!(is_of(&gnome, "google-chrome", None));
        assert!(!is_of(&gnome, "google-chrome-beta", None));
        assert!(!is_of(&gnome, "chrome", None));
        let flatpak = process("/x", "/x", "app-flatpak-org.mozilla.firefox-9.scope");
        let program = Path::new("/usr/bin/flatpak");
        assert!(is_of(&flatpak, "org.mozilla.firefox", Some(program)));
        let service = process("/x", "/x", "app-firefox@autostart.service");
        assert!(is_of(&service, "firefox", None));
        let plain = process(
            "/usr/lib/firefox/firefox",
            "/usr/lib/firefox/firefox",
            "session-2.scope",
        );
        assert!(is_of(
            &plain,
            "firefox",
            Some(Path::new("/usr/bin/firefox"))
        ));
        assert!(!is_of(
            &plain,
            "chromium",
            Some(Path::new("/usr/bin/chromium"))
        ));
        let other = process("/usr/bin/flatpak", "/usr/bin/flatpak", "session-2.scope");
        assert!(!is_of(&other, "org.mozilla.firefox", Some(program)));
    }

    #[test]
    fn modifier_flags_become_keys() {
        assert_eq!(keys(KeyButMask::default()), Keys::NONE);
        assert_eq!(
            keys(KeyButMask::SHIFT | KeyButMask::MOD4 | KeyButMask::LOCK),
            Keys::NONE.with(Key::Shift).with(Key::Meta)
        );
    }
}

//! The app a link came from.
//!
//! What arrives is a process: the caller on the session bus, or the parent of
//! the program that the desktop started. The app is that process or one that
//! started it, because many apps leave the work to `xdg-open`. Where nobody
//! of them is known, the control group names the app that the desktop
//! started. GLib leaves its helpers without a parent, but the group stays.
//!
//! A sandbox asks a portal, and KDE can start the browser as a service of
//! its own. The sender is lost then, and the window in front is a guess.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rustix::param::clock_ticks_per_second;
use viareto_core::browsers;
use viareto_core::ports::{
    App, Availability, Catalog as _, Guesses, PortError, SourceApps, TitleAccess, WindowTitles,
};
use viareto_core::request::{Confidence, Source, SourceApp};
use viareto_core::target::AppId;

use super::registration::HTTPS;
use super::{System, front, kwin};
use crate::desktop::Entry;

/// More steps than any real way from an app to its helper has.
const STEPS: usize = 16;

/// How long ago somebody typed a command that they still wait for.
const JUST: Duration = Duration::from_secs(3);

/// They ask the desktop for programs in a sandbox and say nothing about them.
const PORTALS: &[&str] = &["xdg-desktop-portal", "flatpak-portal"];

/// They run the file that they get as an argument, and that is the app.
const INTERPRETERS: &[&str] = &["python", "perl", "ruby", "gjs", "bash", "dash", "sh"];

/// Programs that start every app of their kind.
const SHARED: &[&str] = &["flatpak", "snap", "env"];

/// Folders with the programs of many apps.
const COMMON: &[&str] = &["bin", "sbin", "games", "libexec"];

/// A process of this user.
#[derive(Clone, Debug, Default)]
pub struct Process {
    pub parent: u32,
    pub job: Job,
    /// How long it runs.
    pub age: Duration,
    /// The arguments, with the name that the program was started by.
    pub arguments: Vec<String>,
    pub file: Option<PathBuf>,
    /// Where the name that it was started with leads. A browser can have
    /// several names for one start script.
    pub origin: Option<PathBuf>,
    /// The last part of its control group, which desktops name after the app.
    pub group: String,
}

/// What a process has to do with a terminal.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Job {
    #[default]
    Without,
    /// Another job has the keyboard there.
    Behind,
    /// It is part of the job with the keyboard, which began with this process.
    InFront(u32),
}

/// What the way of a link says about the app.
#[derive(Debug, Eq, PartialEq)]
enum Sender {
    App(AppId, String),
    /// Somebody hides it, so the window in front may be the one.
    Hidden(&'static str),
    /// It has no window.
    Service(String),
}

impl Process {
    pub fn read(id: u32) -> Option<Process> {
        Process::read_from(&Path::new("/proc").join(id.to_string()))
    }

    pub fn read_from(folder: &Path) -> Option<Process> {
        let arguments = fs::read(folder.join("cmdline")).ok()?;
        let status = fs::read_to_string(folder.join("stat")).unwrap_or_default();
        let group = fs::read_to_string(folder.join("cgroup")).unwrap_or_default();
        let uptime = fs::read_to_string("/proc/uptime").unwrap_or_default();
        let process = Process {
            parent: parent(&status).unwrap_or_default(),
            job: job(&status).unwrap_or_default(),
            age: age(&status, &uptime).unwrap_or_default(),
            arguments: arguments
                .split(|byte| *byte == 0)
                .map(|argument| String::from_utf8_lossy(argument).into_owned())
                .filter(|argument| !argument.is_empty())
                .collect(),
            file: fs::read_link(folder.join("exe")).ok(),
            origin: None,
            group: last_group(&group),
        };
        let origin = process.programs().first().and_then(|path| real(path));
        Some(Process { origin, ..process })
    }

    /// The names that the program is known by: the one it was started with
    /// and the one of its file, or the script that it runs.
    fn programs(&self) -> Vec<&Path> {
        let first = self.arguments.first().map(Path::new);
        let file = self.file.as_deref();
        let is_interpreter = file.or(first).and_then(file_name).is_some_and(|name| {
            INTERPRETERS.iter().any(|interpreter| {
                name.strip_prefix(interpreter).is_some_and(|version| {
                    version
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || byte == b'.')
                })
            })
        });
        if is_interpreter {
            let script = self.arguments.iter().skip(1);
            let script = script.map(Path::new).find(|path| path.has_root());
            return script.into_iter().collect();
        }
        [first, file].into_iter().flatten().collect()
    }

    fn is_portal(&self) -> bool {
        let is_snap = || {
            self.programs().iter().any(|path| path.ends_with("snap"))
                && self.arguments.get(1).is_some_and(|word| word == "userd")
        };
        self.programs()
            .iter()
            .filter_map(|path| file_name(path))
            .any(|name| PORTALS.iter().any(|portal| name.starts_with(portal)))
            || is_snap()
    }

    /// Whether the app of this entry runs in this process.
    pub fn is_program(&self, program: Option<&Path>) -> bool {
        program.is_some_and(|program| {
            let is_shared = file_name(program).is_some_and(|name| SHARED.contains(&name));
            !is_shared
                && self
                    .programs()
                    .iter()
                    .any(|own| *own == program || own.file_name() == program.file_name())
        })
    }

    /// Whether this process was started by another name of the same file, which
    /// is where the links of the name end.
    pub fn is_from(&self, file: Option<&Path>) -> bool {
        file.is_some_and(|file| {
            let is_shared = file_name(file).is_some_and(|name| SHARED.contains(&name));
            !is_shared && self.origin.as_deref() == Some(file)
        })
    }

    /// Whether this process is the browser that `file` starts. Chrome, Edge and
    /// Vivaldi replace their arguments with the name of their own file, so the
    /// name in the entry is lost. The start script is in the same folder.
    pub fn is_beside(&self, file: Option<&Path>) -> bool {
        let folder = |path: Option<&Path>| {
            let folder = path?.parent()?;
            let is_common = file_name(folder).is_none_or(|name| COMMON.contains(&name));
            (!is_common).then(|| folder.to_owned())
        };
        let own = folder(self.file.as_deref());
        own.is_some() && own == folder(file)
    }

    /// Whether the desktop started this process, or one that started it, for
    /// the app with this identity.
    pub fn is_in_group_of(&self, id: &str) -> bool {
        group_is_of(&self.group, id)
    }
}

/// The file that a whole path leads to.
pub fn real(path: &Path) -> Option<PathBuf> {
    path.has_root()
        .then(|| fs::canonicalize(path).ok())
        .flatten()
}

/// systemd names the group `app-<launcher>-<id>-<number>.scope` and writes a
/// dash in the identity as `\x2d`. The bus names it `dbus-<number>-<id>@…`,
/// and Snap `snap.<snap>.<app>-<number>.scope`.
/// <https://systemd.io/DESKTOP_ENVIRONMENTS/>
fn group_is_of(group: &str, id: &str) -> bool {
    if let Some(name) = group.strip_prefix("snap.") {
        let app = id.replace('_', ".");
        return name
            .strip_prefix(app.as_str())
            .is_some_and(|rest| rest.starts_with(['-', '.']));
    }
    let escaped = id.replace('-', "\\x2d");
    (group.starts_with("app-") || group.starts_with("dbus-"))
        && group.split(['-', '@']).any(|part| {
            part == escaped
                || [".service", ".scope"]
                    .iter()
                    .any(|kind| part.strip_suffix(kind) == Some(&escaped))
        })
}

fn file_name(path: &Path) -> Option<&str> {
    path.file_name()?.to_str()
}

/// The fourth field, behind the name of the program, which can have spaces
/// and brackets of its own.
fn parent(status: &str) -> Option<u32> {
    let (_, rest) = status.rsplit_once(')')?;
    rest.split_whitespace().nth(1)?.parse().ok()
}

/// The fifth field is the group of the process, the seventh its terminal, and
/// the eighth the group that has the keyboard there.
fn job(status: &str) -> Option<Job> {
    let (_, rest) = status.rsplit_once(')')?;
    let mut fields = rest.split_whitespace().skip(2);
    let (group, _, terminal, front) = (
        fields.next()?,
        fields.next()?,
        fields.next()?,
        fields.next()?,
    );
    Some(match terminal {
        "0" => Job::Without,
        _ if group == front => Job::InFront(front.parse().ok()?),
        _ => Job::Behind,
    })
}

/// The twenty-second field is when the process started. It counts from the
/// start of the system, as `uptime` does.
fn age(status: &str, uptime: &str) -> Option<Duration> {
    let (_, rest) = status.rsplit_once(')')?;
    let started: f64 = rest.split_whitespace().nth(19)?.parse().ok()?;
    let now: f64 = uptime.split_whitespace().next()?.parse().ok()?;
    let started = started / clock_ticks_per_second() as f64;
    Duration::try_from_secs_f64((now - started).max(0.0)).ok()
}

/// Whether the user has just given the command that this process is part of in
/// a terminal. `None` when no terminal had to do with it. What an agent or a
/// service runs has no terminal, and an agent has one itself. An agent that
/// lets its commands use the terminal has been there for longer.
fn is_typed(start: u32, process: &dyn Fn(u32) -> Option<Process>) -> Option<bool> {
    let first = process(start)?;
    match first.job {
        Job::Without => {}
        Job::Behind => return Some(false),
        Job::InFront(command) => {
            let age = process(command).map_or(first.age, |command| command.age);
            return Some(age < JUST);
        }
    }
    let mut at = first.parent;
    for _ in 0..STEPS {
        let above = (at > 1).then(|| process(at)).flatten()?;
        if above.job != Job::Without {
            return Some(false);
        }
        at = above.parent;
    }
    None
}

fn last_group(groups: &str) -> String {
    let last = groups.trim_end().rsplit('/').next();
    last.unwrap_or_default().to_owned()
}

/// An installed app with the program that its entry starts.
struct Installed {
    id: String,
    entry: Entry,
    program: Option<PathBuf>,
    /// Where the links of the program end.
    file: Option<PathBuf>,
}

impl Installed {
    fn is_browser(&self) -> bool {
        self.entry.mime_types.iter().any(|kind| kind == HTTPS)
    }

    fn sender(&self) -> Sender {
        let name = if self.entry.name.is_empty() {
            self.id.clone()
        } else {
            self.entry.name.clone()
        };
        Sender::App(AppId::new(self.id.as_str()), name)
    }
}

/// The app of a process: the one whose program it is. Several entries can
/// start one program, and the group says which of them it was.
fn app_of<'a>(process: &Process, apps: &'a [Installed]) -> Option<&'a Installed> {
    let one_of = |is_own: &dyn Fn(&Installed) -> bool| {
        let own = || apps.iter().filter(|app| is_own(app));
        own()
            .find(|app| process.is_in_group_of(&app.id))
            .or_else(|| own().find(|app| !app.entry.no_display))
            .or_else(|| own().next())
    };
    one_of(&|app| process.is_program(app.program.as_deref()))
        .or_else(|| one_of(&|app| process.is_from(app.file.as_deref())))
        .or_else(|| one_of(&|app| app.is_browser() && process.is_beside(app.file.as_deref())))
}

/// Follows the way of the link back. `group` is the control group that the
/// link came out of.
fn trace(
    start: u32,
    group: &str,
    apps: &[Installed],
    services: &dyn Fn(&str) -> Option<String>,
    process: &dyn Fn(u32) -> Option<Process>,
) -> Sender {
    let mut at = start;
    for _ in 0..STEPS {
        // The first process of a session has no app.
        let Some(found) = (at > 1).then(|| process(at)).flatten() else {
            break;
        };
        if found.is_portal() {
            return Sender::Hidden("the app runs in a sandbox, and the desktop does not name it");
        }
        if let Some(app) = app_of(&found, apps) {
            let browser = || {
                let above = process(found.parent)?;
                app_of(&above, apps).filter(|app| app.is_browser())
            };
            // A browser starts the program of an add-on, which has an entry
            // for its name only. The user is in the browser.
            let is_add_on = app.entry.no_display && !app.is_browser();
            let browser = is_add_on.then(browser).flatten();
            return browser.unwrap_or(app).sender();
        }
        at = found.parent;
    }
    let by_id = |id: &str| apps.iter().find(|app| app.id == id);
    if let Some(app) = apps.iter().find(|app| group_is_of(group, &app.id)) {
        // KDE starts the browser as an app of its own.
        if browsers::is_own(&AppId::new(app.id.as_str())) {
            return Sender::Hidden("the desktop does not say which app opened the link");
        }
        return app.sender();
    }
    if let Some(app) = services(group).and_then(|id| by_id(&id)) {
        return app.sender();
    }
    if group.ends_with(".service") && !group.starts_with("app-") {
        return Sender::Service(format!(
            "a program without a window sent the link ({group})"
        ));
    }
    Sender::Hidden("the program that sent the link belongs to no installed app")
}

fn is_on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

fn app_of_window<'a>(window: &front::Active, apps: &'a [Installed]) -> Option<&'a Installed> {
    let mut fitting = apps.iter().filter(|app| {
        let classes = super::window_classes(&AppId::new(app.id.as_str()), &app.entry);
        window.is_one_of(&classes)
    });
    // The same app can be here twice, for example from the system and as a
    // snap. The process alone is not enough: in a sandbox it has another
    // number.
    let by_process = || app_of(&Process::read(window.process?)?, apps);
    match (fitting.next(), fitting.next()) {
        (Some(app), None) => Some(app),
        (Some(app), Some(_)) => by_process().or(Some(app)),
        (None, _) => by_process(),
    }
}

impl System {
    fn apps(&self) -> Vec<Installed> {
        self.entries()
            .into_iter()
            .filter(|(_, _, entry)| self.is_installed(entry))
            .map(|(id, _, entry)| {
                let program = entry.exec.first().and_then(|name| self.program(name));
                Installed {
                    id,
                    file: program.as_deref().and_then(real),
                    program,
                    entry,
                }
            })
            .collect()
    }

    /// The app that a service of the user's systemd belongs to, when the bus
    /// starts the app through it. The terminal of GNOME is one.
    fn app_of_service(&self, unit: &str) -> Option<String> {
        let wanted = format!("SystemdService={unit}");
        self.folders
            .iter()
            .filter_map(|folder| Some(folder.parent()?.join("dbus-1/services")))
            .filter_map(|folder| fs::read_dir(folder).ok())
            .flat_map(|files| files.flatten())
            .find_map(|file| {
                let text = fs::read_to_string(file.path()).ok()?;
                let mut lines = text.lines().map(str::trim);
                if !lines.any(|line| line == wanted) {
                    return None;
                }
                let name = text
                    .lines()
                    .find_map(|line| line.trim().strip_prefix("Name="));
                Some(name?.to_owned())
            })
    }

    /// The app of the window that the user looks at.
    fn in_front(&self, apps: &[Installed]) -> Option<SourceApp> {
        let app = if is_on_wayland() {
            let id = kwin::active_app()?;
            apps.iter().find(|app| app.id == id)?
        } else {
            app_of_window(&front::active()?, apps)?
        };
        let Sender::App(id, name) = app.sender() else {
            return None;
        };
        (!browsers::is_own(&id)).then_some(SourceApp {
            id,
            name,
            confidence: Confidence::Likely,
        })
    }
}

impl SourceApps for System {
    fn source(&self, process: Option<u32>) -> Source {
        let own = || Process::read_from(Path::new("/proc/self"));
        let (start, group) = match process {
            Some(id) => (id, Process::read(id).map(|process| process.group)),
            None => (
                std::os::unix::process::parent_id(),
                own().map(|process| process.group),
            ),
        };
        let apps = self.apps();
        let services = |unit: &str| self.app_of_service(unit);
        let group = group.unwrap_or_default();
        match trace(start, &group, &apps, &services, &Process::read) {
            Sender::App(id, name) => Source::Known(SourceApp {
                id,
                name,
                confidence: Confidence::Certain,
            }),
            Sender::Service(why) => Source::Unknown(why),
            Sender::Hidden(why) => self
                .in_front(&apps)
                .map_or_else(|| Source::Unknown(why.to_owned()), Source::Known),
        }
    }

    /// An app that passes a token on needs no answer from here. On Wayland
    /// only KWin says which app is in front.
    fn is_awaited(&self, process: Option<u32>, source: &Source) -> bool {
        let start = process.unwrap_or_else(std::process::id);
        if let Some(is_typed) = is_typed(start, &Process::read) {
            return is_typed;
        }
        let Source::Known(app) = source else {
            return false;
        };
        if app.confidence != Confidence::Certain {
            return false;
        }
        let apps = self.apps();
        // A command of an agent can have lost everybody but the group of the
        // terminal that the agent runs in.
        let is_terminal = apps.iter().any(|one| {
            let kinds = &one.entry.categories;
            one.id == app.id.as_str() && kinds.iter().any(|kind| kind == "TerminalEmulator")
        });
        !is_terminal && self.in_front(&apps).is_some_and(|front| front.id == app.id)
    }

    fn source_at(&self, path: &Path) -> Option<App> {
        self.app_at(path)
    }

    /// With systemd, Plasma starts the browser as a service of its own. Only
    /// the apps that use GLib go over the bus and keep their name.
    fn guesses(&self) -> Guesses {
        if self.is_plasma {
            Guesses::Mostly
        } else if is_on_wayland() {
            Guesses::Never
        } else {
            Guesses::Sometimes
        }
    }
}

/// The desktop names one window, the one in front. When it belongs to another
/// app, the click came from somewhere else.
impl WindowTitles for System {
    fn title(&self, source: &Source) -> Availability<String> {
        let Source::Known(app) = source else {
            return Availability::unavailable("nobody knows the app that the link came from");
        };
        if let TitleAccess::Never(why) = self.access() {
            return Availability::unavailable(why);
        }
        let window = if is_on_wayland() {
            kwin::active_window().map(|window| (AppId::new(window.app), Some(window.title)))
        } else {
            front::active().and_then(|window| {
                let apps = self.apps();
                let owner = app_of_window(&window, &apps)?;
                Some((AppId::new(owner.id.as_str()), window.title()))
            })
        };
        match window {
            Some((owner, title)) if owner == app.id => title.map_or(
                Availability::unavailable("the window has no title"),
                Availability::Available,
            ),
            Some(_) => Availability::unavailable("a window of another app is in front"),
            None => Availability::unavailable("the desktop did not name the window in front"),
        }
    }

    fn access(&self) -> TitleAccess {
        if is_on_wayland() && !self.is_plasma {
            TitleAccess::Never("this desktop does not tell a program which window is in front")
        } else {
            TitleAccess::Open
        }
    }

    fn ask_for_access(&self) -> Result<(), PortError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// An entry as an app installs it.
    fn app(id: &str, exec: &str) -> Installed {
        let text = format!("[Desktop Entry]\nType=Application\nName={id} app\nExec={exec}\n");
        let entry = Entry::parse(&text, &[]).unwrap();
        Installed {
            id: id.to_owned(),
            program: entry
                .exec
                .first()
                .map(|name| Path::new("/usr/bin").join(name)),
            file: None,
            entry,
        }
    }

    /// The entries that have more than a name and a command.
    fn with(id: &str, exec: &str, change: impl Fn(&mut Entry)) -> Installed {
        let mut app = app(id, exec);
        change(&mut app.entry);
        app
    }

    /// A process: its number, its parent, its file and its arguments.
    fn process(parent: u32, file: &str, arguments: &str) -> Process {
        Process {
            parent,
            arguments: arguments.split(' ').map(str::to_owned).collect(),
            file: Some(file.into()),
            ..Process::default()
        }
    }

    #[test]
    fn a_command_in_a_terminal_was_typed() {
        // The number, the name, the state, the parent, the group, the session,
        // the terminal, and the group with the keyboard.
        assert_eq!(job("9 (a) b) S 5 9 5 34816 9 0"), Some(Job::InFront(9)));
        assert_eq!(job("9 (sh) S 5 9 5 34816 7 0"), Some(Job::Behind));
        assert_eq!(job("9 (sh) S 5 9 9 0 -1 0"), Some(Job::Without));
        assert_eq!(job(""), None);
        let status = "9 (a) b) S 5 9 5 34816 9 0 0 0 0 0 0 0 0 0 20 0 1 0 1250 9";
        assert_eq!(age(status, "15.00 99.0"), Some(Duration::from_millis(2500)));
        assert_eq!(age("", "15.00 99.0"), None);

        // The terminal, a shell, an agent, and what the agent runs.
        let agent = Job::InFront(12);
        let typed = |jobs: [Job; 5], seconds| {
            let process = |id: u32| {
                let at = usize::try_from(id).ok()?.checked_sub(10)?;
                Some(Process {
                    parent: id - 1,
                    job: *jobs.get(at)?,
                    age: Duration::from_secs(if id == 12 { seconds } else { 0 }),
                    ..Process::default()
                })
            };
            [10, 11, 12, 13, 14, 15].map(|id| is_typed(id, &process))
        };
        let (yes, no) = (Some(true), Some(false));
        let own = [Job::Without, Job::Behind, agent, Job::Without, Job::Without];
        assert_eq!(typed(own, 1), [None, no, yes, no, no, None]);
        // The commands of this one use the terminal.
        let same = [Job::Without, Job::Behind, agent, agent, agent];
        assert_eq!(typed(same, 1), [None, no, yes, yes, yes, None]);
        assert_eq!(typed(same, 60), [None, no, no, no, no, None]);
    }

    fn sender(start: u32, group: &str, processes: Vec<(u32, Process)>) -> Sender {
        let apps = [
            app("org.kde.okular", "okular %U"),
            app("org.kde.konsole", "konsole"),
            app("org.gnome.Evince", "evince %U"),
            app("org.gnome.Terminal", "gnome-terminal"),
            app("thunderbird", "/usr/bin/thunderbird %u"),
            app("slack", "/usr/bin/slack %U"),
            app("libreoffice-calc", "libreoffice --calc %U"),
            app("libreoffice-writer", "libreoffice --writer %U"),
            app("evince_evince", "/snap/bin/evince %U"),
            app("python3.13", "/usr/bin/python3.13"),
            app("terminator", "terminator"),
            with("chromium", "/usr/bin/chromium %U", |entry| {
                entry.mime_types.push(HTTPS.to_owned());
            }),
            with(
                "org.kde.plasma.browser_integration.host",
                "plasma-browser-integration-host",
                |entry| entry.no_display = true,
            ),
            app("com.stokaro.viareto", "viareto --open-link %U"),
        ];
        let processes: HashMap<u32, Process> = processes.into_iter().collect();
        let services = |unit: &str| {
            (unit == "gnome-terminal-server.service").then(|| "org.gnome.Terminal".to_owned())
        };
        trace(start, group, &apps, &services, &|id| {
            processes.get(&id).cloned()
        })
    }

    fn is(id: &str) -> Sender {
        Sender::App(id.into(), format!("{id} app"))
    }

    // The processes below were recorded on Ubuntu 24.04 with GNOME and on
    // Debian 13 with Plasma.

    #[test]
    fn the_caller_is_the_app() {
        let evince = process(1, "/usr/bin/evince", "evince /home/me/page.pdf");
        assert_eq!(sender(50, "", vec![(50, evince)]), is("org.gnome.Evince"));
        let file = "/usr/lib/thunderbird/thunderbird-bin";
        let arguments = "/usr/lib/thunderbird/thunderbird --name=thunderbird";
        let mail = process(1, file, arguments);
        assert_eq!(sender(50, "", vec![(50, mail)]), is("thunderbird"));
        let chat = process(1, "/usr/lib/slack/slack", "/usr/lib/slack/slack");
        assert_eq!(sender(50, "", vec![(50, chat)]), is("slack"));
    }

    /// `google-chrome` and `google-chrome-stable` lead to one script. The
    /// entry has the second name, and a terminal can use the first.
    #[test]
    fn another_name_of_the_browser_is_the_browser() {
        let script = Path::new("/opt/google/chrome/google-chrome");
        let mut chrome = app("google-chrome", "/usr/bin/google-chrome-stable %U");
        chrome.file = Some(script.to_owned());
        let mut snap = app("firefox_firefox", "/snap/bin/firefox %u");
        snap.file = Some("/usr/bin/snap".into());
        let apps = [snap, chrome];
        let found = |origin: &str| {
            let name = "/usr/bin/google-chrome";
            let mut process = process(1, "/opt/google/chrome/chrome", name);
            process.origin = Some(origin.into());
            app_of(&process, &apps).map(|app| app.id.as_str())
        };
        assert_eq!(
            found("/opt/google/chrome/google-chrome"),
            Some("google-chrome")
        );
        assert_eq!(found("/opt/other/google-chrome"), None);
        assert_eq!(found("/usr/bin/snap"), None);

        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("browser");
        fs::write(&file, "").unwrap();
        let name = folder.path().join("name");
        std::os::unix::fs::symlink(&file, &name).unwrap();
        assert_eq!(real(&name), Some(fs::canonicalize(&file).unwrap()));
        assert_eq!(real(Path::new("browser")), None);
    }

    /// Recorded with Chrome 159 on Ubuntu 24.04, without a group of its own.
    #[test]
    fn a_browser_that_has_lost_its_name_is_found_by_its_folder() {
        let entry = |id: &str, file: &str, is_hidden: bool| {
            let mut app = with(id, "/usr/bin/google-chrome-stable %U", |entry| {
                entry.mime_types.push(HTTPS.to_owned());
                entry.no_display = is_hidden;
            });
            app.file = Some(file.into());
            app
        };
        let script = "/opt/google/chrome/google-chrome";
        let mut tool = app("tool", "/usr/bin/tool");
        tool.file = Some("/opt/tool/start".into());
        let apps = [
            tool,
            entry("com.google.Chrome", script, true),
            entry("google-chrome", script, false),
            entry("other", "/usr/bin/other", false),
        ];
        let found = |file: &str| {
            let mut process = process(1, file, "");
            process.arguments = vec![format!("{file} --no-first-run about:blank")];
            app_of(&process, &apps).map(|app| app.id.as_str())
        };
        assert_eq!(found("/opt/google/chrome/chrome"), Some("google-chrome"));
        assert_eq!(found("/opt/google/chrome-beta/chrome"), None);
        // Many programs share a folder like that, and only a browser is known
        // by its folder.
        assert_eq!(found("/usr/bin/something"), None);
        assert_eq!(found("/opt/tool/helper"), None);
    }

    #[test]
    fn a_helper_leads_to_the_app_that_started_it() {
        let way = vec![
            (
                54,
                process(53, "/usr/bin/kde-open", "kde-open https://a.example"),
            ),
            (
                53,
                process(
                    52,
                    "/usr/bin/dash",
                    "/bin/sh /usr/bin/xdg-open https://a.example",
                ),
            ),
            (52, process(51, "/usr/bin/dash", "/bin/sh /home/me/open.sh")),
            (
                51,
                process(1, "/usr/bin/konsole", "konsole -e /home/me/open.sh"),
            ),
        ];
        assert_eq!(sender(54, "", way), is("org.kde.konsole"));
        // The nearest app counts, not the terminal it was started from.
        let way = vec![
            (52, process(51, "/usr/bin/okular", "okular page.pdf")),
            (51, process(1, "/usr/bin/konsole", "konsole")),
        ];
        assert_eq!(sender(52, "", way), is("org.kde.okular"));
    }

    /// KDE's menu runs in the program of its add-on. Recorded on Debian 13.
    #[test]
    fn the_program_of_an_add_on_leads_to_the_browser() {
        let host = "/usr/bin/plasma-browser-integration-host";
        let way = |browser: Process| {
            let arguments = format!("{host} chrome-extension://abc/");
            vec![(52, process(51, host, &arguments)), (51, browser)]
        };
        let file = "/usr/lib/chromium/chromium";
        let browser = process(1, file, file);
        assert_eq!(sender(52, "", way(browser)), is("chromium"));
        let terminal = process(1, "/usr/bin/konsole", "konsole");
        let own = is("org.kde.plasma.browser_integration.host");
        assert_eq!(sender(52, "", way(terminal)), own);
    }

    #[test]
    fn a_script_is_the_app_and_not_its_interpreter() {
        let python = "/usr/bin/python3.13";
        let script = process(1, python, "/usr/bin/python3 /usr/bin/terminator");
        assert_eq!(sender(50, "", vec![(50, script)]), is("terminator"));
        let unknown = process(1, python, "python3 /home/me/tool.py");
        let found = sender(50, "session-2.scope", vec![(50, unknown)]);
        assert!(matches!(found, Sender::Hidden(_)), "{found:?}");
    }

    #[test]
    fn the_group_names_an_app_whose_helper_has_no_parent() {
        let opener = || vec![(50, process(1, "/usr/bin/gio", "gio open https://a.example"))];
        let named = |group: &str| sender(50, group, opener());
        assert_eq!(
            named("app-gnome-libreoffice\\x2dwriter-4242.scope"),
            is("libreoffice-writer")
        );
        assert_eq!(
            named("app-org.kde.okular@0123456789abcdef.service"),
            is("org.kde.okular")
        );
        assert_eq!(
            named("dbus-:1.2-org.gnome.Evince@0.service"),
            is("org.gnome.Evince")
        );
        assert_eq!(
            named("snap.evince.evince-90307f4a-a159-4410-bdd5-e15708735cf7.scope"),
            is("evince_evince")
        );
        assert_eq!(
            named("gnome-terminal-server.service"),
            is("org.gnome.Terminal")
        );
    }

    #[test]
    fn a_lost_sender_is_hidden_and_a_service_is_not() {
        let portal = process(
            1,
            "/usr/libexec/xdg-desktop-portal",
            "/usr/libexec/xdg-desktop-portal",
        );
        let found = sender(50, "xdg-desktop-portal.service", vec![(50, portal)]);
        assert!(matches!(found, Sender::Hidden(_)), "{found:?}");
        // KDE made a service for Viareto itself.
        let found = sender(1, "app-com.stokaro.viareto@12.service", Vec::new());
        assert!(matches!(found, Sender::Hidden(_)), "{found:?}");
        let found = sender(1, "run-r12.service", Vec::new());
        assert!(matches!(found, Sender::Service(_)), "{found:?}");
    }

    #[test]
    fn a_circle_of_parents_ends() {
        let one = process(51, "/usr/bin/dash", "/bin/sh a");
        let two = process(50, "/usr/bin/dash", "/bin/sh b");
        let found = sender(50, "", vec![(50, one), (51, two)]);
        assert!(matches!(found, Sender::Hidden(_)), "{found:?}");
    }

    #[test]
    fn the_parent_is_read_behind_any_name() {
        assert_eq!(parent("50 (a) b) S 51 50 50 0"), Some(51));
        assert_eq!(parent("50 (sh) S 1 50"), Some(1));
        assert_eq!(parent(""), None);
        assert_eq!(
            last_group("0::/user.slice/app-a-1.scope\n"),
            "app-a-1.scope"
        );
    }

    #[test]
    fn this_process_has_a_parent() {
        let own = Process::read(std::process::id()).unwrap();
        assert_eq!(own.parent, std::os::unix::process::parent_id());
        assert!(!own.arguments.is_empty());
        assert!(own.file.is_some());
    }
}

//! Windows: the registry for the list of apps, their programs for starting
//! them.

mod calendar;
mod clipboard;
mod ffi;
mod focus;
mod login;
mod policies;
mod registration;
mod source;

use std::os::windows::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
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
use windows_registry::{CURRENT_USER, Key as RegistryKey, LOCAL_MACHINE};

use crate::automation;
use crate::containers;
use crate::found;
use crate::fronts::Fronts;
use crate::profiles::DataFolder;
use crate::programs::{self, Program};
use crate::registered::{self, Registered, Tree};
use crate::web_app::Shortcut;
use crate::workspaces;

/// How long a program that fails at once is waited for. A browser that starts
/// or hands the link to a running one is not held up by this.
const EARLY_FAILURE: Duration = Duration::from_millis(500);

/// `CREATE_NO_WINDOW` for the start of a process.
const NO_WINDOW: u32 = 0x0800_0000;

pub use clipboard::copies;
pub(crate) use ffi::{Job, ahead_of_utc, give_foreground};
pub use focus::watch_focus_sessions;
pub use login::LoginItem;
pub use policies::policies;
pub use registration::{Registrar, role_changes};

/// The name and the version of the system. The registry calls Windows 11
/// "Windows 10" to this day, and only the build tells them apart.
pub fn version() -> Option<String> {
    let key = LOCAL_MACHINE
        .open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion")
        .ok()?;
    let build = key.get_string("CurrentBuild").ok()?;
    let name = key.get_string("ProductName").ok()?;
    let name = match build.parse::<u32>().is_ok_and(|build| build >= 22_000) {
        true => name.replacen("Windows 10", "Windows 11", 1),
        false => name,
    };
    let release = key.get_string("DisplayVersion").unwrap_or_default();
    let revision = key.get_u32("UBR").unwrap_or_default();
    Some(format!("{name} {release} (build {build}.{revision})"))
}

/// The services of this Windows session.
#[derive(Clone, Debug, Default)]
pub struct System {
    /// A key of the user's that stands in for the whole registry.
    root: Option<String>,
}

struct Hive {
    key: &'static RegistryKey,
    /// Put before every path.
    base: String,
}

impl Hive {
    fn open(&self, path: &str) -> Option<RegistryKey> {
        self.key.open(format!("{}{path}", self.base)).ok()
    }
}

impl Tree for Hive {
    fn keys(&self, path: &str) -> Vec<String> {
        self.open(path)
            .and_then(|key| Some(key.keys().ok()?.collect()))
            .unwrap_or_default()
    }

    fn names(&self, path: &str) -> Vec<String> {
        self.open(path)
            .and_then(|key| Some(key.values().ok()?.map(|(name, _)| name).collect()))
            .unwrap_or_default()
    }

    fn text(&self, path: &str, name: &str) -> Option<String> {
        let text = self.open(path)?.get_string(name).ok()?;
        if text.starts_with('@') {
            return ffi::resource_text(&text);
        }
        Some(expand(&text, &|name| std::env::var(name).ok()))
    }
}

/// Fills variables such as `%ProgramFiles%`. A code such as `%1` stays.
fn expand(text: &str, variable: &dyn Fn(&str) -> Option<String>) -> String {
    let mut parts = text.split('%');
    let mut filled = parts.next().unwrap_or_default().to_owned();
    let mut rest = parts.peekable();
    while let Some(part) = rest.next() {
        // A variable needs a percent sign after its name as well.
        match (rest.peek().is_some() && !part.is_empty())
            .then(|| variable(part))
            .flatten()
        {
            Some(value) => {
                filled.push_str(&value);
                filled.push_str(rest.next().unwrap_or_default());
            }
            None => {
                filled.push('%');
                filled.push_str(part);
            }
        }
    }
    filled
}

impl System {
    /// Reads the registrations below this key of the user instead of the
    /// system's own.
    pub fn in_key(root: impl Into<String>) -> System {
        System {
            root: Some(root.into()),
        }
    }

    fn registered(&self) -> Vec<Registered> {
        self.read(registered::apps)
    }

    /// The program for the links of Viareto's own scheme.
    fn own_program(&self) -> Option<PathBuf> {
        self.read(registered::own_program)
    }

    fn read<T>(&self, read: impl Fn(&[&dyn Tree]) -> T) -> T {
        let hive = |key, base: &str| Hive {
            key,
            base: base.to_owned(),
        };
        match &self.root {
            Some(root) => read(&[&hive(CURRENT_USER, &format!("{root}\\"))]),
            None => read(&[&hive(CURRENT_USER, ""), &hive(LOCAL_MACHINE, "")]),
        }
    }

    fn find(&self, id: &AppId) -> Option<Registered> {
        self.registered()
            .into_iter()
            .find(|app| app.found.id == *id)
    }
}

/// Chromium keeps its data in the local application data, Firefox in the part
/// that can move with the user's account.
fn data_folders(known: &Known, id: &AppId) -> Vec<DataFolder> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let (base, kind) = match known.family {
        Family::Firefox => (folder("APPDATA"), "Roaming"),
        _ => (folder("LOCALAPPDATA"), "Local"),
    };
    let Some(base) = base else { return Vec::new() };
    // Windows keeps the new files of a packaged app apart, and the app finds
    // them in the usual place. What was there before the app stays there.
    // https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes
    let own = registered::package(id)
        .zip(folder("LOCALAPPDATA"))
        .map(|(package, local)| {
            let packages = local.join("Packages").join(package);
            packages.join("LocalCache").join(kind)
        });
    let below = |base: &Path, folder: &str| {
        let mut path = base.to_owned();
        // The list has slashes, and Firefox compares the text of a path.
        path.extend(Path::new(folder));
        path
    };
    let folders = known.data(Platform::Windows);
    let own = own.iter().flat_map(|own| {
        folders.iter().map(|folder| DataFolder {
            path: below(own, folder),
            inside: below(&base, folder),
        })
    });
    let usual = folders.iter().map(|folder| below(&base, folder).into());
    own.chain(usual).collect()
}

/// Starts a program and watches it for a moment. `second` is the exit status
/// of one that gave its link to the program that runs already.
fn start(
    program: &Path,
    arguments: &[String],
    background: bool,
    second: Option<i32>,
) -> Result<(), PortError> {
    let is_handed_over = |status: ExitStatus| {
        second.is_some() && status.code() == second && {
            let programs = ffi::programs_with_window(&programs::is_desktop);
            let mut paths = programs.iter().map(|program| program.path.as_os_str());
            paths.any(|path| path.eq_ignore_ascii_case(program))
        }
    };
    let failed =
        |why: &dyn std::fmt::Display| PortError::new(format!("{}: {why}", program.display()));
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(folder) = program.parent().filter(|folder| folder.is_dir()) {
        command.current_dir(folder);
    }
    ffi::keep_streams();
    let mut child = command.spawn().map_err(|error| failed(&error))?;
    if !background {
        ffi::give_foreground(child.id());
    }
    let started = Instant::now();
    while started.elapsed() < EARLY_FAILURE {
        match child.try_wait() {
            Ok(Some(status)) if status.success() || is_handed_over(status) => return Ok(()),
            Ok(Some(status)) => return Err(failed(&status)),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => return Err(failed(&error)),
        }
    }
    Ok(())
}

impl Automations for System {
    fn run(&self, automation: &AutomationTarget, context: &Context) -> Result<(), PortError> {
        automation::run(context, DEADLINE, |file| {
            let mut command = Command::new(&automation.run);
            command
                .args(automation.arguments_for(file))
                // A script would show a console for a moment.
                .creation_flags(NO_WINDOW);
            if let Some(home) = std::env::home_dir().filter(|home| home.is_dir()) {
                command.current_dir(home);
            }
            ffi::keep_streams();
            Ok(command)
        })
    }
}

/// An app that a browser made from a page. It registers for no links, and only
/// the start menu knows it.
fn web_app(id: &AppId) -> Option<(App, PathBuf, Shortcut)> {
    let item = ffi::installed_app(id.as_str())?;
    let app = App {
        id: id.clone(),
        name: item.name,
        // The program would lead to the picture of the browser.
        path: format!(r"shell:AppsFolder\{id}").into(),
        is_web_app: true,
        workspaces: Workspaces::None,
    };
    Some((app, item.program?, Shortcut::read(&item.arguments)?))
}

fn as_app(app: Registered) -> App {
    App {
        id: app.found.id,
        name: app.found.name,
        path: app.found.path,
        is_web_app: false,
        workspaces: Workspaces::None,
    }
}

impl Catalog for System {
    fn browsers(&self) -> Result<Vec<Browser>, PortError> {
        let found = self
            .registered()
            .into_iter()
            .map(|app| app.found)
            // An uninstaller can leave its registration behind.
            .filter(|found| found.path.is_file())
            .collect();
        Ok(found::list(
            found,
            Platform::Windows,
            true,
            &|found, known| data_folders(known, &found.id),
        ))
    }

    fn app(&self, id: &AppId) -> Option<App> {
        match scheme_of(id) {
            Some(scheme) => app_of(scheme),
            None => self.find(id).map(as_app).or_else(|| Some(web_app(id)?.0)),
        }
    }

    fn has_app(&self, id: &AppId) -> bool {
        self.app(id).is_some() || ffi::installed_app(id.as_str()).is_some()
    }

    fn app_at(&self, path: &Path) -> Option<App> {
        let item = ffi::app_item(path);
        let id = item
            .as_ref()
            .and_then(|item| item.id.as_deref())
            .map(AppId::new);
        let program = item
            .as_ref()
            .and_then(|item| item.program.as_deref())
            .unwrap_or(path);
        // Only the arguments tell an app from a page and its browser apart.
        id.as_ref().and_then(|id| Some(web_app(id)?.0)).or_else(|| {
            self.registered()
                .into_iter()
                .find(|app| {
                    app.found.path.as_os_str().eq_ignore_ascii_case(program)
                        || Some(&app.found.id) == id.as_ref()
                })
                .map(as_app)
        })
    }

    fn apps_for(&self, scheme: &str) -> Vec<App> {
        app_of(scheme).into_iter().collect()
    }
}

/// The app that Windows starts for a scheme. Other apps that take the scheme
/// are not named by the system.
fn app_of(scheme: &str) -> Option<App> {
    let class = ffi::class_for(scheme)?;
    let path = ffi::program_for(scheme).unwrap_or_default();
    Some(App {
        id: AppId::new(format!("{scheme}:")),
        name: ffi::app_name_for(scheme)
            .or_else(|| Some(path.file_stem()?.to_string_lossy().into_owned()))
            .unwrap_or(class),
        path,
        is_web_app: false,
        workspaces: match scheme {
            "slack" => slack(),
            _ => Workspaces::None,
        },
    })
}

/// The workspaces of Slack. The installer puts the data into the roaming part
/// of the account, and Windows keeps it apart for the edition of the store and
/// for the package that administrators install.
fn slack() -> Workspaces {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let packages = folder("LOCALAPPDATA").and_then(|local| {
        let packages = std::fs::read_dir(local.join("Packages")).ok()?;
        Some(packages.filter_map(Result::ok).map(|entry| entry.path()))
    });
    let own = packages.into_iter().flatten().filter(|package| {
        let name = package.file_name().unwrap_or_default().to_string_lossy();
        name.to_lowercase().contains("slack")
    });
    let own = own.map(|package| package.join("LocalCache").join("Roaming"));
    let all = folder("APPDATA").into_iter().chain(own);
    workspaces::newest(all.map(|base| base.join("Slack")))
}

/// An app that takes only links with a scheme of its own is registered
/// nowhere as an app. The scheme is its identity here, with a colon, which no
/// registered name of an app ends with.
fn scheme_of(id: &AppId) -> Option<&str> {
    id.as_str()
        .strip_suffix(':')
        .filter(|scheme| !scheme.is_empty())
}

impl Launcher for System {
    fn open(&self, place: &Place, links: &[Link], options: &OpenOptions) -> Result<(), NotOpened> {
        if let Some((container, around)) = place.in_container() {
            return containers::open(self, container, &around, links, options);
        }
        if let Some(scheme) = scheme_of(place.app_id()) {
            return open_with_scheme(scheme, &place.name(), links);
        }
        let Some(app) = self.find(place.app_id()) else {
            let (_, program, app) = web_app(place.app_id())
                .ok_or_else(|| PortError::new(format!("{} is not installed", place.name())))?;
            return open_web_app(&program, &app, links, options.background);
        };
        let program = app.found.path.as_path();
        let known = browsers::known(&app.found.id, program, Platform::Windows);
        let second = known.and_then(Known::second_start);
        let family = match place {
            Place::Browser { browser, .. } | Place::Private { browser } => browser.family,
            Place::App { .. } => Family::Other,
        };
        // A browser that runs would open another window.
        if links.is_empty() && place.is_any_window() && ffi::bring_forward(program) {
            return Ok(());
        }
        if family != Family::Other || links.is_empty() {
            let launches = browsers::launches(place, links, options, Platform::Windows);
            for (opened, arguments) in launches.iter().enumerate() {
                start(program, arguments, options.background, second)
                    .map_err(|error| NotOpened { opened, error })?;
            }
            return Ok(());
        }
        // The registered command has the place for one link.
        for (opened, link) in links.iter().enumerate() {
            let arguments = registered::arguments(&app.command, link.as_str());
            start(program, &arguments, options.background, second)
                .map_err(|error| NotOpened { opened, error })?;
        }
        Ok(())
    }

    fn open_with_handler(&self, link: &Link) -> Result<(), PortError> {
        ffi::open(link.as_str()).map_err(PortError::new)
    }
}

/// Opens each link in a window of the app.
fn open_web_app(
    program: &Path,
    app: &Shortcut,
    links: &[Link],
    background: bool,
) -> Result<(), NotOpened> {
    if links.is_empty() {
        return Ok(start(program, &app.start(), background, None)?);
    }
    for (opened, link) in links.iter().enumerate() {
        app.open(link)
            .and_then(|arguments| start(program, &arguments, background, None))
            .map_err(|error| NotOpened { opened, error })?;
    }
    Ok(())
}

/// Opens links in the app that has registered this scheme. Windows starts it,
/// because a packaged app has no program that could be started here.
fn open_with_scheme(scheme: &str, name: &str, links: &[Link]) -> Result<(), NotOpened> {
    if links.is_empty() {
        return Ok(ffi::open(&format!("{scheme}:")).map_err(PortError::new)?);
    }
    for (opened, link) in links.iter().enumerate() {
        let error = if link.url().scheme() == scheme {
            match ffi::open(link.as_str()) {
                Ok(()) => continue,
                Err(error) => error,
            }
        } else {
            format!("{name} takes only links that begin with {scheme}:")
        };
        return Err(NotOpened {
            opened,
            error: PortError::new(error),
        });
    }
    Ok(())
}

/// Virtual key codes.
/// <https://learn.microsoft.com/en-us/windows/win32/inputdev/virtual-key-codes>
const KEYS: &[(u16, Key)] = &[
    (0x10, Key::Shift),
    (0x11, Key::Control),
    (0x12, Key::Alt),
    (0x5B, Key::Meta),
    (0x5C, Key::Meta),
];

impl HeldKeys for System {
    fn held(&self) -> Availability<Keys> {
        Availability::Available(
            KEYS.iter()
                .filter(|(code, _)| ffi::is_down(*code))
                .map(|&(_, key)| key)
                .collect(),
        )
    }
}

impl Session for System {
    fn is_locked(&self) -> Availability<bool> {
        ffi::is_session_locked().map_or(
            Availability::unavailable("Windows does not say whether the session is locked"),
            Availability::Available,
        )
    }

    /// Edge starts with Windows and stays, and other browsers can too. Only a
    /// window tells that the user has one open.
    fn running(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        let programs = ffi::programs_with_window(&programs::is_desktop);
        Availability::Available(self.owners_among(&programs, apps))
    }

    fn last_used(&self, apps: &[AppId]) -> Availability<Vec<AppId>> {
        match FRONTS.get() {
            Availability::Available(programs) => {
                Availability::Available(self.owners_among(&programs, apps))
            }
            Availability::Unavailable(why) => Availability::Unavailable(why),
        }
    }

    fn focus_session(&self) -> Availability<bool> {
        focus::session().map_or(
            Availability::unavailable("this version of Windows has no focus sessions"),
            Availability::Available,
        )
    }
}

static FRONTS: Fronts<Program> = Fronts::new();

/// Remembers from now on which app is in front.
pub fn watch_front() {
    /// The process has a new number at each start, and it is still the same
    /// program.
    fn note(program: Program) {
        FRONTS.note(Program {
            parent: None,
            ..program
        });
    }

    FRONTS.begin();
    thread::spawn(|| {
        let why = ffi::front::watch(note);
        eprintln!("viareto: nobody tells which window is in front: {why}");
        FRONTS.end(&PortError::new(
            "Windows does not tell which window is in front",
        ));
    });
}

impl System {
    /// Those of these apps that run as one of the programs, each once, in the
    /// order of the programs.
    fn owners_among(&self, programs: &[Program], apps: &[AppId]) -> Vec<AppId> {
        let mut registered = self.registered();
        registered.retain(|app| apps.contains(&app.found.id));
        let mut found: Vec<AppId> = Vec::new();
        for program in programs {
            let package = program.package.as_deref().map(AppId::new);
            let path = program.path.as_os_str();
            let mut paths = registered.iter();
            let id = apps
                .iter()
                .find(|id| package.as_ref() == Some(*id))
                .or_else(|| {
                    let app = paths.find(|app| {
                        let own = app.found.path.as_os_str();
                        own.eq_ignore_ascii_case(path)
                    });
                    app.map(|app| &app.found.id)
                });
            if let Some(id) = id
                && !found.contains(id)
            {
                found.push(id.clone());
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variables_are_filled_and_codes_stay() {
        let filled = |text: &str| {
            expand(text, &|name| {
                (name == "ProgramFiles").then(|| r"C:\Program Files".to_owned())
            })
        };
        assert_eq!(
            filled(r#""%ProgramFiles%\b.exe" "%1""#),
            r#""C:\Program Files\b.exe" "%1""#
        );
        assert_eq!(filled("%1 %2"), "%1 %2");
        assert_eq!(filled("%Unknown%\\x 100%"), "%Unknown%\\x 100%");
        assert_eq!(filled(""), "");
    }

    /// `where` ends with the status 1 when it finds nothing.
    #[test]
    fn a_status_of_a_second_start_counts_only_while_the_program_runs() {
        let windows = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap();
        let program = windows.join(r"System32\where.exe");
        let run = |name: &str, second| start(&program, &[name.to_owned()], true, second);
        assert_eq!(run("where", Some(1)), Ok(()));
        for second in [None, Some(1), Some(2)] {
            // On a busy machine the program can take longer than anybody looks
            // at it, and then it counts as started.
            let fails = || run("viareto-has-no-such-program", second).is_err();
            assert!(crate::handover::is_soon(fails), "{second:?}");
        }
    }

    #[test]
    fn the_system_answers_without_a_crash() {
        let system = System::default();
        assert!(system.browsers().is_ok());
        assert!(matches!(system.held(), Availability::Available(_)));
        let _ = system.is_locked();
        assert_eq!(system.running(&[]), Availability::Available(Vec::new()));
        let own = ffi::process(std::process::id()).expect("this program runs");
        assert_eq!(own.path, std::env::current_exe().unwrap());
        assert_eq!(own.parent, ffi::parent_of_this());
        assert!(
            own.parent.is_some(),
            "the test runner waits for this program"
        );
        assert!(ffi::description(Path::new("C:\\Windows\\explorer.exe")).is_some());
        assert_eq!(ffi::description(Path::new("C:\\no\\such.exe")), None);
        assert!(!ffi::bring_forward(Path::new("C:\\no\\such.exe")));
        assert_eq!(ffi::resource_text("@C:\\no\\such.dll,-1"), None);
        // An app that takes no links from a page is installed as well.
        let settings = "windows.immersivecontrolpanel_cw5n1h2txyewy!\
                        microsoft.windows.immersivecontrolpanel";
        assert!(system.has_app(&settings.into()));
        assert_eq!(system.app(&settings.into()), None);
        assert!(!system.has_app(&"Nobody.NoSuchApp_x!App".into()));
    }
}

//! Viareto as the default browser on Linux: a desktop entry and the lists of
//! default apps.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write as _};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use viareto_core::ports::{
    Availability, DefaultBrowser, NextStep, PortError, Registered, Registration,
};
use viareto_core::say;
use viareto_core::target::AppId;

use super::System;
use crate::{desktop, mimeapps};

/// The entry has the application's identity, which D-Bus activation needs.
pub(super) const ENTRY: &str = "com.stokaro.viareto.desktop";
pub(super) const NAME: &str = "com.stokaro.viareto";

/// Marks an entry that Viareto wrote itself, not a package.
pub(super) const MARK: &str = "X-Viareto-Generated=true";

const HTTP: &str = "x-scheme-handler/http";
pub(super) const HTTPS: &str = "x-scheme-handler/https";
const KINDS: &[&str] = &[HTTP, HTTPS, "text/html", "application/xhtml+xml"];
/// The scheme of Viareto's own commands, which no other browser takes.
const OWN: &str = "x-scheme-handler/viareto";
/// The type of a file with rules, and its description for the desktop.
/// <https://specifications.freedesktop.org/shared-mime-info/latest/>
const RULES: &str = "application/x-viareto-rules";
const TYPES: &str = "com.stokaro.viareto.xml";
const TYPES_TEXT: &str = include_str!("../../linux/com.stokaro.viareto.xml");
/// What tells the session bus how to start Viareto.
const SERVICE: &str = "com.stokaro.viareto.service";
const SERVICE_TEXT: &str = include_str!("../../linux/com.stokaro.viareto.service");
const ICON: &str = "com.stokaro.viareto.svg";
const ICON_TEXT: &str = include_str!("../../linux/com.stokaro.viareto.svg");

/// What puts Viareto into the share menu of KDE Plasma: a description, and
/// the program that KDE starts.
const SHARE_TEXT: &str = include_str!("../../linux/share/metadata.json");
const SHARE_PROGRAM: &str = include_str!("../../linux/share/main.sh");

// `cargo xtask package` puts the same files into the packages.
const ENTRY_TEXT: &str = include_str!("../../linux/com.stokaro.viareto.desktop");
/// Stands for the path of the program in these files.
const PROGRAM: &str = "@PROGRAM@";
/// The line of the entry that makes the desktop call the bus.
const ON_THE_BUS: &str = "DBusActivatable=true\n";
/// A name for the moment in which Viareto looks what the bus knows.
const CHECK: &str = "com.stokaro.viareto.Check";

/// Registers a program as the browser of this user.
#[derive(Clone, Debug)]
pub struct Registrar {
    system: System,
    program: PathBuf,
    /// The desktop's own tool may be asked.
    use_tools: bool,
}

impl Registrar {
    pub fn new(program: PathBuf) -> Registrar {
        Registrar {
            system: System::default(),
            program,
            use_tools: true,
        }
    }

    /// `has_service` lets the desktop pass a link over the session bus. The
    /// command stays for everything that does not know the bus.
    fn entry(&self, has_service: bool) -> String {
        let program = desktop::quote(&self.program.to_string_lossy());
        let entry = ENTRY_TEXT.replace(PROGRAM, &program);
        if has_service {
            entry + MARK + "\n"
        } else {
            entry.replace(ON_THE_BUS, "") + MARK + "\n"
        }
    }

    /// The user's own folder for entries.
    fn own_entry(&self) -> Result<PathBuf, PortError> {
        self.system
            .folders
            .first()
            .map(|folder| folder.join(ENTRY))
            .ok_or_else(|| PortError::new(viareto_core::word!("linux-no-home")))
    }

    /// The file for the session bus, in the user's own folder.
    fn service_file(&self) -> Option<PathBuf> {
        let data = self.system.folders.first()?.parent()?;
        Some(data.join("dbus-1/services").join(SERVICE))
    }

    /// The path of the program for a shell. `None` for one that needs more
    /// than quotes.
    fn quoted(&self) -> Option<String> {
        let program = self.program.to_str()?;
        let is_plain = !program.contains(|c: char| c == '\'' || c == '\\' || c.is_control());
        is_plain.then(|| format!("'{program}'"))
    }

    /// <https://dbus.freedesktop.org/doc/dbus-daemon.1.html>. The bus reads
    /// the command like a shell.
    fn service(&self) -> Option<String> {
        Some(SERVICE_TEXT.replace(PROGRAM, &self.quoted()?))
    }

    /// Whether the session bus starts Viareto from now on. A desktop does not
    /// use the command of an entry that names the bus, so a link would get
    /// lost if the bus did not know the service.
    fn set_service(&self) -> bool {
        let (Some(file), Some(service)) = (self.service_file(), self.service()) else {
            return false;
        };
        self.use_tools
            && (self.system.has_bus || bus_knows_display(&file))
            && replace(&file, &service).is_ok()
            && bus_knows_viareto()
    }

    fn remove_service(&self) {
        let file = self.service_file();
        if file.is_some_and(|file| fs::remove_file(file).is_ok()) && self.use_tools {
            ask_bus("ReloadConfig", &[]);
        }
    }

    /// The user's own file for the icon that the entry names.
    fn icon(&self) -> Option<PathBuf> {
        let data = self.system.folders.first()?.parent()?;
        Some(data.join("icons/hicolor/scalable/apps").join(ICON))
    }

    /// The user's own folder for the types of files.
    fn types(&self) -> Option<PathBuf> {
        let data = self.system.folders.first()?.parent()?;
        Some(data.join("mime"))
    }

    /// Tells the desktop what a file with rules is, or that nobody opens one
    /// any more. Without it such a file is a text, and nothing else changes.
    fn set_type(&self, is_known: bool) {
        let Some(folder) = self.types() else { return };
        let file = folder.join("packages").join(TYPES);
        let is_changed = if is_known {
            replace(&file, TYPES_TEXT).is_ok()
        } else {
            fs::remove_file(&file).is_ok()
        };
        if is_changed && self.use_tools {
            run("update-mime-database", &[folder.as_os_str()]);
        }
    }

    /// The user's own folder for the share menu of KDE Plasma.
    fn share_folder(&self) -> Option<PathBuf> {
        let data = self.system.folders.first()?.parent()?;
        Some(data.join("kpackage/Purpose").join(NAME))
    }

    /// Every other desktop leaves this folder alone.
    fn set_share(&self) -> Option<()> {
        let (folder, program) = (self.share_folder()?, self.quoted()?);
        let file = folder.join("contents/code/main.sh");
        replace(&file, &SHARE_PROGRAM.replace(PROGRAM, &program)).ok()?;
        fs::set_permissions(&file, PermissionsExt::from_mode(0o755)).ok()?;
        // KDE sees the folder only from here on.
        replace(&folder.join("metadata.json"), SHARE_TEXT).ok()
    }

    fn own_list(&self) -> Result<PathBuf, PortError> {
        self.system
            .config
            .as_ref()
            .map(|folder| folder.join("mimeapps.list"))
            .ok_or_else(|| PortError::new(viareto_core::word!("linux-no-home")))
    }

    /// Whether the user's entry is one that Viareto wrote.
    fn has_own_entry(&self) -> bool {
        self.own_entry()
            .and_then(|own| {
                fs::read_to_string(own).map_err(|error| PortError::new(error.to_string()))
            })
            .is_ok_and(|text| text.contains(MARK))
    }

    /// Whether a package brought an entry for all users.
    fn is_packaged(&self) -> bool {
        let mut shared = self.system.folders.iter().skip(1);
        shared.any(|folder| folder.join(ENTRY).is_file())
    }

    /// Takes everything away that Viareto wrote for its own entry.
    fn remove_own_files(&self) -> Result<(), PortError> {
        if !self.has_own_entry() {
            return Ok(());
        }
        let own = self.own_entry()?;
        fs::remove_file(&own)
            .map_err(|error| PortError::new(crate::explain(own.display(), error)))?;
        self.set_type(false);
        self.remove_service();
        if let Some(icon) = self.icon() {
            let _ = fs::remove_file(icon);
        }
        if let Some(folder) = self.share_folder() {
            let _ = fs::remove_dir_all(folder);
        }
        Ok(())
    }

    fn current(&self) -> DefaultBrowser {
        DefaultBrowser {
            http: self.system.default_app(HTTP).map(AppId::new),
            https: self.system.default_app(HTTPS).map(AppId::new),
        }
    }

    /// Names the apps from before behind Viareto. A desktop takes the first app
    /// of the list that is installed, so they are the default ones again when
    /// somebody removes the package and nothing else.
    fn keep_second(&self, before: &[(&str, Option<String>)]) -> Result<(), PortError> {
        let list = self.own_list()?;
        let text = fs::read_to_string(&list).unwrap_or_default();
        let mut changed = text.clone();
        for (kind, app) in before {
            if let Some(app) = app.as_ref().filter(|app| *app != NAME) {
                changed = mimeapps::with_second(&changed, kind, ENTRY, &format!("{app}.desktop"));
            }
        }
        if changed == text {
            return Ok(());
        }
        replace(&list, &changed)
    }

    /// Lets the desktop's tool set the default, because Plasma keeps a
    /// setting of its own. Whether it worked is read from the lists.
    fn tell_desktop(&self, entry: &str) {
        if self.use_tools {
            run("xdg-settings", &["set", "default-web-browser", entry]);
        }
    }
}

/// Runs a tool of the desktop, which can be missing.
fn run(tool: &str, arguments: &[impl AsRef<OsStr>]) {
    let _ = Command::new(tool)
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// Calls the session bus itself. `gdbus` belongs to the library through which
/// the desktops open links.
pub(super) fn ask_bus(method: &str, arguments: &[&str]) -> Option<String> {
    ask_bus_for("3", method, arguments)
}

/// The same, and waits no more than this many seconds.
fn ask_bus_for(seconds: &str, method: &str, arguments: &[&str]) -> Option<String> {
    let answer = Command::new("gdbus")
        .args(["call", "--session", "--timeout", seconds])
        .args(["--dest", "org.freedesktop.DBus"])
        .args(["--object-path", "/org/freedesktop/DBus"])
        .args(["--method", &format!("org.freedesktop.DBus.{method}")])
        .args(arguments)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&answer.stdout).into_owned();
    answer.status.success().then_some(text)
}

fn bus_knows_viareto() -> bool {
    ask_bus("ReloadConfig", &[]).is_some() && bus_starts_viareto() == Some(true)
}

/// Whether the bus can start Viareto, as it is set up now. `None` without an
/// answer.
fn bus_starts_viareto() -> Option<bool> {
    let names = ask_bus_for("1", "ListActivatableNames", &[])?;
    Some(names.contains(&format!("'{NAME}'")))
}

/// Inside a Flatpak nobody sees what the desktop knows.
fn is_sandboxed() -> bool {
    Path::new("/.flatpak-info").exists()
}

/// Whether a program that the bus starts finds the display of this session.
/// Nobody can ask the bus for its variables, so it starts a small program that
/// writes them down. `service` is the file next to which the one for that
/// program is.
fn bus_knows_display(service: &Path) -> bool {
    let own = |name| env::var(name).unwrap_or_default();
    let Some(folder) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else {
        return false;
    };
    let answer = folder.join(format!("viareto-display-{}", std::process::id()));
    let Some(text) = check(&answer) else {
        return false;
    };
    let file = service.with_file_name(format!("{CHECK}.service"));
    let is_known = replace(&file, &text).is_ok() && ask_bus("ReloadConfig", &[]).is_some();
    if is_known {
        // An error, because the program ends without a name on the bus.
        ask_bus("StartServiceByName", &[CHECK, "0"]);
    }
    let said = fs::read_to_string(&answer).unwrap_or_default();
    let _ = fs::remove_file(&answer);
    let _ = fs::remove_file(&file);
    ask_bus("ReloadConfig", &[]);
    is_same_display(&said, &own("WAYLAND_DISPLAY"), &own("DISPLAY"))
}

/// The service that writes the displays that the bus knows to a file. `None`
/// for a path that needs more than quotes. After a success without a name the
/// bus would wait two minutes for the name, and start nothing in that time.
fn check(answer: &Path) -> Option<String> {
    let answer = answer.to_str()?;
    let is_plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    answer.chars().all(is_plain).then(|| {
        format!(
            "[D-BUS Service]\nName={CHECK}\nExec=/bin/sh -c \
             'echo \"$WAYLAND_DISPLAY/$DISPLAY\" > {answer}; exit 1'\n"
        )
    })
}

/// The bus can still know the display of an earlier session. A program without
/// a display, as over SSH, can only see that there is one.
fn is_same_display(said: &str, wayland: &str, x11: &str) -> bool {
    let (its_wayland, its_x11) = said.trim_end().rsplit_once('/').unwrap_or_default();
    match (wayland, x11) {
        ("", "") => !its_wayland.is_empty() || !its_x11.is_empty(),
        ("", x11) => its_wayland.is_empty() && its_x11 == x11,
        (wayland, _) => its_wayland == wayland,
    }
}

/// Replaces a file in one step. A list that is a link to another file, as in
/// a repository of settings, stays one.
pub(super) fn replace(file: &Path, text: &str) -> Result<(), PortError> {
    let failed = |error: io::Error| PortError::new(crate::explain(file.display(), error));
    let target = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    let folder = target.parent().ok_or_else(|| {
        PortError::new(say!(
            "system-no-parent",
            path = target.display().to_string()
        ))
    })?;
    fs::create_dir_all(folder).map_err(failed)?;
    let mut new = tempfile::Builder::new()
        .permissions(PermissionsExt::from_mode(0o644))
        .tempfile_in(folder)
        .map_err(failed)?;
    new.write_all(text.as_bytes()).map_err(failed)?;
    if let Ok(old) = fs::metadata(&target) {
        fs::set_permissions(new.path(), old.permissions()).map_err(failed)?;
    }
    new.persist(&target).map_err(|error| failed(error.error))?;
    Ok(())
}

impl Registration for Registrar {
    fn status(&self) -> Result<Availability<DefaultBrowser>, PortError> {
        Ok(Availability::Available(self.current()))
    }

    fn registered(&self) -> Result<Availability<Registered>, PortError> {
        if is_sandboxed() {
            return Ok(Availability::unavailable(viareto_core::word!(
                "linux-flatpak"
            )));
        }
        let entries = self.system.entries().into_iter();
        let mut own = entries.filter(|(id, _, entry)| id == NAME && !entry.hidden);
        let Some((_, _, entry)) = own.next() else {
            return Ok(Availability::Available(Registered::No));
        };
        let program = entry.exec.first().map(String::as_str).unwrap_or_default();
        let state = if self.system.program(program).is_none() {
            Registered::Broken(say!("system-gone", program = program))
        } else if entry.is_on_the_bus && self.use_tools && bus_starts_viareto() == Some(false) {
            Registered::Broken(say!("linux-bus-start"))
        } else {
            Registered::Yes
        };
        Ok(Availability::Available(state))
    }

    fn takes_own_links(&self) -> Result<Availability<bool>, PortError> {
        if is_sandboxed() {
            return Ok(Availability::unavailable(viareto_core::word!(
                "linux-flatpak"
            )));
        }
        let app = self.system.default_app(OWN);
        Ok(Availability::Available(app.as_deref() == Some(NAME)))
    }

    fn request(&self) -> Result<NextStep, PortError> {
        if is_sandboxed() {
            return Ok(NextStep::Command(format!(
                "xdg-settings set default-web-browser {ENTRY}"
            )));
        }
        let before: Vec<_> = KINDS
            .iter()
            .map(|kind| (*kind, self.system.default_app(kind)))
            .collect();
        let own = self.own_entry()?;
        if self.is_packaged() {
            // The entry of the package is in charge. One from before it would
            // hide it, and names a program that can be gone.
            self.remove_own_files()?;
        } else if self.has_own_entry() || !own.exists() {
            if !self.program.is_file() {
                return Err(PortError::new(say!(
                    "system-not-found",
                    path = self.program.display().to_string()
                )));
            }
            // The service comes first and goes last, so that the entry never
            // names one that is not there.
            let has_service = self.set_service();
            replace(&own, &self.entry(has_service))?;
            if !has_service {
                self.remove_service();
            }
            self.set_type(true);
            if let Some(icon) = self.icon() {
                // An entry without an icon opens links as well.
                let _ = replace(&icon, ICON_TEXT);
            }
            // Neither does the share menu matter for that.
            let _ = self.set_share();
        }
        self.tell_desktop(ENTRY);
        let has = |kind| self.system.default_app(kind).as_deref() == ENTRY.strip_suffix(".desktop");
        for (is_set, kinds) in [
            (has(OWN) && has(RULES), &[OWN, RULES][..]),
            (self.current().is_viareto(), KINDS),
        ] {
            if !is_set {
                let list = self.own_list()?;
                let text = fs::read_to_string(&list).unwrap_or_default();
                replace(&list, &mimeapps::with_default(&text, kinds, ENTRY))?;
            }
        }
        // Without it only the way back is less sure.
        let _ = self.keep_second(&before);
        if self.current().is_viareto() {
            Ok(NextStep::Done)
        } else {
            // A list of the desktop or the administrator comes first.
            Ok(NextStep::Command(format!(
                "xdg-settings set default-web-browser {ENTRY}"
            )))
        }
    }

    fn remove(&self, successors: &DefaultBrowser) -> Result<(), PortError> {
        let had = self.current();
        self.remove_own_files()?;
        for list in &self.system.lists {
            let Ok(text) = fs::read_to_string(list) else {
                continue;
            };
            let left = mimeapps::without(&text, ENTRY);
            // Only the user's own lists can be changed.
            if left != text && self.is_the_users(list) {
                replace(list, &left)?;
            }
        }
        if had.is_viareto()
            && successors.http == successors.https
            && let Some(successor) = &successors.https
        {
            self.tell_desktop(&format!("{successor}.desktop"));
        }
        for (had, successor, kinds) in [
            (had.has_http(), &successors.http, &KINDS[..1]),
            (had.has_https(), &successors.https, &KINDS[1..]),
        ] {
            let Some(successor) = successor.as_ref().filter(|_| had) else {
                continue;
            };
            if self.system.default_app(kinds[0]).as_deref() != Some(successor.as_str()) {
                let list = self.own_list()?;
                let text = fs::read_to_string(&list).unwrap_or_default();
                let entry = format!("{successor}.desktop");
                replace(&list, &mimeapps::with_default(&text, kinds, &entry))?;
            }
        }
        Ok(())
    }
}

impl Registrar {
    fn is_the_users(&self, file: &Path) -> bool {
        self.system
            .home
            .as_ref()
            .is_some_and(|home| file.starts_with(home))
            || self
                .system
                .config
                .as_ref()
                .is_some_and(|config| file.starts_with(config))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::ffi::OsString;

    use viareto_core::ports::{BUS_SWITCH, OPEN_SWITCH, SHARE_SWITCH};
    use viareto_core::rules::file::EXTENSION;

    struct Desk {
        folder: tempfile::TempDir,
        registrar: Registrar,
    }

    fn desk() -> Desk {
        let folder = tempfile::tempdir().unwrap();
        let at = |path: &str| folder.path().join(path);
        for path in ["share/applications", "home/.config"] {
            fs::create_dir_all(at(path)).unwrap();
        }
        for (name, app) in [("firefox", "Firefox"), ("chromium", "Chromium")] {
            fs::write(
                at(&format!("share/applications/{name}.desktop")),
                format!(
                    "[Desktop Entry]\nType=Application\nName={app}\nExec=/bin/true %u\nMimeType={HTTPS};\n"
                ),
            )
            .unwrap();
        }
        fs::write(
            at("home/.config/mimeapps.list"),
            format!("[Default Applications]\n{HTTP}=firefox.desktop\n{HTTPS}=firefox.desktop\ntext/plain=x.desktop\n"),
        )
        .unwrap();
        let program = at("My Viareto/viareto");
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(&program, "").unwrap();
        let text = |path: PathBuf| path.to_str().unwrap().to_owned();
        let variables: BTreeMap<&str, String> = [
            ("HOME", text(at("home"))),
            ("XDG_DATA_DIRS", text(at("share"))),
            ("XDG_CONFIG_DIRS", text(at("etc"))),
            ("XDG_CURRENT_DESKTOP", "ubuntu:GNOME".to_owned()),
        ]
        .into();
        let registrar = Registrar {
            system: System::from_variables(&|name| variables.get(name).map(OsString::from)),
            program,
            use_tools: false,
        };
        Desk { folder, registrar }
    }

    fn status(registrar: &Registrar) -> DefaultBrowser {
        match registrar.status().unwrap() {
            Availability::Available(status) => status,
            Availability::Unavailable(why) => panic!("{why}"),
        }
    }

    #[test]
    fn viareto_becomes_the_default_and_leaves_without_a_trace() {
        let Desk { folder, registrar } = desk();
        let list = folder.path().join("home/.config/mimeapps.list");
        let before = fs::read_to_string(&list).unwrap();
        assert_eq!(status(&registrar).https, Some("firefox".into()));

        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        let now = status(&registrar);
        assert!(now.is_viareto(), "{now:?}");
        // When only the entry goes, the browser from before is there again.
        let own = registrar.own_entry().unwrap();
        let away = own.with_extension("away");
        fs::rename(&own, &away).unwrap();
        assert_eq!(status(&registrar).http, Some("firefox".into()));
        assert_eq!(status(&registrar).https, Some("firefox".into()));
        fs::rename(&away, &own).unwrap();
        // The entry starts this program with one link after the switch.
        let entry = registrar
            .system
            .entry(&"com.stokaro.viareto".into())
            .unwrap();
        assert_eq!(
            entry.commands(&["https://a.example/".to_owned()], false),
            [[
                registrar.program.to_str().unwrap(),
                OPEN_SWITCH,
                "https://a.example/"
            ]]
        );
        assert_eq!(
            registrar.system.default_app(OWN).as_deref(),
            Some("com.stokaro.viareto")
        );
        assert!(entry.opens(OWN));
        assert!(entry.opens(RULES));
        assert_eq!(
            registrar.system.default_app(RULES),
            registrar.system.default_app(OWN)
        );
        let types = folder.path().join("home/.local/share/mime/packages");
        let types = types.join(TYPES);
        assert!(
            fs::read_to_string(&types)
                .unwrap()
                .contains("*.viareto-rules")
        );
        let icon = registrar.icon().unwrap();
        assert!(icon.ends_with("hicolor/scalable/apps/com.stokaro.viareto.svg"));
        assert!(fs::read_to_string(&icon).unwrap().starts_with("<svg"));
        // A second request changes nothing.
        let changed = fs::read_to_string(&list).unwrap();
        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        assert_eq!(fs::read_to_string(&list).unwrap(), changed);

        registrar.remove(&DefaultBrowser::default()).unwrap();
        assert!(!types.exists());
        assert!(!icon.exists());
        assert_eq!(status(&registrar).https, Some("firefox".into()));
        assert_eq!(
            fs::read_to_string(&list)
                .unwrap()
                .replace(".desktop;", ".desktop"),
            before
        );
        assert!(
            !folder
                .path()
                .join("home/.local/share/applications")
                .join(ENTRY)
                .exists()
        );
    }

    #[test]
    fn a_broken_registration_is_noticed() {
        // The folder goes away with its name.
        let Desk {
            registrar,
            folder: _folder,
        } = desk();
        let look = || {
            let registered = registrar.registered().unwrap().available().unwrap();
            let own_links = registrar.takes_own_links().unwrap().available().unwrap();
            (registered, own_links)
        };
        assert_eq!(look(), (Registered::No, false));
        fs::set_permissions(&registrar.program, PermissionsExt::from_mode(0o755)).unwrap();
        registrar.request().unwrap();
        assert_eq!(look(), (Registered::Yes, true));
        // Somebody has moved the program away.
        fs::remove_file(&registrar.program).unwrap();
        let (Registered::Broken(why), _) = look() else {
            panic!("{:?}", look());
        };
        assert!(why.ends_with("My Viareto/viareto is gone"), "{why}");
        registrar.remove(&DefaultBrowser::default()).unwrap();
        assert_eq!(look(), (Registered::No, false));
    }

    #[test]
    fn the_bus_is_used_only_with_the_display_of_this_session() {
        let service = check(Path::new("/run/user/1000/viareto-display-7")).unwrap();
        assert_eq!(
            service,
            "[D-BUS Service]\nName=com.stokaro.viareto.Check\nExec=/bin/sh -c \
             'echo \"$WAYLAND_DISPLAY/$DISPLAY\" > /run/user/1000/viareto-display-7; exit 1'\n"
        );
        assert_eq!(check(Path::new("/run/a user/x")), None);
        assert_eq!(check(Path::new("/run/$HOME/x")), None);

        // What the bus says, and the two displays of the program that asks.
        for (said, wayland, x11, is_same) in [
            ("wayland-1/:0\n", "wayland-1", ":0", true),
            ("wayland-1/\n", "wayland-1", ":0", true),
            ("/:0\n", "", ":0", true),
            ("/:0\n", "wayland-1", ":0", false),
            ("wayland-0/:0\n", "wayland-1", ":0", false),
            ("wayland-0/:0\n", "", ":0", false),
            ("/:1\n", "", ":0", false),
            ("/\n", "wayland-1", "", false),
            ("", "wayland-1", "", false),
            // Over SSH.
            ("/:0\n", "", "", true),
            ("wayland-1/\n", "", "", true),
            ("/\n", "", "", false),
            ("", "", "", false),
        ] {
            assert_eq!(
                is_same_display(said, wayland, x11),
                is_same,
                "{said:?} {wayland} {x11}"
            );
        }
    }

    /// GLib gives the token of a click only to an entry with this line.
    #[test]
    fn a_click_passes_its_token() {
        let Desk { registrar, .. } = desk();
        for has_service in [false, true] {
            assert!(
                registrar
                    .entry(has_service)
                    .contains("\nStartupNotify=true\n")
            );
        }
    }

    #[test]
    fn the_bus_starts_viareto_where_it_can() {
        let Desk {
            folder,
            mut registrar,
        } = desk();
        assert!(registrar.system.has_bus);
        let program = registrar.program.to_str().unwrap().to_owned();
        assert_eq!(
            registrar.service().unwrap(),
            format!("[D-BUS Service]\nName=com.stokaro.viareto\nExec='{program}' --dbus-service\n")
        );
        assert!(
            registrar
                .entry(true)
                .contains("\nDBusActivatable=true\nX-Viareto")
        );

        // Nobody has asked the bus here, so the desktop uses the command, and
        // a file from before goes.
        let file = registrar.service_file().unwrap();
        assert!(file.starts_with(folder.path().join("home/.local/share")));
        replace(&file, "old").unwrap();
        registrar.request().unwrap();
        assert!(!file.exists());
        let entry = fs::read_to_string(registrar.own_entry().unwrap()).unwrap();
        assert!(!entry.contains("DBusActivatable"), "{entry}");

        replace(&file, "old").unwrap();
        registrar.remove(&DefaultBrowser::default()).unwrap();
        assert!(!file.exists());

        registrar.program = "/opt/it's/viareto".into();
        assert_eq!(registrar.service(), None);
    }

    #[test]
    fn the_browser_the_user_works_with_follows() {
        let Desk { folder, registrar } = desk();
        fs::remove_file(folder.path().join("home/.config/mimeapps.list")).unwrap();
        assert_eq!(status(&registrar).https, None);
        registrar.request().unwrap();
        registrar
            .remove(&DefaultBrowser {
                http: Some("firefox".into()),
                https: Some("chromium".into()),
            })
            .unwrap();
        assert_eq!(status(&registrar).http, Some("firefox".into()));
        assert_eq!(status(&registrar).https, Some("chromium".into()));
        // Another browser knows nothing about the commands.
        assert_eq!(registrar.system.default_app(OWN), None);
    }

    /// The files beside this crate say with their own words what the code
    /// says elsewhere.
    #[test]
    fn the_files_for_the_desktop_fit_the_program() {
        for text in [ENTRY_TEXT, SERVICE_TEXT] {
            assert_eq!(text.matches(PROGRAM).count(), 1, "{text}");
        }
        assert!(ENTRY_TEXT.contains(&format!("\nExec={PROGRAM} {OPEN_SWITCH} %u\n")));
        assert!(ENTRY_TEXT.contains(&format!("\nMimeType={};{OWN};{RULES};\n", KINDS.join(";"))));
        assert!(ENTRY_TEXT.ends_with(&format!("\n{ON_THE_BUS}")));
        assert!(SERVICE_TEXT.contains(&format!("\nName={NAME}\n")));
        assert!(SERVICE_TEXT.contains(&format!("\nExec={PROGRAM} {BUS_SWITCH}\n")));
        assert!(TYPES_TEXT.contains(&format!("type=\"{RULES}\"")));
        assert!(TYPES_TEXT.contains(&format!("pattern=\"*.{EXTENSION}\"")));
        assert_eq!(ICON, format!("{NAME}.svg"));
        assert!(SHARE_PROGRAM.ends_with(&format!("\nexec {PROGRAM} {SHARE_SWITCH} \"$@\"\n")));
        let share: serde_json::Value = serde_json::from_str(SHARE_TEXT).unwrap();
        assert_eq!(share["KPlugin"]["Id"], NAME);
        assert_eq!(share["KPlugin"]["Icon"], NAME);
        // The links of a page or an app. Files have another type, and Dolphin
        // opens a page with Viareto without this menu.
        assert_eq!(
            share["X-Purpose-PluginTypes"],
            serde_json::json!(["ShareUrl"])
        );
    }

    #[test]
    fn a_different_desktop_can_open_the_next_link() {
        for shell in ["viareto-gtk", "viareto-plasma"] {
            let Desk {
                folder,
                mut registrar,
            } = desk();
            let public = folder.path().join("Мои программы/viareto");
            fs::create_dir(public.parent().unwrap()).unwrap();
            fs::write(&public, []).unwrap();
            registrar.program = crate::linux_program(public.with_file_name(shell));
            registrar.request().unwrap();
            let own = fs::read_to_string(registrar.own_entry().unwrap()).unwrap();
            let desktop = desktop::Entry::parse(&own, &[]).unwrap();
            let name = public.to_str().unwrap();
            let link = "https://links.example/path?one=%2F&two=2";
            assert_eq!(
                desktop.commands(&[link.to_owned()], false),
                [[name, OPEN_SWITCH, link]]
            );
            assert!(
                registrar
                    .service()
                    .unwrap()
                    .contains(&format!("Exec='{name}' {BUS_SWITCH}\n"))
            );
            let share = registrar
                .share_folder()
                .unwrap()
                .join("contents/code/main.sh");
            assert!(
                fs::read_to_string(share)
                    .unwrap()
                    .contains(&format!("exec '{name}' {SHARE_SWITCH}"))
            );
        }
    }

    #[test]
    fn kde_can_start_what_the_share_menu_has() {
        let Desk { folder, registrar } = desk();
        registrar.request().unwrap();
        let menu = registrar.share_folder().unwrap();
        assert!(menu.starts_with(folder.path()));
        let text = fs::read_to_string(menu.join("metadata.json")).unwrap();
        assert_eq!(text, SHARE_TEXT);
        let program = menu.join("contents/code/main.sh");
        let mode = fs::metadata(&program).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        let text = fs::read_to_string(&program).unwrap();
        assert!(text.contains(&format!("exec '{}'", registrar.program.display())));
        registrar.remove(&DefaultBrowser::default()).unwrap();
        assert!(!menu.exists());
    }

    #[test]
    fn a_package_replaces_the_entry_from_before() {
        let Desk { folder, registrar } = desk();
        registrar.request().unwrap();
        let own = registrar.own_entry().unwrap();
        assert!(own.exists());
        fs::write(
            folder.path().join("share/applications").join(ENTRY),
            ENTRY_TEXT.replace(PROGRAM, "/usr/bin/viareto"),
        )
        .unwrap();
        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        assert!(!own.exists());
        assert!(!registrar.icon().unwrap().exists());
        assert!(!registrar.share_folder().unwrap().exists());
        assert!(status(&registrar).is_viareto());
    }

    #[test]
    fn the_entry_of_a_package_stays() {
        let Desk { folder, registrar } = desk();
        let packaged = folder.path().join("share/applications").join(ENTRY);
        fs::write(
            &packaged,
            "[Desktop Entry]\nType=Application\nName=Viareto\nExec=/bin/true %u\n",
        )
        .unwrap();
        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        assert!(!registrar.own_entry().unwrap().exists());
        registrar.remove(&DefaultBrowser::default()).unwrap();
        assert!(packaged.exists());
        assert!(!status(&registrar).is_viareto());
    }

    #[test]
    fn a_list_of_the_desktop_comes_first() {
        let Desk { folder, registrar } = desk();
        fs::write(
            folder.path().join("home/.config/gnome-mimeapps.list"),
            format!("[Default Applications]\n{HTTPS}=chromium.desktop\n"),
        )
        .unwrap();
        assert_eq!(status(&registrar).https, Some("chromium".into()));
        assert!(matches!(
            registrar.request().unwrap(),
            NextStep::Command(command) if command.contains(ENTRY)
        ));
    }

    #[test]
    fn a_missing_program_is_not_registered() {
        let Desk { mut registrar, .. } = desk();
        registrar.program = "/no/such/viareto".into();
        assert!(registrar.request().is_err());
        assert!(!registrar.own_entry().unwrap().exists());
    }
}

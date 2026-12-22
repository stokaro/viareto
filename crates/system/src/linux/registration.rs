//! Viareto as the default browser on Linux: a desktop entry and the lists of
//! default apps.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use viareto_core::browsers;
use viareto_core::ports::{
    Availability, DefaultBrowser, NextStep, OPEN_SWITCH, PortError, Registration,
};
use viareto_core::target::AppId;

use super::System;
use crate::{desktop, mimeapps};

/// The entry has the application's identity, which D-Bus activation needs.
pub(super) const ENTRY: &str = "com.stokaro.viareto.desktop";

/// Marks an entry that Viareto wrote itself, not a package.
pub(super) const MARK: &str = "X-Viareto-Generated=true";

const HTTP: &str = "x-scheme-handler/http";
const HTTPS: &str = "x-scheme-handler/https";
const KINDS: &[&str] = &[HTTP, HTTPS, "text/html", "application/xhtml+xml"];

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

    fn entry(&self) -> String {
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Viareto\n\
             GenericName=Web Browser\n\
             Comment=Opens each link in the browser you choose\n\
             Exec={} {OPEN_SWITCH} %u\n\
             Icon=com.stokaro.viareto\n\
             Terminal=false\n\
             Categories=Network;WebBrowser;\n\
             MimeType={};\n\
             {MARK}\n",
            desktop::quote(&self.program.to_string_lossy()),
            KINDS.join(";"),
        )
    }

    /// The user's own folder for entries.
    fn own_entry(&self) -> Result<PathBuf, PortError> {
        self.system
            .folders
            .first()
            .map(|folder| folder.join(ENTRY))
            .ok_or_else(|| PortError::new("there is no home folder"))
    }

    fn own_list(&self) -> Result<PathBuf, PortError> {
        self.system
            .config
            .as_ref()
            .map(|folder| folder.join("mimeapps.list"))
            .ok_or_else(|| PortError::new("there is no home folder"))
    }

    fn is_installed(&self) -> bool {
        self.system
            .folders
            .iter()
            .any(|folder| folder.join(ENTRY).is_file())
    }

    /// The app for a kind of link, by the rules of the specification.
    fn default_app(&self, kind: &str) -> Option<String> {
        let lists: Vec<String> = self
            .system
            .lists
            .iter()
            .filter_map(|file| fs::read_to_string(file).ok())
            .collect();
        let entries = self.system.entries();
        mimeapps::default_app(&lists, kind, &|app| {
            let id = app.strip_suffix(".desktop").unwrap_or(app);
            entries
                .iter()
                .any(|(found, _, entry)| found == id && self.system.is_installed(entry))
        })
        .map(|app| app.strip_suffix(".desktop").unwrap_or(&app).to_owned())
    }

    fn current(&self) -> DefaultBrowser {
        let is_viareto = |app: &Option<String>| {
            app.as_ref().is_some_and(|app| {
                let app = AppId::new(app.as_str());
                browsers::OWN_IDS.iter().any(|own| app == AppId::new(*own))
            })
        };
        let http = self.default_app(HTTP);
        let https = self.default_app(HTTPS);
        DefaultBrowser {
            http: is_viareto(&http),
            https: is_viareto(&https),
            current: https.map(AppId::new),
        }
    }

    /// Lets the desktop's tool set the default, because Plasma keeps a
    /// setting of its own. Whether it worked is read from the lists.
    fn tell_desktop(&self, entry: &str) {
        if self.use_tools {
            let _ = Command::new("xdg-settings")
                .args(["set", "default-web-browser", entry])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

/// Replaces a file in one step. A list that is a link to another file, as in
/// a repository of settings, stays one.
pub(super) fn replace(file: &Path, text: &str) -> Result<(), PortError> {
    let failed = |error: io::Error| PortError::new(format!("{}: {error}", file.display()));
    let target = fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
    let folder = target
        .parent()
        .ok_or_else(|| PortError::new(format!("{} has no folder", target.display())))?;
    fs::create_dir_all(folder).map_err(failed)?;
    let mut new = tempfile::Builder::new()
        .permissions(std::os::unix::fs::PermissionsExt::from_mode(0o644))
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

    fn request(&self) -> Result<NextStep, PortError> {
        if Path::new("/.flatpak-info").exists() {
            return Ok(NextStep::Command(format!(
                "xdg-settings set default-web-browser {ENTRY}"
            )));
        }
        let own = self.own_entry()?;
        let is_own = fs::read_to_string(&own).is_ok_and(|text| text.contains(MARK));
        // An entry of a package stays in charge.
        if is_own || !self.is_installed() {
            if !self.program.is_file() {
                return Err(PortError::new(format!(
                    "{} does not exist",
                    self.program.display()
                )));
            }
            replace(&own, &self.entry())?;
        }
        self.tell_desktop(ENTRY);
        if !self.current().is_viareto() {
            let list = self.own_list()?;
            let text = fs::read_to_string(&list).unwrap_or_default();
            replace(&list, &mimeapps::with_default(&text, KINDS, ENTRY))?;
        }
        if self.current().is_viareto() {
            Ok(NextStep::Done)
        } else {
            // A list of the desktop or the administrator comes first.
            Ok(NextStep::Command(format!(
                "xdg-settings set default-web-browser {ENTRY}"
            )))
        }
    }

    fn remove(&self, successor: Option<&AppId>) -> Result<(), PortError> {
        let was_default = self
            .default_app(HTTPS)
            .is_some_and(|app| ENTRY.strip_suffix(".desktop") == Some(app.as_str()));
        let own = self.own_entry()?;
        if fs::read_to_string(&own).is_ok_and(|text| text.contains(MARK)) {
            fs::remove_file(&own)
                .map_err(|error| PortError::new(format!("{}: {error}", own.display())))?;
        }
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
        if let Some(successor) = successor.filter(|_| was_default) {
            let entry = format!("{successor}.desktop");
            self.tell_desktop(&entry);
            if self.default_app(HTTPS).as_deref() != Some(successor.as_str()) {
                let list = self.own_list()?;
                let text = fs::read_to_string(&list).unwrap_or_default();
                replace(&list, &mimeapps::with_default(&text, KINDS, &entry))?;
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
        assert_eq!(status(&registrar).current, Some("firefox".into()));

        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        let now = status(&registrar);
        assert!(now.is_viareto(), "{now:?}");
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
        // A second request changes nothing.
        let changed = fs::read_to_string(&list).unwrap();
        assert_eq!(registrar.request().unwrap(), NextStep::Done);
        assert_eq!(fs::read_to_string(&list).unwrap(), changed);

        registrar.remove(None).unwrap();
        assert_eq!(status(&registrar).current, Some("firefox".into()));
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
    fn the_browser_the_user_works_with_follows() {
        let Desk { folder, registrar } = desk();
        fs::remove_file(folder.path().join("home/.config/mimeapps.list")).unwrap();
        assert_eq!(status(&registrar).current, None);
        registrar.request().unwrap();
        registrar.remove(Some(&"chromium".into())).unwrap();
        assert_eq!(status(&registrar).current, Some("chromium".into()));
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
        registrar.remove(None).unwrap();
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
        assert_eq!(status(&registrar).current, Some("chromium".into()));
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

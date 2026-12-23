//! Viareto as a browser of the current user on Windows.
//!
//! The keys are described at
//! <https://learn.microsoft.com/en-us/windows/win32/shell/default-programs>.
//! The choice of the default browser itself is protected: the user makes it
//! in Settings, and nothing here writes it.

use std::path::PathBuf;

use viareto_core::browsers;
use viareto_core::link::OWN_SCHEME;
use viareto_core::ports::{
    Availability, DefaultBrowser, NextStep, OPEN_SWITCH, PortError, Registration,
};
use viareto_core::rules::file::EXTENSION;
use viareto_core::target::AppId;
use windows_registry::CURRENT_USER;

use super::{System, ffi};

/// The name of the registration, and Viareto's identity as a browser.
const NAME: &str = "Viareto";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\Viareto";
const APPS: &str = r"Software\RegisteredApplications";
/// The classes for links and for files.
const LINK: &str = "ViaretoURL";
const FILE: &str = "ViaretoHTML";
/// Every class. Windows finds the program for `viareto:` by the class with the
/// name of the scheme, without a choice by the user.
const CLASSES: &[(&str, &str)] = &[
    (LINK, "Viareto Link"),
    (FILE, "Viareto HTML Document"),
    RULES,
    (OWN_SCHEME, "URL:Viareto Command"),
];
/// The class for a file with rules. Nothing else opens one, so the ending
/// names its class itself, and the user has nothing to choose.
const RULES: (&str, &str) = ("ViaretoRules", "Viareto Rules");
const FILES: &[&str] = &[".htm", ".html", ".shtml", ".xht", ".xhtml"];

const SETTINGS: &str = "ms-settings:defaultapps?registeredAppUser=Viareto";

/// The key for the ending of a file with rules.
fn ending() -> String {
    format!(r"Software\Classes\.{EXTENSION}")
}

/// Registers a program as a browser of this user. No administrator is
/// needed.
#[derive(Clone, Debug)]
pub struct Registrar {
    program: PathBuf,
    /// A key that stands in for the user's part of the registry.
    root: String,
}

fn failed(error: windows::core::Error) -> PortError {
    PortError::new(format!("the registry: {}", error.message()))
}

impl Registrar {
    pub fn new(program: PathBuf) -> Registrar {
        Registrar {
            program,
            root: String::new(),
        }
    }

    /// Writes below this key of the user instead of the places Windows reads.
    pub fn in_key(program: PathBuf, root: &str) -> Registrar {
        Registrar {
            program,
            root: format!(r"{root}\"),
        }
    }

    fn set(&self, path: &str, name: &str, value: &str) -> Result<(), PortError> {
        CURRENT_USER
            .create(format!("{}{path}", self.root))
            .and_then(|key| key.set_string(name, value))
            .map_err(failed)
    }

    /// Everything Windows needs to offer Viareto as a browser.
    fn write(&self) -> Result<(), PortError> {
        let program = self.program.display().to_string();
        let icon = format!("{program},0");
        let open = format!(r#""{program}" {OPEN_SWITCH} "%1""#);
        for &(class, label) in CLASSES {
            let key = format!(r"Software\Classes\{class}");
            self.set(&key, "", label)?;
            if class != FILE && class != RULES.0 {
                self.set(&key, "URL Protocol", "")?;
            }
            self.set(&format!(r"{key}\DefaultIcon"), "", &icon)?;
            self.set(&format!(r"{key}\shell\open\command"), "", &open)?;
        }
        self.set(&ending(), "", RULES.0)?;
        self.set(CLIENT, "", NAME)?;
        self.set(&format!(r"{CLIENT}\DefaultIcon"), "", &icon)?;
        self.set(
            &format!(r"{CLIENT}\shell\open\command"),
            "",
            &format!(r#""{program}""#),
        )?;
        let capabilities = format!(r"{CLIENT}\Capabilities");
        self.set(&capabilities, "ApplicationName", NAME)?;
        self.set(&capabilities, "ApplicationIcon", &icon)?;
        self.set(
            &capabilities,
            "ApplicationDescription",
            "Opens each link in the browser you choose",
        )?;
        self.set(
            &format!(r"{capabilities}\StartMenu"),
            "StartMenuInternet",
            NAME,
        )?;
        for scheme in ["http", "https"] {
            self.set(&format!(r"{capabilities}\URLAssociations"), scheme, LINK)?;
        }
        for extension in FILES {
            self.set(
                &format!(r"{capabilities}\FileAssociations"),
                extension,
                FILE,
            )?;
        }
        // Last, because this makes the registration count.
        self.set(APPS, NAME, &capabilities)
    }

    fn delete(&self) -> Result<(), PortError> {
        if let Ok(apps) = CURRENT_USER
            .options()
            .read()
            .write()
            .open(format!("{}{APPS}", self.root))
            && apps.get_string(NAME).is_ok()
        {
            apps.remove_value(NAME).map_err(failed)?;
        }
        let classes = CLASSES.iter();
        let classes = classes.map(|(class, _)| format!(r"Software\Classes\{class}"));
        for path in classes.chain([ending(), CLIENT.to_owned()]) {
            let path = format!("{}{path}", self.root);
            if CURRENT_USER.open(&path).is_ok() {
                CURRENT_USER.remove_tree(&path).map_err(failed)?;
            }
        }
        Ok(())
    }
}

impl Registration for Registrar {
    fn status(&self) -> Result<Availability<DefaultBrowser>, PortError> {
        let registered = System::default().registered();
        let app = |scheme: &str| {
            let class = ffi::class_for(scheme)?;
            registered
                .iter()
                .find(|app| {
                    app.class
                        .as_ref()
                        .is_some_and(|own| own.eq_ignore_ascii_case(&class))
                })
                .map(|app| app.found.id.clone())
        };
        let is_viareto = |app: &Option<AppId>| {
            app.as_ref()
                .is_some_and(|app| browsers::OWN_IDS.iter().any(|own| *app == AppId::new(*own)))
        };
        let http = app("http");
        let https = app("https");
        Ok(Availability::Available(DefaultBrowser {
            http: is_viareto(&http),
            https: is_viareto(&https),
            current: https,
        }))
    }

    fn request(&self) -> Result<NextStep, PortError> {
        if !self.program.is_file() {
            return Err(PortError::new(format!(
                "{} does not exist",
                self.program.display()
            )));
        }
        self.write()?;
        ffi::associations_changed();
        if let Ok(Availability::Available(status)) = self.status()
            && status.is_viareto()
        {
            return Ok(NextStep::Done);
        }
        ffi::open(SETTINGS).map_err(|error| {
            PortError::new(format!(
                "Viareto is registered, but its page in Settings did not open ({}). \
                 Choose Viareto in Settings, under Apps, Default apps",
                error.trim_end()
            ))
        })?;
        Ok(NextStep::Settings)
    }

    /// Windows asks the user for another browser at the next link.
    fn remove(&self, _: Option<&AppId>) -> Result<(), PortError> {
        self.delete()?;
        ffi::associations_changed();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registered;
    use viareto_core::ports::Catalog as _;

    #[test]
    fn a_registration_is_complete_and_leaves_nothing_behind() {
        let root = format!(r"Software\ViaretoTest-{}", std::process::id());
        let program = std::env::current_exe().unwrap();
        let registrar = Registrar::in_key(program.clone(), &root);
        registrar.write().unwrap();
        // Read back the way every browser is found.
        let system = System::in_key(root.as_str());
        let registered = system.registered();
        assert_eq!(registered.len(), 1);
        let app = &registered[0];
        assert_eq!(app.found.id, NAME.into());
        assert_eq!(app.found.path, program);
        assert_eq!(app.class.as_deref(), Some(LINK));
        assert_eq!(
            registered::arguments(&app.command, "https://a.example/ --x \"y\""),
            [OPEN_SWITCH, "https://a.example/ --x \"y\""]
        );
        // The class for the scheme starts the program the same way.
        let class = format!(r"{root}\Software\Classes\viareto");
        let own = CURRENT_USER.open(&class).unwrap();
        assert_eq!(own.get_string("URL Protocol").unwrap(), "");
        let open = CURRENT_USER.open(format!(r"{class}\shell\open\command"));
        assert_eq!(open.unwrap().get_string("").unwrap(), app.command);
        // And so does the one for a file with rules.
        let class = CURRENT_USER.open(format!(r"{root}\Software\Classes\.viareto-rules"));
        let class = class.unwrap().get_string("").unwrap();
        let class = format!(r"{root}\Software\Classes\{class}");
        assert!(
            CURRENT_USER
                .open(&class)
                .unwrap()
                .get_string("URL Protocol")
                .is_err()
        );
        let open = CURRENT_USER.open(format!(r"{class}\shell\open\command"));
        assert_eq!(open.unwrap().get_string("").unwrap(), app.command);
        // Viareto never offers itself.
        assert!(system.browsers().unwrap().is_empty());

        registrar.write().unwrap();
        registrar.delete().unwrap();
        assert!(system.registered().is_empty());
        for path in [
            CLIENT,
            r"Software\Classes\ViaretoURL",
            r"Software\Classes\ViaretoHTML",
            r"Software\Classes\viareto",
            r"Software\Classes\ViaretoRules",
            r"Software\Classes\.viareto-rules",
        ] {
            assert!(
                CURRENT_USER.open(format!(r"{root}\{path}")).is_err(),
                "{path}"
            );
        }
        registrar.delete().unwrap();
        CURRENT_USER.remove_tree(&root).unwrap();
    }
}

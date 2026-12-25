//! Viareto as a browser of the current user on Windows.
//!
//! The keys are described at
//! <https://learn.microsoft.com/en-us/windows/win32/shell/default-programs>.
//! The choice of the default browser itself is protected: the user makes it
//! in Settings, and nothing here writes it.

use std::path::PathBuf;

use viareto_core::browsers;
use viareto_core::ports::{
    Availability, DefaultBrowser, NextStep, PortError, Registered, Registration,
};
use windows_registry::{CURRENT_USER, Key};

use super::{System, ffi};
use crate::role::RoleChanges;

/// The name of the registration, and Viareto's identity as a browser.
const NAME: &str = "Viareto";
const CLIENT: &str = r"Software\Clients\StartMenuInternet\Viareto";
const APPS: &str = r"Software\RegisteredApplications";
/// Every value of the registration: the key, the name and the text. The
/// installer writes the same ones, so they are in a file. In it `@PROGRAM@` is
/// the path of the program, and `@FOLDER@` the folder with it. The last value
/// makes the registration count.
///
/// Windows finds the program for `viareto:` by the class with the name of the
/// scheme, and the one for a file with rules by its ending. Nothing else opens
/// these two, so the user has no choice to make. The class of the application
/// gives its notices a name and an icon, which Windows does not take from a
/// program.
const VALUES: &str = include_str!("../../windows/registration.json");
/// The keys that are Viareto's alone.
const OWN_KEYS: &[&str] = &[
    r"Software\Classes\ViaretoURL",
    r"Software\Classes\ViaretoHTML",
    r"Software\Classes\ViaretoRules",
    r"Software\Classes\viareto",
    r"Software\Classes\.viareto-rules",
    r"Software\Classes\AppUserModelId\Stokaro.Viareto",
    CLIENT,
];

const SETTINGS: &str = "ms-settings:defaultapps?registeredAppUser=Viareto";

/// The values for a program at this path.
fn values(program: &str) -> Vec<(String, String, String)> {
    let folder = program.rsplit_once('\\').map_or("", |(folder, _)| folder);
    let values: Vec<(String, String, String)> =
        serde_json::from_str(VALUES).expect("the file with the registration is a list");
    let filled = |text: String| {
        text.replace("@PROGRAM@", program)
            .replace("@FOLDER@", folder)
    };
    let values = values.into_iter();
    values
        .map(|(key, name, text)| (key, name, filled(text)))
        .collect()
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

    /// The system as Windows sees it, or the place of a test.
    fn system(&self) -> System {
        match self.root.strip_suffix('\\') {
            Some(root) => System::in_key(root),
            None => System::default(),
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
        for (key, name, text) in values(&self.program.display().to_string()) {
            self.set(&key, &name, &text)?;
        }
        Ok(())
    }

    /// Every value is there. A program that cleans up the registry can take
    /// some of them away.
    fn is_complete(&self) -> bool {
        values("").iter().all(|(key, name, _)| {
            let key = CURRENT_USER.open(format!("{}{key}", self.root));
            key.and_then(|key| key.get_string(name)).is_ok()
        })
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
        for path in OWN_KEYS {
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
        Ok(Availability::Available(DefaultBrowser {
            http: app("http"),
            https: app("https"),
        }))
    }

    fn registered(&self) -> Result<Availability<Registered>, PortError> {
        let mut apps = self.system().registered().into_iter();
        let own = apps.find(|app| browsers::is_own(&app.found.id));
        Ok(Availability::Available(match own {
            None => Registered::No,
            Some(own) if !own.found.path.is_file() => {
                Registered::Broken(format!("{} is gone", own.found.path.display()))
            }
            Some(_) if !self.is_complete() => {
                Registered::Broken("a part of its entries in the registry is gone".to_owned())
            }
            Some(_) => Registered::Yes,
        }))
    }

    fn takes_own_links(&self) -> Result<Availability<bool>, PortError> {
        let program = self.system().own_program();
        Ok(Availability::Available(
            program.is_some_and(|program| program.is_file()),
        ))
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
    fn remove(&self, _: &DefaultBrowser) -> Result<(), PortError> {
        self.delete()?;
        ffi::associations_changed();
        Ok(())
    }
}

/// Where Windows keeps the user's choice for each scheme. Windows 11 24H2 has
/// two of them for one scheme, and both are below this key.
const CHOICES: &str = r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations";

struct Watch(Key);

/// Tells when somebody may have changed the default browser.
pub fn role_changes() -> Result<Box<dyn RoleChanges>, PortError> {
    Ok(Box::new(Watch(CURRENT_USER.open(CHOICES).map_err(failed)?)))
}

impl RoleChanges for Watch {
    fn wait(&mut self) -> Result<(), PortError> {
        ffi::wait_for_change(&self.0).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registered;
    use viareto_core::link::OWN_SCHEME;
    use viareto_core::ports::{Catalog as _, OPEN_SWITCH};
    use viareto_core::rules::file::EXTENSION;

    #[test]
    fn the_file_fits_the_program() {
        let values = values(r"FOLDER\PROGRAM");
        let text = |key: &str, name: &str| {
            let mut found = values
                .iter()
                .filter(|value| value.0 == key && value.1 == name);
            let value = found.next().map(|value| value.2.as_str());
            assert!(found.next().is_none(), "{key} {name}");
            value
        };
        let open = format!(r#""FOLDER\PROGRAM" {OPEN_SWITCH} "%1""#);
        for class in ["ViaretoURL", "ViaretoHTML", "ViaretoRules", OWN_SCHEME] {
            let command = format!(r"Software\Classes\{class}\shell\open\command");
            assert_eq!(text(&command, ""), Some(open.as_str()), "{class}");
        }
        let ending = format!(r"Software\Classes\.{EXTENSION}");
        assert_eq!(text(&ending, ""), Some("ViaretoRules"));
        let app = r"Software\Classes\AppUserModelId\Stokaro.Viareto";
        assert_eq!(text(app, "IconUri"), Some(r"FOLDER\Viareto.ico"));
        assert_eq!(
            text(APPS, NAME),
            Some(format!(r"{CLIENT}\Capabilities").as_str())
        );
        assert_eq!(values.last().unwrap().0, APPS);
        // Whatever is written goes away again.
        for (key, ..) in &values[..values.len() - 1] {
            let is_own = |own: &&str| key == *own || key.starts_with(&format!(r"{own}\"));
            assert!(OWN_KEYS.iter().any(is_own), "{key}");
        }
    }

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
        assert_eq!(app.class.as_deref(), Some("ViaretoURL"));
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

        let look = |registrar: &Registrar| {
            let registered = registrar.registered().unwrap().available().unwrap();
            let own_links = registrar.takes_own_links().unwrap().available().unwrap();
            (registered, own_links)
        };
        assert_eq!(look(&registrar), (Registered::Yes, true));
        let gone = Registrar::in_key(r"C:\gone\viareto.exe".into(), &root);
        gone.write().unwrap();
        let why = r"C:\gone\viareto.exe is gone".to_owned();
        assert_eq!(look(&registrar), (Registered::Broken(why), false));

        // Without this value Windows does not offer Viareto to the user.
        registrar.write().unwrap();
        assert_eq!(look(&registrar), (Registered::Yes, true));
        CURRENT_USER
            .options()
            .read()
            .write()
            .open(format!(r"{root}\{APPS}"))
            .unwrap()
            .remove_value(NAME)
            .unwrap();
        assert!(matches!(
            look(&registrar),
            (Registered::Broken(why), true) if why.contains("registry")
        ));

        registrar.write().unwrap();
        registrar.delete().unwrap();
        assert!(system.registered().is_empty());
        assert_eq!(look(&registrar), (Registered::No, false));
        for path in OWN_KEYS {
            assert!(
                CURRENT_USER.open(format!(r"{root}\{path}")).is_err(),
                "{path}"
            );
        }
        registrar.delete().unwrap();
        CURRENT_USER.remove_tree(&root).unwrap();
    }
}

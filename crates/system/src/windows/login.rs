//! Viareto among the programs that Windows starts at login.
//!
//! The list is a key of the user's registry, described at
//! <https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys>.
//! What the user switched off in Task Manager or in Settings stands in a
//! second key that Microsoft does not document. It is only read here, so the
//! user's choice stays.

use std::path::PathBuf;

use viareto_core::ports::{AtLogin, Availability, PortError, STAY_SWITCH, Startup};
use windows_registry::CURRENT_USER;

use super::ffi;

const NAME: &str = "Viareto";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
/// Windows ignores a longer command.
const LONGEST: usize = 260;
const SETTINGS: &str = "ms-settings:startupapps";

/// A program as an entry of the user's startup list.
#[derive(Clone, Debug)]
pub struct LoginItem {
    program: PathBuf,
    /// A key that stands in for the user's part of the registry.
    root: String,
}

fn failed(error: windows::core::Error) -> PortError {
    PortError::new(format!("the registry: {}", error.message()))
}

impl LoginItem {
    pub fn new(program: PathBuf) -> LoginItem {
        LoginItem {
            program,
            root: String::new(),
        }
    }

    fn command(&self) -> String {
        format!(r#""{}" {STAY_SWITCH}"#, self.program.display())
    }

    fn status(&self) -> AtLogin {
        // An entry for a program that has moved does not count.
        let is_there = CURRENT_USER
            .open(format!("{}{RUN}", self.root))
            .and_then(|key| key.get_string(NAME))
            .is_ok_and(|command| command.eq_ignore_ascii_case(&self.command()));
        if !is_there {
            return AtLogin::Off;
        }
        let state = CURRENT_USER
            .open(format!("{}{APPROVED}", self.root))
            .and_then(|key| key.get_value(NAME));
        // 2 and 6 were seen for an entry that is on, 3 for one that is off.
        match state {
            Ok(state) if state.first().is_some_and(|first| first % 2 == 1) => AtLogin::Refused,
            _ => AtLogin::On,
        }
    }

    fn write(&self, on: bool) -> Result<(), PortError> {
        let path = format!("{}{RUN}", self.root);
        if on {
            let command = self.command();
            if command.encode_utf16().count() > LONGEST {
                return Err(PortError::new(format!(
                    "Windows starts no program with a path as long as {}",
                    self.program.display()
                )));
            }
            return CURRENT_USER
                .create(path)
                .and_then(|key| key.set_string(NAME, command))
                .map_err(failed);
        }
        match CURRENT_USER.options().read().write().open(path) {
            Ok(key) if key.get_string(NAME).is_ok() => key.remove_value(NAME).map_err(failed),
            _ => Ok(()),
        }
    }
}

impl Startup for LoginItem {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError> {
        Ok(Availability::Available(self.status()))
    }

    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError> {
        self.write(on)?;
        let status = self.status();
        if on && status == AtLogin::Refused {
            ffi::open(SETTINGS).map_err(|error| {
                PortError::new(format!(
                    "Viareto is switched off in Settings, under Apps, Startup, and that page did \
                     not open ({})",
                    error.trim_end()
                ))
            })?;
        }
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_registry::Type;

    #[test]
    fn the_entry_comes_and_goes_and_the_user_has_the_last_word() {
        let root = format!(r"Software\ViaretoLoginTest-{}", std::process::id());
        let item = LoginItem {
            program: r"C:\Program Files\Viareto\viareto.exe".into(),
            root: format!(r"{root}\"),
        };
        assert_eq!(item.status(), AtLogin::Off);
        assert_eq!(item.start_at_login(false).unwrap(), AtLogin::Off);
        assert_eq!(item.start_at_login(true).unwrap(), AtLogin::On);
        let command = CURRENT_USER
            .open(format!(r"{root}\{RUN}"))
            .and_then(|key| key.get_string(NAME))
            .unwrap();
        assert_eq!(
            command,
            r#""C:\Program Files\Viareto\viareto.exe" --resident"#
        );

        let approved = CURRENT_USER.create(format!(r"{root}\{APPROVED}")).unwrap();
        for (first, status) in [
            (2, AtLogin::On),
            (3, AtLogin::Refused),
            (6, AtLogin::On),
            (7, AtLogin::Refused),
        ] {
            let mut state = [0u8; 12];
            state[0] = first;
            approved.set_bytes(NAME, Type::Bytes, &state).unwrap();
            assert_eq!(item.status(), status, "{first}");
        }

        let moved = LoginItem {
            program: r"D:\viareto.exe".into(),
            ..item.clone()
        };
        assert_eq!(moved.status(), AtLogin::Off);
        assert_eq!(item.start_at_login(false).unwrap(), AtLogin::Off);
        assert!(
            CURRENT_USER
                .open(format!(r"{root}\{RUN}"))
                .and_then(|key| key.get_string(NAME))
                .is_err()
        );
        CURRENT_USER.remove_tree(&root).unwrap();
    }

    #[test]
    fn a_path_that_windows_would_ignore_is_refused() {
        let item = LoginItem {
            program: format!(r"C:\{}\viareto.exe", "x".repeat(LONGEST)).into(),
            root: r"Software\ViaretoLoginTest-long\".to_owned(),
        };
        assert!(item.start_at_login(true).is_err());
    }
}

//! Viareto among the programs that a Linux desktop starts at login.
//!
//! An entry in the user's autostart folder, as the freedesktop.org Desktop
//! Application Autostart Specification describes it,
//! <https://specifications.freedesktop.org/autostart/latest/>.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use viareto_core::ports::{AtLogin, Availability, PortError, STAY_SWITCH, Startup};

use super::System;
use super::registration::{ENTRY, MARK, replace};
use crate::desktop;

/// A program as an entry of the user's autostart folder.
#[derive(Clone, Debug)]
pub struct LoginItem {
    program: PathBuf,
    /// `None` without a home folder.
    folder: Option<PathBuf>,
    /// Inside a sandbox the folder is not the one the desktop reads.
    is_sandboxed: bool,
}

impl LoginItem {
    pub fn new(program: PathBuf) -> LoginItem {
        LoginItem {
            program,
            folder: System::default()
                .config
                .map(|config| config.join("autostart")),
            is_sandboxed: Path::new("/.flatpak-info").exists(),
        }
    }

    fn command(&self) -> String {
        format!(
            "{} {STAY_SWITCH}",
            desktop::quote(&self.program.to_string_lossy())
        )
    }

    fn entry(&self) -> String {
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name=Viareto\n\
             Comment=Opens each link in the browser you choose\n\
             Exec={}\n\
             Icon=com.stokaro.viareto\n\
             Terminal=false\n\
             {MARK}\n",
            self.command(),
        )
    }

    fn file(&self) -> Result<PathBuf, PortError> {
        if self.is_sandboxed {
            return Err(PortError::new(SANDBOX));
        }
        self.folder
            .as_ref()
            .map(|folder| folder.join(ENTRY))
            .ok_or_else(|| PortError::new("there is no home folder"))
    }

    /// Whether this text starts this program. A desktop's own tool switches
    /// an entry off with one of two keys, and keeps the rest.
    fn is_on(&self, text: &str) -> bool {
        let is_off = text.lines().any(|line| {
            let line: String = line.split_whitespace().collect();
            line == "X-GNOME-Autostart-enabled=false"
        });
        desktop::Entry::parse(text, &[]).is_some_and(|entry| {
            let own = desktop::Entry::parse(&self.entry(), &[]);
            !is_off && !entry.hidden && own.is_some_and(|own| own.exec == entry.exec)
        })
    }
}

const SANDBOX: &str =
    "a sandbox has to ask the desktop's Background portal, and Viareto does not yet";

impl Startup for LoginItem {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError> {
        if self.is_sandboxed {
            return Ok(Availability::Unavailable(SANDBOX.into()));
        }
        let is_on = fs::read_to_string(self.file()?).is_ok_and(|text| self.is_on(&text));
        Ok(Availability::Available(if is_on {
            AtLogin::On
        } else {
            AtLogin::Off
        }))
    }

    /// The entry is the user's own file, so nobody else has a say.
    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError> {
        let file = self.file()?;
        if on {
            replace(&file, &self.entry())?;
            return Ok(AtLogin::On);
        }
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(PortError::new(format!("{}: {error}", file.display())))
            }
            _ => Ok(AtLogin::Off),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(folder: &Path) -> LoginItem {
        LoginItem {
            program: "/opt/My Apps/viareto".into(),
            folder: Some(folder.join("autostart")),
            is_sandboxed: false,
        }
    }

    #[test]
    fn the_entry_starts_the_program_and_goes_again() {
        let folder = tempfile::tempdir().unwrap();
        let item = item(folder.path());
        let off = Availability::Available(AtLogin::Off);
        let on = Availability::Available(AtLogin::On);
        assert_eq!(item.at_login().unwrap(), off);
        assert_eq!(item.start_at_login(false).unwrap(), AtLogin::Off);
        assert_eq!(item.start_at_login(true).unwrap(), AtLogin::On);
        assert_eq!(item.at_login().unwrap(), on);
        let text = fs::read_to_string(item.file().unwrap()).unwrap();
        let entry = desktop::Entry::parse(&text, &[]).unwrap();
        assert_eq!(entry.exec, ["/opt/My Apps/viareto", STAY_SWITCH]);
        assert_eq!(item.start_at_login(false).unwrap(), AtLogin::Off);
        assert!(!item.file().unwrap().exists());
    }

    #[test]
    fn the_users_own_changes_count() {
        let folder = tempfile::tempdir().unwrap();
        let item = item(folder.path());
        for (extra, state) in [
            ("X-GNOME-Autostart-enabled=true\n", AtLogin::On),
            ("X-GNOME-Autostart-enabled=false\n", AtLogin::Off),
            ("Hidden=true\n", AtLogin::Off),
        ] {
            item.start_at_login(true).unwrap();
            let file = item.file().unwrap();
            let text = fs::read_to_string(&file).unwrap() + extra;
            fs::write(&file, text).unwrap();
            assert_eq!(
                item.at_login().unwrap(),
                Availability::Available(state),
                "{extra}"
            );
        }
        // Switching it on again takes the user's change back.
        assert_eq!(item.start_at_login(true).unwrap(), AtLogin::On);
        assert_eq!(
            item.at_login().unwrap(),
            Availability::Available(AtLogin::On)
        );
        // An entry for a program that has moved does not count.
        let moved = LoginItem {
            program: "/usr/bin/viareto".into(),
            ..item
        };
        assert_eq!(
            moved.at_login().unwrap(),
            Availability::Available(AtLogin::Off)
        );
    }

    #[test]
    fn a_sandbox_says_why_it_cannot() {
        let item = LoginItem {
            is_sandboxed: true,
            ..item(Path::new("/nowhere"))
        };
        assert!(matches!(
            item.at_login().unwrap(),
            Availability::Unavailable(_)
        ));
        assert!(item.start_at_login(true).is_err());
    }
}

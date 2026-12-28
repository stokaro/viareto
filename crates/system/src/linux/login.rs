//! Viareto among the programs that a Linux desktop starts at login.
//!
//! An entry in the user's autostart folder, as the freedesktop.org Desktop
//! Application Autostart Specification describes it,
//! <https://specifications.freedesktop.org/autostart/latest/>. A program in a
//! sandbox asks the desktop to write it.
//! <https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Background.html>

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use viareto_core::ports::{AtLogin, Availability, PortError, STAY_SWITCH, Startup};
use zbus::blocking::Connection;
use zbus::zvariant::Value;

use super::System;
use super::portal::{self, Refusal};
use super::registration::{ENTRY, MARK, replace};
use crate::desktop;

/// A program as an entry of the user's autostart folder.
#[derive(Clone, Debug)]
pub struct LoginItem {
    program: PathBuf,
    /// `None` without a home folder.
    folder: Option<PathBuf>,
    /// Inside a sandbox the folder is not the one the desktop reads. The
    /// portal does not tell what it was asked for, so the entry there keeps
    /// the last answer.
    is_sandboxed: bool,
}

/// The desktop may ask the user, and the user may have to read the question.
const PATIENCE: Duration = Duration::from_secs(120);

/// Asks the desktop to start this command at login, or not to do that any
/// more.
fn ask(bus: &Connection, command: &[&str], on: bool) -> Result<(), Refusal> {
    let options = HashMap::from([
        (
            "reason",
            Value::from(viareto_core::word!("linux-start-reason")),
        ),
        ("autostart", Value::from(on)),
        ("commandline", Value::from(command)),
    ]);
    let interface = "org.freedesktop.portal.Background";
    let arguments = ("", options);
    let results = portal::ask(bus, interface, "RequestBackground", &arguments, PATIENCE)?;
    let is_on = results
        .get("autostart")
        .and_then(|value| bool::try_from(value).ok());
    if on && is_on != Some(true) {
        return Err(Refusal::Denied);
    }
    Ok(())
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
             Comment={}\n\
             Exec={}\n\
             Icon=com.stokaro.viareto\n\
             Terminal=false\n\
             {MARK}\n",
            viareto_core::word!("linux-start-comment").replace(['\n', '\r'], " "),
            self.command(),
        )
    }

    fn file(&self) -> Result<PathBuf, PortError> {
        self.folder
            .as_ref()
            .map(|folder| folder.join(ENTRY))
            .ok_or_else(|| PortError::new(viareto_core::say!("linux-no-home")))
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

impl Startup for LoginItem {
    fn at_login(&self) -> Result<Availability<AtLogin>, PortError> {
        let is_on = fs::read_to_string(self.file()?).is_ok_and(|text| self.is_on(&text));
        Ok(Availability::Available(if is_on {
            AtLogin::On
        } else {
            AtLogin::Off
        }))
    }

    /// The entry is the user's own file, so nobody else has a say outside a
    /// sandbox.
    fn start_at_login(&self, on: bool) -> Result<AtLogin, PortError> {
        let file = self.file()?;
        if self.is_sandboxed {
            let program = self.program.to_string_lossy();
            Connection::session()
                .map_err(Refusal::from)
                .and_then(|bus| ask(&bus, &[&*program, STAY_SWITCH], on))
                .map_err(|refusal| PortError::new(refusal.to_string()))?;
        }
        if on {
            replace(&file, &self.entry())?;
            return Ok(AtLogin::On);
        }
        match fs::remove_file(&file) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(PortError::new(crate::explain(file.display(), error)))
            }
            _ => Ok(AtLogin::Off),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::{Sender, channel};
    use std::thread;

    use zbus::Guid;
    use zbus::blocking::connection::Builder;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};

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
    fn a_login_on_the_other_desktop_uses_the_same_entry() {
        let home = tempfile::tempdir().unwrap();
        let public = home.path().join("Мои программы/viareto");
        fs::create_dir(public.parent().unwrap()).unwrap();
        fs::write(&public, []).unwrap();
        let for_shell = |name: &str| LoginItem {
            program: crate::linux_program(public.with_file_name(name)),
            ..item(home.path())
        };
        let gtk = for_shell("viareto-gtk");
        let plasma = for_shell("viareto-plasma");
        gtk.start_at_login(true).unwrap();
        let text = fs::read_to_string(gtk.file().unwrap()).unwrap();
        let entry = desktop::Entry::parse(&text, &[]).unwrap();
        assert_eq!(entry.exec, [public.to_str().unwrap(), STAY_SWITCH]);
        assert_eq!(
            plasma.at_login().unwrap(),
            Availability::Available(AtLogin::On)
        );
        assert_eq!(plasma.start_at_login(false).unwrap(), AtLogin::Off);
        assert!(!gtk.file().unwrap().exists());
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

    /// A portal that gives one answer, and what it was asked.
    struct Portal {
        answer: (u32, Option<bool>),
        asked: Sender<(bool, Vec<String>)>,
    }

    #[zbus::interface(name = "org.freedesktop.portal.Background")]
    impl Portal {
        async fn request_background(
            &self,
            _parent: String,
            options: HashMap<String, OwnedValue>,
            #[zbus(connection)] bus: &zbus::Connection,
        ) -> OwnedObjectPath {
            let on = bool::try_from(&options["autostart"]).unwrap();
            let command = options["commandline"].try_clone().unwrap();
            let _ = self.asked.send((on, command.try_into().unwrap()));
            let request = "/org/freedesktop/portal/desktop/request/1_2/a";
            let results: HashMap<&str, Value<'_>> = self
                .answer
                .1
                .map(|is_on| ("autostart", Value::from(is_on)))
                .into_iter()
                .collect();
            let interface = "org.freedesktop.portal.Request";
            // One for somebody else, and the right one before the reply.
            for (path, answer) in [("/other", 2), (request, self.answer.0)] {
                bus.emit_signal(
                    None::<&str>,
                    path,
                    interface,
                    "Response",
                    &(answer, &results),
                )
                .await
                .unwrap();
            }
            request.try_into().unwrap()
        }
    }

    #[test]
    fn a_sandbox_asks_the_desktop() {
        for (on, answer, is_done) in [
            (true, (0, Some(true)), true),
            // The user allows it to run and not to start.
            (true, (0, Some(false)), false),
            (true, (1, None), false),
            (true, (2, None), false),
            (false, (0, Some(false)), true),
            (false, (0, None), true),
        ] {
            let (ours, theirs) = UnixStream::pair().unwrap();
            let (asked, questions) = channel();
            let desktop = thread::spawn(move || {
                Builder::async_io_unix_stream(theirs)
                    .server(Guid::generate())
                    .unwrap()
                    .p2p()
                    .serve_at("/org/freedesktop/portal/desktop", Portal { answer, asked })
                    .unwrap()
                    .build()
                    .unwrap()
            });
            let bus = Builder::async_io_unix_stream(ours).p2p().build().unwrap();
            let _desktop = desktop.join().unwrap();
            let result = ask(&bus, &["/app/bin/viareto", STAY_SWITCH], on);
            assert_eq!(result.is_ok(), is_done, "{on} {answer:?}: {result:?}");
            let command = vec!["/app/bin/viareto".to_owned(), STAY_SWITCH.to_owned()];
            assert_eq!(questions.recv().unwrap(), (on, command));
        }
    }
}

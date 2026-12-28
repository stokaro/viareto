//! The launcher and the two desktop programs live together. A user's
//! choice is a preference between these two names, never a path.

use std::env;
use std::fs;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::Command;

const GTK: &str = "viareto-gtk";
const PLASMA: &str = "viareto-plasma";

fn order(choice: &str, desktops: &str, kde: &str) -> [&'static str; 2] {
    let plasma = if choice.eq_ignore_ascii_case("plasma") {
        true
    } else if choice.eq_ignore_ascii_case("gtk") {
        false
    } else if desktops.is_empty() {
        kde == "6"
    } else {
        kde != "5"
            && desktops
                .split(':')
                .any(|name| name.eq_ignore_ascii_case("KDE") || name.eq_ignore_ascii_case("Plasma"))
    };
    if plasma { [PLASMA, GTK] } else { [GTK, PLASMA] }
}

fn is_shell(path: &Path) -> bool {
    matches!(
        path.file_name().and_then(|s| s.to_str()),
        Some(GTK | PLASMA)
    )
}

/// Register the public command so a login on a different desktop can
/// choose again. A direct development build keeps its original path.
pub fn linux_program(own: PathBuf) -> PathBuf {
    if is_shell(&own) {
        let public = own.with_file_name("viareto");
        if regular(&public) {
            return public;
        }
    }
    own
}

fn regular(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|info| info.is_file())
}

/// Replaces the launcher in its own process. The only possible return
/// is an error before a program has taken the request.
pub fn start_linux_shell() -> io::Error {
    let own = match env::current_exe() {
        Ok(path) => path,
        Err(error) => return error,
    };
    // A copy of the launcher in a shell's place must not launch itself.
    if is_shell(&own) {
        return io::ErrorKind::InvalidInput.into();
    }
    let value = |name| env::var(name).unwrap_or_default();
    let names = order(
        &value("VIARETO_SHELL"),
        &value("XDG_CURRENT_DESKTOP"),
        &value("KDE_SESSION_VERSION"),
    );
    let mut why = None;
    for name in names {
        let path = own.with_file_name(name);
        if regular(&path) {
            // exec preserves the sender's parent process and the bus
            // activation environment. A running program's failure must
            // never result in a second attempt with the same link.
            let error = Command::new(path).args(env::args_os().skip(1)).exec();
            why.get_or_insert(error);
        }
    }
    why.unwrap_or_else(|| io::ErrorKind::NotFound.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_choice_overrides_the_desktop() {
        for (choice, desktop, version, first) in [
            ("", "KDE", "", PLASMA),
            ("auto", "KDE:Plasma", "6", PLASMA),
            ("", "local:kde:other", "6", PLASMA),
            ("", "plasma", "", PLASMA),
            ("", "KDE", "5", GTK),
            ("", "", "6", PLASMA),
            ("", "ubuntu:GNOME", "6", GTK),
            ("", "notKDE", "", GTK),
            ("", "", "", GTK),
            ("gtk", "KDE", "6", GTK),
            ("Plasma", "GNOME", "", PLASMA),
            ("../other", "KDE", "6", PLASMA),
        ] {
            let names = order(choice, desktop, version);
            assert_eq!(names[0], first, "{choice} on {desktop} ({version})");
            assert_ne!(names[0], names[1]);
        }
    }

    #[test]
    fn only_packaged_shells_use_the_public_command() {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Пример browser");
        fs::create_dir(&folder).unwrap();
        let public = folder.join("viareto");
        let gtk = folder.join(GTK);
        let other = folder.join("viareto-test");
        assert_eq!(linux_program(gtk.clone()), gtk);
        fs::write(&public, []).unwrap();
        assert_eq!(linux_program(gtk), public);
        assert_eq!(linux_program(folder.join(PLASMA)), public);
        assert_eq!(linux_program(public.clone()), public);
        assert_eq!(linux_program(other.clone()), other);
    }
}

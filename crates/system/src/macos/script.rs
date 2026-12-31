//! The script that starts a browser with arguments for the sandboxed edition.
//!
//! The App Sandbox drops the arguments that a program passes to another one.
//! The system runs a script of the user outside the sandbox when it lies in
//! `~/Library/Application Scripts/ID`. The application can read that folder. It
//! can write there only after the user has confirmed the folder in a panel, so
//! the script is there because the user wants it.
//!
//! Viareto runs its own script and no other: one that somebody has changed
//! counts as missing. A link is an argument of its own for it, and the shell
//! reads none of them.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use viareto_core::browsers::OWN_IDS;
use viareto_core::ports::{LaunchScript, PortError};
use viareto_core::say;

const NAME: &str = "viareto-open";

const CONTENT: &str = "#!/bin/sh
# Viareto starts a browser with this script when a link needs a profile or a
# private window. The App Sandbox does not let it pass that to a browser itself.
# Delete this file, and Viareto opens such links without the profile.
exec /usr/bin/open \"$@\"
";

/// Where the system looks for the scripts of this application.
pub fn folder(home_of_user: &Path) -> PathBuf {
    let scripts = home_of_user.join("Library/Application Scripts");
    scripts.join(OWN_IDS[0])
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join(NAME)
}

pub fn look(folder: PathBuf) -> LaunchScript {
    let file = file(&folder);
    let is_ours = fs::read(&file).is_ok_and(|content| content == CONTENT.as_bytes());
    let mode = fs::metadata(&file).map(|data| data.permissions().mode());
    match mode {
        Ok(mode) if is_ours && mode & 0o100 != 0 => LaunchScript::Ready(folder),
        Ok(_) => LaunchScript::Changed(folder),
        Err(_) => LaunchScript::Missing(folder),
    }
}

/// Saves the script in the folder that the user has confirmed, in place of one
/// that was changed.
pub fn save(folder: &Path, chosen: &Path) -> Result<(), PortError> {
    let real = |folder: &Path| folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    if real(folder) != real(chosen) {
        return Err(PortError::new(say!(
            "mac-script-folder",
            folder = folder.display().to_string()
        )));
    }
    let write = || {
        let mut new = tempfile::NamedTempFile::new_in(folder)?;
        new.write_all(CONTENT.as_bytes())?;
        fs::set_permissions(new.path(), fs::Permissions::from_mode(0o700))?;
        new.persist(file(folder)).map_err(|error| error.error)
    };
    let written = write();
    written
        .map(drop)
        .map_err(|error| PortError::new(crate::explain(folder.display(), error)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    #[test]
    fn only_the_script_that_viareto_has_saved_counts() {
        let area = tempfile::tempdir().unwrap();
        let folder = folder(area.path());
        assert!(folder.ends_with("Library/Application Scripts/com.stokaro.viareto"));
        assert_eq!(look(folder.clone()), LaunchScript::Missing(folder.clone()));
        fs::create_dir_all(&folder).unwrap();

        let error = save(&folder, area.path()).unwrap_err();
        assert!(error.to_string().contains("Application Scripts"), "{error}");
        assert_eq!(look(folder.clone()), LaunchScript::Missing(folder.clone()));

        save(&folder, &folder).unwrap();
        assert_eq!(look(folder.clone()), LaunchScript::Ready(folder.clone()));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);

        // Somebody has added a line, and the user wants the script back.
        let changed = format!("{CONTENT}echo \"$@\" >> /tmp/links\n");
        fs::write(file(&folder), changed).unwrap();
        assert_eq!(look(folder.clone()), LaunchScript::Changed(folder.clone()));
        save(&folder, &folder).unwrap();
        assert_eq!(look(folder.clone()), LaunchScript::Ready(folder.clone()));

        fs::set_permissions(file(&folder), fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(look(folder.clone()), LaunchScript::Changed(folder));
    }

    #[test]
    fn the_shell_reads_no_argument() {
        let area = tempfile::tempdir().unwrap();
        // The same script with a program that prints what it gets.
        let script = CONTENT.replace("/usr/bin/open", "/usr/bin/printf '%s\\n'");
        let file = area.path().join("script");
        fs::write(&file, script).unwrap();
        let arguments = [
            "--profile",
            "/tmp/a b",
            "https://a.example/?q=$(id)&r=`id`;id|id&s='x'\"y\"*",
        ];
        let result = Command::new("/bin/sh").arg(&file).args(arguments).output();
        let printed = String::from_utf8(result.unwrap().stdout).unwrap();
        assert_eq!(printed.lines().collect::<Vec<_>>(), arguments);
    }
}

//! Files that the user names.

use std::fs;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};

use viareto_core::import::{Setup, Tool};
use viareto_core::ports::{Files, PortError};

/// The files of this computer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path, most: usize) -> Result<Vec<u8>, PortError> {
        // A pipe or a device could keep the program waiting for ever.
        if !fs::metadata(path).map_err(in_words)?.is_file() {
            return Err(PortError::new(viareto_core::say!("system-not-file")));
        }
        let file = fs::File::open(path).map_err(in_words)?;
        let mut content = Vec::new();
        let limit = u64::try_from(most).unwrap_or(u64::MAX).saturating_add(1);
        file.take(limit)
            .read_to_end(&mut content)
            .map_err(in_words)?;
        Ok(content)
    }

    /// The file is written in place. A second file beside it would need the
    /// system's permission for the whole folder, and the user has chosen this
    /// file only.
    fn write(&self, path: &Path, content: &[u8]) -> Result<(), PortError> {
        fs::write(path, content).map_err(in_words)
    }

    fn setups(&self) -> Vec<Setup> {
        let base = |name: &str| std::env::var_os(name).map(PathBuf::from);
        setups(std::env::home_dir(), &base)
    }
}

/// Where the other routers keep their settings. Their documentation or their
/// source says so, see `docs/import.md`.
fn setups(home: Option<PathBuf>, base: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<Setup> {
    let home = home.unwrap_or_default();
    let known: Vec<(Tool, Vec<PathBuf>)> = if cfg!(target_os = "macos") {
        let support = home.join("Library/Application Support");
        // Finicky takes the first of these, and `rules.json` after it.
        let names = [
            ".finicky.js",
            ".finicky.ts",
            ".config/finicky.js",
            ".config/finicky.ts",
            ".config/finicky/finicky.js",
            ".config/finicky/finicky.ts",
        ];
        let config = names.iter().map(|name| home.join(name));
        let config = config.clone().find(|file| file.is_file());
        let rules = support.join("Finicky/rules.json");
        vec![
            (Tool::Finicky, config.into_iter().chain([rules]).collect()),
            (
                Tool::Browsers,
                vec![support.join("software.Browsers/config.json")],
            ),
        ]
    } else if cfg!(windows) {
        let local = base("LOCALAPPDATA").unwrap_or_default();
        vec![
            (
                Tool::Browsers,
                vec![local.join(r"software.Browsers\config\config.json")],
            ),
            (
                Tool::BrowserPicker,
                vec![local.join(r"BrowserPicker\settings.json")],
            ),
        ]
    } else {
        let config = base("XDG_CONFIG_HOME").filter(|folder| folder.is_absolute());
        let config = config.unwrap_or_else(|| home.join(".config"));
        vec![(
            Tool::Browsers,
            vec![config.join("software.Browsers/config.json")],
        )]
    };
    let known = known.into_iter().map(|(tool, mut files)| {
        files.retain(|file| file.is_absolute() && file.is_file());
        Setup { tool, files }
    });
    known.filter(|setup| !setup.files.is_empty()).collect()
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "the callers pass it to map_err"
)]
fn in_words(error: io::Error) -> PortError {
    PortError::new(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_of_other_routers_are_found() {
        let folder = tempfile::tempdir().unwrap();
        let home = folder.path().to_owned();
        let base = |_: &str| Some(home.join("base"));
        assert_eq!(setups(Some(home.clone()), &base), []);
        assert_eq!(setups(None, &|_| None), []);
        let files: &[(Tool, &str)] = if cfg!(target_os = "macos") {
            &[
                (Tool::Finicky, ".config/finicky.ts"),
                (
                    Tool::Finicky,
                    "Library/Application Support/Finicky/rules.json",
                ),
                (
                    Tool::Browsers,
                    "Library/Application Support/software.Browsers/config.json",
                ),
            ]
        } else if cfg!(windows) {
            &[
                (Tool::Browsers, "base/software.Browsers/config/config.json"),
                (Tool::BrowserPicker, "base/BrowserPicker/settings.json"),
            ]
        } else {
            &[(Tool::Browsers, "base/software.Browsers/config.json")]
        };
        for (_, file) in files {
            let file = home.join(file);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, b"").unwrap();
        }
        let found = setups(Some(home.clone()), &base);
        let found: Vec<(Tool, PathBuf)> = found
            .into_iter()
            .flat_map(|setup| setup.files.into_iter().map(move |file| (setup.tool, file)))
            .collect();
        let files = files.iter().map(|(tool, file)| (*tool, home.join(file)));
        assert_eq!(found, files.collect::<Vec<_>>());
    }

    #[test]
    fn a_file_is_written_and_read_up_to_a_limit() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("rules");
        Disk.write(&path, b"a longer text").unwrap();
        Disk.write(&path, b"0123456789").unwrap();
        assert_eq!(Disk.read(&path, 10).unwrap(), b"0123456789");
        // One byte more than the limit tells the caller that there is more.
        assert_eq!(Disk.read(&path, 4).unwrap(), b"01234");
        assert!(Disk.read(folder.path(), 10).is_err());
        assert!(Disk.read(&folder.path().join("missing"), 10).is_err());
        assert!(Disk.write(&folder.path().join("no/folder"), b"").is_err());
    }

    #[test]
    #[cfg(unix)]
    fn a_device_is_refused() {
        let error = Disk.read(Path::new("/dev/zero"), 10).unwrap_err();
        assert_eq!(error.to_string(), "this is not a file");
    }
}

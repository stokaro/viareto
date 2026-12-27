//! What the self-check asks about this computer, and the test links.
//!
//! The application, the program that the system starts for a click and
//! `viareto-cli` can all take part in one test, so its state is a file in the
//! folder that they share.

use std::fs::{self, File};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use viareto_core::ports::{self, Availability, Machine, PickerPlace, PortError, Reach};
use viareto_core::trial::{Receipt, Trial};

use crate::handover;
use crate::store::create_folder;

const PREFIX: &str = "test-";
/// How often somebody who waits looks at the file.
const PAUSE: Duration = Duration::from_millis(50);

/// The surroundings of the application that uses one folder.
#[derive(Clone, Debug)]
pub struct Surroundings {
    folder: Result<PathBuf, PortError>,
}

impl Surroundings {
    /// The ones of this user.
    pub fn standard() -> Surroundings {
        Surroundings {
            folder: handover::folder(),
        }
    }

    pub fn at(folder: &Path) -> Surroundings {
        Surroundings {
            folder: Ok(folder.to_owned()),
        }
    }

    fn file(&self, trial: &Trial) -> Option<PathBuf> {
        let folder = self.folder.as_ref().ok()?;
        Some(folder.join(format!("{PREFIX}{}", trial.number())))
    }
}

impl ports::Surroundings for Surroundings {
    fn resident(&self) -> Reach {
        match &self.folder {
            Ok(folder) => handover::look(folder),
            Err(error) => Reach::Silent(error.to_string()),
        }
    }

    fn machine(&self) -> Machine {
        #[cfg(target_os = "linux")]
        let (name, desktop) = crate::linux::machine();
        #[cfg(target_os = "macos")]
        let (name, desktop) = (crate::macos::version(), None);
        #[cfg(windows)]
        let (name, desktop) = (crate::windows::version(), None);
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        let (name, desktop) = (None, None);
        Machine {
            name: name.unwrap_or_else(|| std::env::consts::OS.to_owned()),
            architecture: std::env::consts::ARCH.to_owned(),
            desktop,
        }
    }

    fn picker(&self) -> Availability<PickerPlace> {
        #[cfg(target_os = "linux")]
        return crate::linux::picker_place();
        #[cfg(target_os = "macos")]
        return crate::macos::picker_place();
        #[cfg(windows)]
        return Availability::Available(PickerPlace::AtPointer);
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        return Availability::unavailable("this system is not supported");
    }
}

impl ports::Trials for Surroundings {
    fn begin(&self) -> Result<Trial, PortError> {
        let folder = self.folder.clone()?;
        create_folder(&folder)?;
        // One whose sender has ended before it could clean up.
        remove_tests(&folder);
        let mut number = [0; 16];
        getrandom::fill(&mut number).map_err(|error| PortError::new(error.to_string()))?;
        let trial = Trial::new(number);
        let file = folder.join(format!("{PREFIX}{}", trial.number()));
        File::create_new(&file)
            .map_err(|error| PortError::new(format!("{}: {error}", file.display())))?;
        Ok(trial)
    }

    fn arrived(&self, trial: &Trial, receipt: &Receipt) -> bool {
        let write = || -> Option<()> {
            let text = serde_json::to_vec(receipt).ok()?;
            // Only the sender makes the file, so a link from a page, whose
            // number nobody has given out, leaves nothing behind.
            let mut file = File::options().write(true).open(self.file(trial)?).ok()?;
            file.write_all(&text).ok()
        };
        write().is_some()
    }

    fn wait(&self, trial: &Trial, patience: Duration) -> Option<Receipt> {
        let file = self.file(trial)?;
        let end = Instant::now() + patience;
        loop {
            // A half of the text is no receipt yet.
            let receipt = fs::read(&file).map(|text| serde_json::from_slice(&text));
            if let Ok(Ok(receipt)) = receipt {
                return Some(receipt);
            }
            if Instant::now() >= end {
                return None;
            }
            thread::sleep(PAUSE);
        }
    }

    fn end(&self, trial: &Trial) {
        if let Some(file) = self.file(trial) {
            let _ = fs::remove_file(file);
        }
    }
}

/// Removes the files of tests that nobody waits for any more.
fn remove_tests(folder: &Path) {
    const OLD: Duration = Duration::from_secs(60);
    let is_old = |file: &Path| {
        let changed = fs::metadata(file).and_then(|file| file.modified());
        changed.is_ok_and(|changed| changed.elapsed().is_ok_and(|age| age > OLD))
    };
    for file in tests_in(folder) {
        if is_old(&file) {
            let _ = fs::remove_file(file);
        }
    }
}

/// The files of the tests in this folder.
pub(crate) fn tests_in(folder: &Path) -> Vec<PathBuf> {
    let entries: Vec<io::Result<fs::DirEntry>> =
        fs::read_dir(folder).into_iter().flatten().collect();
    let entries = entries.into_iter().flatten();
    entries
        .filter(|entry| {
            let name = entry.file_name();
            name.to_str().is_some_and(|name| name.starts_with(PREFIX))
        })
        .map(|entry| entry.path())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;
    use viareto_core::ports::{Surroundings as _, Trials as _};
    use viareto_core::request::Source;

    fn receipt(why: &str) -> Receipt {
        Receipt {
            source: Source::Unknown(why.to_owned()),
        }
    }

    #[test]
    fn the_system_has_a_name_and_a_version() {
        let machine = Surroundings::standard().machine();
        let name = &machine.name;
        assert!(name.chars().any(|one| one.is_ascii_digit()), "{machine:?}");
        assert!(
            name.starts_with(|one: char| one.is_uppercase()),
            "{machine:?}"
        );
        assert_eq!(machine.desktop.is_some(), cfg!(target_os = "linux"));
    }

    #[test]
    fn a_test_link_is_noted_by_another_program() {
        let folder = tempfile::tempdir().unwrap();
        let sender = Surroundings::at(&folder.path().join("run"));
        let receiver = sender.clone();
        let trial = sender.begin().unwrap();
        assert_ne!(sender.begin().unwrap(), trial);
        assert_eq!(sender.wait(&trial, Duration::ZERO), None);
        let link = trial.link();
        let other = thread::spawn(move || {
            thread::sleep(PAUSE * 2);
            receiver.arrived(&Trial::of(link.as_str()).unwrap(), &receipt("a test"))
        });
        let got = sender.wait(&trial, Duration::from_secs(5));
        assert_eq!(got, Some(receipt("a test")));
        assert!(other.join().unwrap());
        sender.end(&trial);
        assert!(!sender.arrived(&trial, &receipt("late")));
        assert_eq!(sender.wait(&trial, Duration::ZERO), None);
    }

    #[test]
    fn a_link_that_nobody_waits_for_leaves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let run = folder.path().join("run");
        let surroundings = Surroundings::at(&run);
        assert!(!surroundings.arrived(&Trial::new([1; 16]), &receipt("a page")));
        assert!(!run.exists());
    }

    #[test]
    fn an_old_test_is_cleared_away() {
        let folder = tempfile::tempdir().unwrap();
        let surroundings = Surroundings::at(folder.path());
        let old = surroundings.begin().unwrap();
        let file = File::options()
            .write(true)
            .open(surroundings.file(&old).unwrap())
            .unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(120))
            .unwrap();
        drop(file);
        let new = surroundings.begin().unwrap();
        assert_eq!(
            tests_in(folder.path()),
            [surroundings.file(&new).unwrap()],
            "the new one stays"
        );
    }

    #[test]
    fn a_folder_that_nobody_knows_is_a_reason() {
        let surroundings = Surroundings {
            folder: Err(PortError::new("no home")),
        };
        assert_eq!(surroundings.resident(), Reach::Silent("no home".to_owned()));
        assert_eq!(surroundings.begin(), Err(PortError::new("no home")));
        assert!(!surroundings.arrived(&Trial::new([1; 16]), &receipt("a test")));
    }
}

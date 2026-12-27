//! The way of links into a container of Firefox.
//!
//! Firefox has no switch for a container, but an extension can open a tab in
//! one. So Viareto leaves a parcel with the links in its private folder and
//! starts Firefox with an address of the extension that has only the number of
//! the parcel. The extension comes back with the number through `viareto-cli`,
//! gets the parcel and says how it went.
//!
//! The number is random and counts once. A web page that leads to such an
//! address knows no number, so it opens nothing. And when the extension is
//! gone, Firefox may search the web for the address, and finds no link in it.

use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde::{Deserialize, Serialize};
use viareto_core::browsers;
use viareto_core::link::Link;
use viareto_core::ports::{Availability, Launcher, NotOpened, Place, PortError, Session};
use viareto_core::target::{Container, OpenOptions};

use crate::handover;
use crate::hosts::FIREFOX;
use crate::store::create_folder;

/// The scheme that the extension handles. `ext+` is what Firefox leaves to
/// extensions. <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/manifest.json/protocol_handlers>
pub const SCHEME: &str = "ext+viareto";

/// How long a Firefox that runs may take to fetch a parcel, and one that has
/// to start first. The first start on a slow computer took half a minute.
const RUNNING: Duration = Duration::from_secs(15);
const STARTING: Duration = Duration::from_secs(60);

/// How long the extension may take to open the tabs.
const OPENING: Duration = Duration::from_secs(5);

const PREFIX: &str = "container-";
const WAITS: &str = "json";
const TAKEN: &str = "taken";
const BACK: &str = "back";
const DONE: &str = "done";

/// Whether the extension can open the containers of the profile in this
/// folder: it is there, and the user has allowed it.
pub fn are_open(profile: &Path) -> bool {
    let read = |name: &str| crate::profiles::contents(&profile.join(name)).unwrap_or_default();
    let mut given = browsers::permissions(&read("extension-preferences.json"), FIREFOX);
    if given.is_empty() {
        let store = read("extension-store-permissions/data.safe.bin");
        given = browsers::stored_permissions(&store, FIREFOX);
    }
    let needed = ["cookies", "nativeMessaging"];
    needed.iter().all(|name| given.iter().any(|it| it == name))
        && !browsers::is_extension_off(&read("extensions.json"), FIREFOX)
}

/// What the extension opens.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Parcel {
    pub links: Vec<String>,
    pub container: u32,
    pub background: bool,
}

/// Opens links in a container and waits until they are open. An error means
/// that no link is open.
pub fn open(
    system: &(impl Launcher + Session),
    container: &Container,
    around: &Place,
    links: &[Link],
    options: &OpenOptions,
) -> Result<(), NotOpened> {
    let parcel = Parcel {
        links: links.iter().map(ToString::to_string).collect(),
        container: container.number,
        background: options.background,
    };
    let folder = handover::folder()?;
    let left = Left::new(&folder, &parcel)
        .map_err(|error| PortError::new(format!("{}: {error}", folder.display())))?;
    let address = Link::parse(&format!("{SCHEME}:{}", left.token))
        .map_err(|error| PortError::new(error.to_string()))?;
    let app = around.app_id().clone();
    let runs = system.running(&[app]);
    let patience = match runs {
        Availability::Available(running) if running.is_empty() => STARTING,
        _ => RUNNING,
    };
    system.open(around, &[address], options)?;
    Ok(left.wait(patience, OPENING)?)
}

/// A parcel that waits. Its files go with it.
struct Left {
    folder: PathBuf,
    token: String,
}

impl Left {
    fn new(folder: &Path, parcel: &Parcel) -> io::Result<Left> {
        create_folder(folder).map_err(io::Error::other)?;
        clear(folder, Some(Duration::from_secs(60)));
        let mut number = [0; 16];
        getrandom::fill(&mut number).map_err(|error| io::Error::other(error.to_string()))?;
        let token: String = number.iter().map(|byte| format!("{byte:02x}")).collect();
        let left = Left {
            folder: folder.to_owned(),
            token,
        };
        put(&left.file(WAITS), &serde_json::to_vec(parcel)?)?;
        Ok(left)
    }

    fn file(&self, state: &str) -> PathBuf {
        file(&self.folder, &self.token, state)
    }

    /// Waits until the extension has said how it went. A parcel that nobody
    /// fetches comes back, and only one of the two sides can have it.
    fn wait(&self, patience: Duration, opening: Duration) -> Result<(), PortError> {
        let began = Instant::now();
        let mut taken = None;
        loop {
            if let Ok(answer) = fs::read(self.file(DONE)) {
                return match serde_json::from_slice::<Option<String>>(&answer) {
                    Ok(Some(why)) => Err(PortError::new(why)),
                    _ => Ok(()),
                };
            }
            if taken.is_none() && !self.file(WAITS).exists() {
                taken = Some(Instant::now());
            }
            match taken {
                // The tabs are opened at once after the parcel is fetched. So
                // without a word they are there, and nothing opens twice.
                Some(at) if at.elapsed() >= opening => return Ok(()),
                None if began.elapsed() >= patience
                    && fs::rename(self.file(WAITS), self.file(BACK)).is_ok() =>
                {
                    return Err(PortError::new(
                        "the extension of Viareto did not answer there",
                    ));
                }
                _ => thread::sleep(Duration::from_millis(15)),
            }
        }
    }
}

impl Drop for Left {
    fn drop(&mut self) {
        for state in [WAITS, TAKEN, BACK, DONE] {
            let _ = fs::remove_file(self.file(state));
        }
    }
}

/// A parcel that the extension has fetched.
#[derive(Debug)]
pub struct Fetched {
    pub parcel: Parcel,
    folder: PathBuf,
    token: String,
}

impl Fetched {
    /// Gets the parcel with this number, once.
    pub fn new(folder: &Path, token: &str) -> Option<Fetched> {
        let is_number = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        if token.len() != 32 || !token.bytes().all(is_number) {
            return None;
        }
        let taken = file(folder, token, TAKEN);
        fs::rename(file(folder, token, WAITS), &taken).ok()?;
        let parcel = serde_json::from_slice(&fs::read(&taken).ok()?).ok()?;
        Some(Fetched {
            parcel,
            folder: folder.to_owned(),
            token: token.to_owned(),
        })
    }

    /// Says how it went.
    pub fn report(self, error: Option<&str>) -> io::Result<()> {
        let answer = serde_json::to_vec(&error)?;
        put(&file(&self.folder, &self.token, DONE), &answer)
    }
}

fn file(folder: &Path, token: &str, state: &str) -> PathBuf {
    folder.join(format!("{PREFIX}{token}.{state}"))
}

/// Writes a file that is there with its whole content or not at all.
fn put(path: &Path, content: &[u8]) -> io::Result<()> {
    let folder = path.parent().unwrap_or(Path::new(""));
    let mut file = tempfile::Builder::new()
        .prefix(PREFIX)
        .tempfile_in(folder)?;
    file.write_all(content)?;
    file.persist(path)?;
    Ok(())
}

/// Removes what a program that was killed has left behind. Without an age
/// everything goes.
pub(crate) fn clear(folder: &Path, age: Option<Duration>) {
    let is_old = |path: &Path| {
        let changed = fs::metadata(path).and_then(|about| about.modified());
        let since = |at| SystemTime::now().duration_since(at).unwrap_or_default();
        age.is_none_or(|age| changed.is_ok_and(|at| since(at) > age))
    };
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        if is_ours && is_old(&entry.path()) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Duration = Duration::ZERO;
    const SOON: Duration = Duration::from_secs(20);

    fn parcel() -> Parcel {
        Parcel {
            links: vec!["https://a.example/?a=1%202&b=x+y&u=\u{e9}#part=1&z".to_owned()],
            container: 2,
            background: false,
        }
    }

    fn count(folder: &Path) -> usize {
        fs::read_dir(folder).unwrap().count()
    }

    #[test]
    fn a_parcel_is_fetched_once_and_leaves_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let left = Left::new(folder.path(), &parcel()).unwrap();
        assert_eq!(left.token.len(), 32);
        for wrong in ["", "../../x", &"0".repeat(32), &left.token.to_uppercase()] {
            let found = Fetched::new(folder.path(), wrong);
            assert!(found.is_none() || wrong == left.token, "{wrong}");
        }
        let fetched = Fetched::new(folder.path(), &left.token).unwrap();
        assert_eq!(fetched.parcel, parcel());
        assert!(Fetched::new(folder.path(), &left.token).is_none());
        let waits = thread::spawn(move || left.wait(NOW, SOON));
        fetched.report(None).unwrap();
        assert_eq!(waits.join().unwrap(), Ok(()));
        assert_eq!(count(folder.path()), 0);
    }

    #[test]
    fn a_tab_that_does_not_open_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let left = Left::new(folder.path(), &parcel()).unwrap();
        let fetched = Fetched::new(folder.path(), &left.token).unwrap();
        fetched.report(Some("containers are switched off")).unwrap();
        let error = left.wait(SOON, SOON).unwrap_err();
        assert_eq!(error.to_string(), "containers are switched off");
    }

    #[test]
    fn only_one_side_has_the_parcel() {
        let folder = tempfile::tempdir().unwrap();
        // Nobody comes, and the one who comes too late gets nothing.
        let left = Left::new(folder.path(), &parcel()).unwrap();
        assert!(left.wait(NOW, SOON).is_err());
        assert!(Fetched::new(folder.path(), &left.token).is_none());
        drop(left);
        // Firefox ends after it has the parcel. The tab may be open.
        let left = Left::new(folder.path(), &parcel()).unwrap();
        drop(Fetched::new(folder.path(), &left.token).unwrap());
        assert_eq!(left.wait(NOW, NOW), Ok(()));
        drop(left);
        assert_eq!(count(folder.path()), 0);
    }

    #[test]
    fn what_a_killed_program_left_goes_with_time() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("links.lock"), "").unwrap();
        std::mem::forget(Left::new(folder.path(), &parcel()).unwrap());
        clear(folder.path(), Some(SOON));
        assert_eq!(count(folder.path()), 2);
        clear(folder.path(), None);
        assert_eq!(count(folder.path()), 1);
    }
}

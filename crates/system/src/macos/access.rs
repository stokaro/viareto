//! The folders of browsers that the user lets the sandboxed edition read.
//!
//! The App Sandbox keeps Viareto out of the data of a browser until the user
//! chooses its folder in a panel of the system. A bookmark carries that over to
//! the next start. Viareto only ever reads there, and the bookmark says so.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use viareto_core::ports::{FolderGrant, PortError, Record, Store};
use viareto_core::say;

use super::ffi::bookmarks::{self, Rights};

/// The file. A grant that cannot be read is one that the user gives again.
#[derive(Debug, Default, Deserialize, Serialize)]
struct Grants {
    #[serde(default)]
    folders: BTreeMap<PathBuf, String>,
}

impl Grants {
    fn read(store: &impl Store) -> Grants {
        let content = store.read(Record::Access).ok().flatten();
        let grants = content.and_then(|content| serde_json::from_slice(&content).ok());
        grants.unwrap_or_default()
    }

    fn write(&self, store: &impl Store) -> Result<(), PortError> {
        let content =
            serde_json::to_vec_pretty(self).map_err(|error| PortError::new(error.to_string()))?;
        store.replace(Record::Access, &content)
    }
}

fn keep(store: &impl Store, folder: &Path, grant: &FolderGrant) -> Result<(), PortError> {
    store.exclusive(&mut || {
        let mut grants = Grants::read(store);
        grants.folders.insert(folder.to_owned(), grant.to_text());
        grants.write(store)
    })
}

/// What this program has opened. A window reads the pictures of the profiles
/// long after the list, so a folder stays open until the program ends.
static OPEN: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

/// Opens the folders that the user has chosen. One that is gone, was replaced
/// or lost its permission stays closed, and the settings ask for it again.
pub fn open(store: &impl Store) {
    let mut open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    for (folder, text) in Grants::read(store).folders {
        if open.get(&folder) == Some(&text) {
            continue;
        }
        let Some(grant) = FolderGrant::from_text(&text) else {
            continue;
        };
        let Ok(access) = bookmarks::reopen(&folder, Some(&grant)) else {
            continue;
        };
        let mut text = text;
        if let Some(fresh) = access.renewed()
            && keep(store, &folder, fresh).is_ok()
        {
            text = fresh.to_text();
        }
        // The end of the access would close the folder.
        std::mem::forget(access);
        open.insert(folder, text);
    }
}

/// Whether the user has let this program read the folder.
pub fn is_open(folder: &Path) -> bool {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner);
    open.keys().any(|chosen| folder.starts_with(chosen))
}

/// Remembers the folder that the user has chosen, while the panel still gives
/// access to it. One above the wanted folder does as well.
pub fn allow(store: &impl Store, wanted: &Path, chosen: &Path) -> Result<(), PortError> {
    let real = |folder: &Path| folder.canonicalize().unwrap_or_else(|_| folder.to_owned());
    if !real(wanted).starts_with(real(chosen)) {
        return Err(PortError::new(say!(
            "mac-other-folder",
            folder = wanted.display().to_string()
        )));
    }
    let grant = bookmarks::remember(chosen, Rights::Read)?;
    keep(store, chosen, &grant)
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::FakeStore;

    #[test]
    fn a_chosen_folder_opens_the_ones_below_and_no_other() {
        let area = tempfile::tempdir().unwrap();
        let area = area.path().canonicalize().unwrap();
        let data = area.join("Google/Chrome");
        let other = area.join("Firefox");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        let store = FakeStore::default();
        open(&store);
        assert!(!is_open(&data));

        let error = allow(&store, &data, &other).unwrap_err();
        assert!(error.to_string().contains("Google/Chrome"), "{error}");
        assert_eq!(store.read(Record::Access).unwrap(), None);

        // The user went one folder up.
        allow(&store, &data, &area.join("Google")).unwrap();
        open(&store);
        assert!(is_open(&data) && !is_open(&other));

        // A second choice leaves the first one alone.
        allow(&store, &other, &other).unwrap();
        open(&store);
        assert!(is_open(&data) && is_open(&other));
        assert_eq!(Grants::read(&store).folders.len(), 2);
    }

    #[test]
    fn a_damaged_file_or_a_replaced_folder_only_means_to_ask_again() {
        let area = tempfile::tempdir().unwrap();
        let area = area.path().canonicalize().unwrap();
        let data = area.join("Chrome");
        std::fs::create_dir(&data).unwrap();
        let store = FakeStore::default();
        store.replace(Record::Access, b"{ \"folders\": 3").unwrap();
        open(&store);
        let foreign = format!("{{\"folders\": {{{data:?}: \"no grant\"}}}}");
        store.replace(Record::Access, foreign.as_bytes()).unwrap();
        open(&store);
        assert!(!is_open(&data));

        allow(&store, &data, &data).unwrap();
        std::fs::rename(&data, area.join("moved")).unwrap();
        std::fs::create_dir(&data).unwrap();
        open(&store);
        assert!(!is_open(&data));
    }
}

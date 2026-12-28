//! Notices when a list of default apps changes.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::mem::MaybeUninit;
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use viareto_core::ports::PortError;

use super::System;
use crate::role::RoleChanges;

/// The folders with the lists. A program puts a new file in the place of the
/// old one, so a watch on the file itself would end with the first change.
struct Watch {
    folders: OwnedFd,
    names: BTreeSet<OsString>,
}

/// Tells when somebody may have changed the default browser.
pub fn role_changes() -> Result<Box<dyn RoleChanges>, PortError> {
    Ok(Box::new(Watch::new(&System::default())?))
}

fn failed(error: rustix::io::Errno) -> PortError {
    PortError::new(viareto_core::say!(
        "linux-watch-default",
        error = error.to_string()
    ))
}

impl Watch {
    fn new(system: &System) -> Result<Watch, PortError> {
        let folders = inotify::init(CreateFlags::CLOEXEC).map_err(failed)?;
        let parents: BTreeSet<&Path> = system
            .lists
            .iter()
            .filter_map(|list| list.parent())
            .collect();
        let events = WatchFlags::CLOSE_WRITE | WatchFlags::MOVE | WatchFlags::DELETE;
        let mut last = None;
        let mut count = 0;
        for folder in parents {
            match inotify::add_watch(&folders, folder, events | WatchFlags::ONLYDIR) {
                Ok(_) => count += 1,
                // Most of the folders of the specification do not exist.
                Err(error) => last = Some(error),
            }
        }
        if let Some(error) = last.filter(|_| count == 0) {
            return Err(failed(error));
        }
        let names = system.lists.iter().filter_map(|list| list.file_name());
        Ok(Watch {
            folders,
            names: names.map(OsStr::to_owned).collect(),
        })
    }
}

impl RoleChanges for Watch {
    fn wait(&mut self) -> Result<(), PortError> {
        let mut buffer = [MaybeUninit::uninit(); 4096];
        let mut events = inotify::Reader::new(&self.folders, &mut buffer);
        loop {
            let event = match events.next() {
                Ok(event) => event,
                Err(rustix::io::Errno::INTR) => continue,
                Err(error) => return Err(failed(error)),
            };
            // Without a name there were too many events to keep.
            let is_list = event
                .file_name()
                .is_none_or(|name| self.names.contains(OsStr::from_bytes(name.to_bytes())));
            if is_list {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::mpsc::channel;
    use std::thread;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_new_list_ends_the_wait() {
        let folder = tempfile::tempdir().unwrap();
        let list = folder.path().join("mimeapps.list");
        let system = System {
            lists: vec![folder.path().join("missing/mimeapps.list"), list.clone()],
            ..System::in_folders(Vec::new())
        };
        let mut watch = Watch::new(&system).unwrap();
        let (sender, changes) = channel();
        thread::spawn(
            move || {
                while watch.wait().is_ok() && sender.send(()).is_ok() {}
            },
        );
        let quiet = Duration::from_millis(300);
        fs::write(folder.path().join("other"), "").unwrap();
        assert!(changes.recv_timeout(quiet).is_err());
        fs::write(folder.path().join("new"), "").unwrap();
        fs::rename(folder.path().join("new"), &list).unwrap();
        changes.recv_timeout(Duration::from_secs(10)).unwrap();
        fs::write(&list, "[Default Applications]\n").unwrap();
        changes.recv_timeout(Duration::from_secs(10)).unwrap();
        fs::remove_file(&list).unwrap();
        changes.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(changes.recv_timeout(quiet).is_err());
    }

    #[test]
    fn no_folder_is_an_error() {
        let system = System {
            lists: vec!["/nowhere/mimeapps.list".into()],
            ..System::in_folders(Vec::new())
        };
        assert!(Watch::new(&system).is_err());
    }
}

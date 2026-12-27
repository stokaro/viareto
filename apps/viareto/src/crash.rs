//! A note about a mistake of the program, for a report. Nothing is sent.

use std::backtrace::Backtrace;
use std::panic;
use std::time::{SystemTime, UNIX_EPOCH};

use viareto_core::report::Crash;
use viareto_system::store::FileStore;

/// From now on every panic leaves a note.
pub fn note() {
    // Without the files the report has nothing about it.
    if let Ok(store) = FileStore::standard() {
        note_in(store);
    }
}

/// The message stays out of the note and goes to standard error only, because
/// it can have a link in it.
fn note_in(store: FileStore) {
    let before = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        before(info);
        let at = SystemTime::now().duration_since(UNIX_EPOCH);
        let at = at.map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(0));
        let trace = Backtrace::force_capture().to_string();
        let (file, line) = info
            .location()
            .map_or(("", 0), |place| (place.file(), place.line()));
        let _ = Crash::new(file, line, &trace, at).write(&store);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_leaves_a_note_without_its_message() {
        let folder = tempfile::tempdir().unwrap();
        let store = FileStore::in_folder(folder.path());
        note_in(store.clone());
        let broken = std::thread::spawn(|| panic!("cannot open https://secret.example/"));
        assert!(broken.join().is_err());
        drop(panic::take_hook());
        let crash = Crash::read(&store).expect("there is a note");
        assert!(
            crash.place.contains("apps/viareto/src/crash.rs:"),
            "{crash:?}"
        );
        assert!(!format!("{crash:?}").contains("secret"), "{crash:?}");
        assert!(crash.at > 1_700_000_000_000 && !crash.told);
    }
}

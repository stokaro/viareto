//! Opens links in a profile of a Chromium browser without an argument.
//!
//! The App Sandbox drops the arguments that a program passes to another one.
//! Chromium has a file for a link on the desktop that names a profile beside
//! the address, and opens the link there. It does so since version 126:
//! <https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/shortcuts/chrome_webloc_file.h>
//!
//! - The system refuses a sandboxed program that hands a file to an app that
//!   does not declare its kind. The browser has nothing then.
//! - The declaration alone says too little: Edge has it from Chromium and
//!   downloads the file. The registry of browsers names those that open it.
//! - The browser reads the file after the system has reported a success. A file
//!   that is gone by then is a lost link, so it stays for a while.
//! - The browser passes over an address that it does not take from a file, and
//!   says so only in its log. The caller hands over web links only.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};
use std::{fs, thread};

use plist::{Dictionary, Value};
use viareto_core::ports::PortError;
use viareto_core::target::ProfileId;

const KIND: &str = "org.chromium.shortcut";
const EXTENSION: &str = ".crwebloc";

/// How long a file stays. A browser that starts for the first time can wait
/// for an answer of the user.
const KEEP: Duration = Duration::from_secs(10 * 60);

/// A page for a browser that starts without a link: the file needs one.
const NO_PAGE: &str = "about:blank";

/// Whether an app with this `Info.plist` declares such files.
pub fn declared(info: &Dictionary) -> bool {
    info.get("CFBundleDocumentTypes")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_dictionary)
        .any(|kind| super::strings(kind, "LSItemContentTypes").any(|id| id == KIND))
}

/// The files lie in the folder for temporary files, which is in the container
/// of the application.
pub fn folder() -> PathBuf {
    std::env::temp_dir().join("Viareto Links")
}

/// Writes a file for each link. The name says nothing about the link, and only
/// the user can read it.
pub fn write(
    folder: &Path,
    profile: &ProfileId,
    links: &[&str],
) -> Result<Vec<PathBuf>, PortError> {
    let failed =
        |error: &dyn std::fmt::Display| PortError::new(crate::explain(folder.display(), error));
    fs::create_dir_all(folder).map_err(|error| failed(&error))?;
    let links = if links.is_empty() { &[NO_PAGE] } else { links };
    let write = |link: &&str| {
        let mut fields = Dictionary::new();
        fields.insert("URL".to_owned(), Value::from(*link));
        fields.insert("CrProfile".to_owned(), Value::from(profile.as_str()));
        let mut content = Vec::new();
        Value::Dictionary(fields)
            .to_writer_xml(&mut content)
            .map_err(|error| failed(&error))?;
        let mut file = tempfile::Builder::new()
            .suffix(EXTENSION)
            .tempfile_in(folder)
            .map_err(|error| failed(&error))?;
        file.write_all(&content).map_err(|error| failed(&error))?;
        Ok(file.into_temp_path())
    };
    // Until the last one is there, a failure takes all of them away.
    let files = links.iter().map(write).collect::<Result<Vec<_>, _>>()?;
    files
        .into_iter()
        .map(|file| file.keep().map_err(|error| failed(&error)))
        .collect()
}

/// Deletes the files that are older than this, and returns how many stay.
fn sweep(folder: &Path, age: Duration) -> usize {
    let now = SystemTime::now();
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    let files = entries.filter(|entry| entry.file_name().to_string_lossy().ends_with(EXTENSION));
    files
        .filter(|entry| {
            let written = entry.metadata().and_then(|data| data.modified());
            // A clock that was set back makes a file from the future.
            let is_new = written.is_ok_and(|at| now.duration_since(at).is_ok_and(|old| old < age));
            is_new || fs::remove_file(entry.path()).is_err()
        })
        .count()
}

/// Deletes what an earlier program left behind.
pub fn sweep_old() {
    sweep(&folder(), KEEP);
}

/// Deletes the files once the browser had time to read them. One thread waits
/// for all of them. When the program ends before, the next one deletes them.
pub fn sweep_later() {
    static WAITS: AtomicBool = AtomicBool::new(false);
    if WAITS.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(|| {
        loop {
            thread::sleep(KEEP);
            // A file that comes from now on has a thread of its own.
            WAITS.store(false, Ordering::SeqCst);
            if sweep(&folder(), KEEP) == 0 || WAITS.swap(true, Ordering::SeqCst) {
                return;
            }
        }
    });
}

/// Deletes the files at once, with their folder.
pub fn remove(folder: &Path) -> bool {
    sweep(folder, Duration::ZERO);
    fs::remove_dir(folder).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(text: &str) -> Dictionary {
        let text = format!("<plist version=\"1.0\"><dict>{text}</dict></plist>");
        let value = Value::from_reader_xml(text.as_bytes()).unwrap();
        value.into_dictionary().unwrap()
    }

    #[test]
    fn the_kind_of_file_counts_only_where_an_app_opens_it() {
        let kinds = |ids: &str| {
            info(&format!(
                "<key>CFBundleDocumentTypes</key><array>\
                 <dict><key>LSItemContentTypes</key><array><string>public.html</string></array></dict>\
                 <dict><key>LSItemContentTypes</key><array>{ids}</array></dict></array>"
            ))
        };
        assert!(declared(&kinds("<string>org.chromium.shortcut</string>")));
        // Opera 136 has the extensions of Chromium and not its links.
        assert!(!declared(&kinds("<string>org.chromium.extension</string>")));
        assert!(!declared(&info("")));
        // An app can say that such files exist without opening them.
        let exports = "<key>UTExportedTypeDeclarations</key><array><dict>\
                       <key>UTTypeIdentifier</key><string>org.chromium.shortcut</string></dict></array>";
        assert!(!declared(&info(exports)));
    }

    #[test]
    fn each_link_gets_a_private_file_with_the_profile_and_the_whole_address() {
        use std::os::unix::fs::PermissionsExt as _;
        let area = tempfile::tempdir().unwrap();
        let folder = area.path().join("links");
        let links = [
            "https://a.example/a%20b?q=\"c\"&r=<d>#e",
            "https://b.example/]]>?x=%26amp;",
        ];
        let files = write(&folder, &ProfileId::new("Profile 1"), &links).unwrap();
        assert_eq!(files.len(), 2);
        for (file, link) in files.iter().zip(links) {
            let name = file.file_name().unwrap().to_str().unwrap();
            assert!(name.ends_with(".crwebloc") && !name.contains("example"));
            let mode = fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
            let value = Value::from_file(file).unwrap();
            let fields = value.as_dictionary().unwrap();
            assert_eq!(fields.len(), 2);
            assert_eq!(fields["URL"].as_string(), Some(link));
            assert_eq!(fields["CrProfile"].as_string(), Some("Profile 1"));
        }
        let empty = write(&folder, &ProfileId::new("Default"), &[]).unwrap();
        let value = Value::from_file(&empty[0]).unwrap();
        let page = value.as_dictionary().unwrap()["URL"].as_string();
        assert_eq!(page, Some("about:blank"));
    }

    #[test]
    fn a_file_stays_until_the_browser_had_time_to_read_it() {
        let area = tempfile::tempdir().unwrap();
        let folder = area.path().join("links");
        let link = ["https://a.example/"];
        let files = write(&folder, &ProfileId::new("Default"), &link).unwrap();
        let foreign = folder.join("notes.txt");
        fs::write(&foreign, "mine").unwrap();
        assert_eq!(sweep(&folder, KEEP), 1);
        assert!(files[0].exists());
        let old = SystemTime::now() - KEEP * 2;
        let file = fs::File::options().write(true).open(&files[0]).unwrap();
        file.set_modified(old).unwrap();
        assert_eq!(sweep(&folder, KEEP), 0);
        assert!(!files[0].exists() && foreign.exists());
        // Somebody else's file keeps the folder.
        write(&folder, &ProfileId::new("Default"), &link).unwrap();
        assert!(!remove(&folder));
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 1);
        fs::remove_file(&foreign).unwrap();
        assert!(remove(&folder) && !folder.exists());
    }
}

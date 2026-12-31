//! Viareto's files on disk.
//!
//! `docs/settings.md` lists the locations.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use viareto_core::browsers::{self, OWN_IDS};
use viareto_core::ports::{Aside, Folders, PortError, Record, Stamp, Store};
use viareto_core::sync;

use crate::{handover, policies};

/// Puts every file into one folder. For tests, for a portable installation
/// and for trying a build without touching the real settings.
pub const FOLDER_VARIABLE: &str = "VIARETO_DATA_DIR";

const LOCK: &str = "viareto.lock";

/// The part of a name that marks a file as unfinished or set aside.
const TEMPORARY: &str = ".tmp-";

/// Files in the folders the system reserves for application data.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileStore {
    settings: PathBuf,
    /// Data that is not a setting. The same folder on macOS and Windows.
    state: PathBuf,
    /// Where a running application listens, if there is a place for it.
    run: Option<PathBuf>,
    /// Whether the preferences that macOS keeps for the application belong to
    /// these files.
    has_preferences: bool,
    /// Whether what an organization has set on this computer counts. In a
    /// folder of its own, `managed.json` stands in for it.
    is_managed: bool,
}

impl FileStore {
    /// The user's own files, or an error when the system names no folder.
    pub fn standard() -> Result<FileStore, PortError> {
        FileStore::from_variables(&|name| std::env::var_os(name).filter(|value| !value.is_empty()))
    }

    /// Everything in one folder.
    pub fn in_folder(folder: impl Into<PathBuf>) -> FileStore {
        let folder = folder.into();
        FileStore {
            settings: folder.clone(),
            run: Some(folder.join("run")),
            state: folder,
            has_preferences: false,
            is_managed: false,
        }
    }

    fn from_variables(variable: &dyn Fn(&str) -> Option<OsString>) -> Result<FileStore, PortError> {
        if let Some(folder) = variable(FOLDER_VARIABLE) {
            return Ok(FileStore::in_folder(folder));
        }
        let run = handover::folder_from(variable).ok();
        let missing =
            |name: &str| PortError::new(viareto_core::say!("system-missing-variable", name = name));
        if cfg!(windows) {
            let roaming = variable("APPDATA").ok_or_else(|| missing("APPDATA"))?;
            return Ok(FileStore {
                run,
                is_managed: true,
                ..FileStore::in_folder(Path::new(&roaming).join("Viareto"))
            });
        }
        let home = variable("HOME").ok_or_else(|| missing("HOME"));
        if cfg!(target_os = "macos") {
            return Ok(FileStore {
                run,
                has_preferences: true,
                is_managed: true,
                ..FileStore::in_folder(
                    Path::new(&home?).join("Library/Application Support/Viareto"),
                )
            });
        }
        // The XDG specification ignores a relative path.
        let base = |name: &str, default: &str| match variable(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
        {
            Some(path) => Ok(path),
            None => home.clone().map(|home| Path::new(&home).join(default)),
        };
        Ok(FileStore {
            settings: base("XDG_CONFIG_HOME", ".config")?.join("viareto"),
            state: base("XDG_STATE_HOME", ".local/state")?.join("viareto"),
            run,
            has_preferences: false,
            is_managed: true,
        })
    }

    pub fn path(&self, record: Record) -> PathBuf {
        let folder = match record {
            Record::Settings | Record::Browsers | Record::Managed => &self.settings,
            Record::History
            | Record::Memory
            | Record::Waiting
            | Record::Shared
            | Record::Crash
            | Record::Safari
            | Record::Access => &self.state,
        };
        folder.join(record.file_name())
    }

    fn folders(&self) -> Vec<&Path> {
        let mut folders = vec![self.settings.as_path()];
        if self.state != self.settings {
            folders.push(&self.state);
        }
        folders
    }
}

fn at(path: &Path) -> impl FnOnce(io::Error) -> PortError + '_ {
    move |error| PortError::new(crate::explain(path.display(), error))
}

/// Creates a folder that only the user can read, with its parents.
pub(crate) fn create_folder(folder: &Path) -> Result<(), PortError> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    builder.create(folder).map_err(at(folder))
}

fn private_file(options: &mut OpenOptions) -> &mut OpenOptions {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options
}

#[derive(Clone, Copy, Debug)]
enum WriteMode {
    /// Only the user may read it.
    Private,
    /// Keep the file's permissions when replacing settings in a shared folder.
    Shared,
    /// Only if no file exists. Use the rights of any new file in this folder.
    First,
}

/// Write and sync the contents beside the destination before publishing
/// them. Only the owner of the temporary file can clean it up.
fn write_file(path: &Path, content: &[u8], mode: WriteMode) -> Result<(), PortError> {
    let folder = path.parent().ok_or_else(|| {
        PortError::new(viareto_core::say!(
            "system-no-parent",
            path = path.display().to_string()
        ))
    })?;
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(TEMPORARY);
    let mut builder = tempfile::Builder::new();
    builder.prefix(&name);
    let before = match mode {
        WriteMode::Shared => fs::metadata(path).ok().map(|old| old.permissions()),
        WriteMode::Private | WriteMode::First => None,
    };
    #[cfg(unix)]
    if !matches!(mode, WriteMode::Private) && before.is_none() {
        use std::os::unix::fs::PermissionsExt as _;
        // The system applies the user's umask at creation. Otherwise the
        // temporary file stays private until all the contents are ready.
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    let mut file = builder.tempfile_in(folder).map_err(at(path))?;
    file.write_all(content).map_err(at(path))?;
    if let Some(rights) = before {
        file.as_file().set_permissions(rights).map_err(at(path))?;
    }
    file.as_file().sync_all().map_err(at(path))?;
    let temporary = file.into_temp_path();
    if matches!(mode, WriteMode::First) {
        if let Err(failure) = temporary.persist_noclobber(path) {
            if failure.error.kind() == io::ErrorKind::AlreadyExists {
                return Err(PortError::new(viareto_core::say!("shared-changed")));
            }
            return Err(at(path)(failure.error));
        }
    } else {
        temporary
            .persist(path)
            .map_err(|failure| at(path)(failure.error))?;
    }
    // The rename itself has to survive a power failure too. Windows has
    // no such call for a folder.
    #[cfg(unix)]
    if let Ok(folder) = fs::File::open(folder) {
        let _ = folder.sync_all();
    }
    Ok(())
}

/// Adds the browsers from the file of the user to the ones that Viareto knows.
/// A program does it once at its start, before it looks for browsers.
pub fn read_browsers() {
    let content = FileStore::standard().and_then(|store| store.read(Record::Browsers));
    if let Ok(Some(content)) = content {
        browsers::add_local(&content);
    }
}

impl Store for FileStore {
    fn read(&self, record: Record) -> Result<Option<Vec<u8>>, PortError> {
        if record == Record::Managed && self.is_managed {
            return policies::read();
        }
        let path = self.path(record);
        match fs::read(&path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(at(&path)(error)),
        }
    }

    fn replace(&self, record: Record, content: &[u8]) -> Result<(), PortError> {
        let path = self.path(record);
        // A user may keep the file elsewhere and link to it. The link stays,
        // and the file it names is replaced.
        let path = match fs::symlink_metadata(&path) {
            Ok(found) if found.is_symlink() => fs::canonicalize(&path).map_err(at(&path))?,
            _ => path,
        };
        if let Some(folder) = path.parent() {
            create_folder(folder)?;
        }
        write_file(&path, content, WriteMode::Private)
    }

    fn set_aside(&self, record: Record, why: Aside) -> Result<String, PortError> {
        let path = self.path(record);
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_secs());
        for attempt in 0..100 {
            let kept = path.with_file_name(format!(
                "{}{}{}",
                record.file_name(),
                why.suffix(),
                seconds + attempt
            ));
            if !kept.exists() {
                fs::rename(&path, &kept).map_err(at(&path))?;
                return Ok(kept.display().to_string());
            }
        }
        Err(PortError::new(viareto_core::say!(
            "system-copies",
            path = path.display().to_string()
        )))
    }

    fn stamp(&self, record: Record) -> Option<Stamp> {
        if record == Record::Managed && self.is_managed {
            // There is no file to look at, and it is short.
            let content = policies::read().transpose()?;
            return Some(Stamp(match content {
                Ok(content) => String::from_utf8_lossy(&content).into_owned(),
                Err(error) => error.to_string(),
            }));
        }
        let found = fs::metadata(self.path(record)).ok()?;
        let changed = found
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .unwrap_or_default();
        #[cfg(unix)]
        let identity = std::os::unix::fs::MetadataExt::ino(&found);
        #[cfg(not(unix))]
        let identity = 0;
        Some(Stamp(format!(
            "{}-{}-{identity}",
            changed.as_nanos(),
            found.len()
        )))
    }

    fn exclusive(&self, work: &mut dyn FnMut() -> Result<(), PortError>) -> Result<(), PortError> {
        create_folder(&self.settings)?;
        let path = self.settings.join(LOCK);
        let lock = private_file(OpenOptions::new().write(true).create(true).truncate(false))
            .open(&path)
            .map_err(at(&path))?;
        // The lock ends with the handle, also when the process dies.
        lock.lock().map_err(at(&path))?;
        work()
    }

    fn remove(&self, record: Record) -> Result<(), PortError> {
        let path = self.path(record);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(at(&path)(error)),
            _ => Ok(()),
        }
    }

    fn remove_all(&self) -> Result<Vec<String>, PortError> {
        let mut removed = match &self.run {
            Some(run) => handover::remove(run)?,
            None => Vec::new(),
        };
        if self.has_preferences && remove_preferences(OWN_IDS[0]) {
            removed.push(viareto_core::say!("system-preferences", name = OWN_IDS[0]));
        }
        // They belong to the application, like its preferences.
        #[cfg(target_os = "macos")]
        if self.has_preferences {
            let links = crate::macos::shortcut::folder();
            if crate::macos::shortcut::remove(&links) {
                removed.push(links.display().to_string());
            }
        }
        for folder in self.folders() {
            let entries = match fs::read_dir(folder) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(at(folder)(error)),
            };
            for entry in entries {
                let path = entry.map_err(at(folder))?.path();
                if is_own(&path) {
                    fs::remove_file(&path).map_err(at(&path))?;
                    removed.push(path.display().to_string());
                }
            }
            // A folder with files of the user stays.
            if fs::remove_dir(folder).is_ok() {
                removed.push(folder.display().to_string());
            }
        }
        removed.sort();
        Ok(removed)
    }
}

/// Folders of the user, which a sync tool may keep in step.
#[derive(Clone, Copy, Debug)]
pub struct Shared;

impl Folders for Shared {
    #[cfg(all(target_os = "macos", feature = "mac-app-sandbox"))]
    fn remember(
        &self,
        folder: &Path,
    ) -> Result<Option<viareto_core::ports::FolderGrant>, PortError> {
        use crate::macos::bookmarks::{Rights, remember};
        remember(folder, Rights::Write).map(Some)
    }

    #[cfg(all(target_os = "macos", feature = "mac-app-sandbox"))]
    fn reopen(
        &self,
        folder: &Path,
        grant: Option<&viareto_core::ports::FolderGrant>,
    ) -> Result<Box<dyn viareto_core::ports::FolderAccess + '_>, PortError> {
        crate::macos::bookmarks::reopen(folder, grant)
    }

    fn read(&self, folder: &Path) -> Result<Option<Vec<u8>>, PortError> {
        let path = folder.join(sync::FILE_NAME);
        match fs::read(&path) {
            Ok(content) => Ok(Some(content)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => match folder.is_dir() {
                true => Ok(None),
                // It can be on a disk that comes later.
                false => Err(PortError::new(viareto_core::say!(
                    "system-no-folder",
                    folder = folder.display().to_string()
                ))),
            },
            Err(error) => Err(at(&path)(error)),
        }
    }

    fn create(&self, folder: &Path, content: &[u8]) -> Result<(), PortError> {
        write_file(&folder.join(sync::FILE_NAME), content, WriteMode::First)
    }

    /// The file gets the rights that files in this folder have: it can be
    /// shared with other people on purpose.
    fn replace(&self, folder: &Path, content: &[u8]) -> Result<(), PortError> {
        let path = folder.join(sync::FILE_NAME);
        // Somebody can link to the file, as with dotfiles.
        let path = fs::canonicalize(&path).unwrap_or(path);
        write_file(&path, content, WriteMode::Shared)
    }

    fn new_computer(&self) -> Result<String, PortError> {
        let mut bytes = [0; 4];
        getrandom::fill(&mut bytes).map_err(|error| PortError::new(error.to_string()))?;
        Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

/// Removes what macOS keeps for an application, such as the places of its
/// windows, and returns whether there was something.
fn remove_preferences(application: &str) -> bool {
    Command::new("/usr/bin/defaults")
        .args(["delete", application])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// Whether Viareto created the file. Everything else in the folder belongs to
/// the user.
fn is_own(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    name == LOCK
        || Record::ALL.iter().any(|record| {
            name.strip_prefix(record.file_name()).is_some_and(|rest| {
                rest.is_empty()
                    || rest.starts_with(TEMPORARY)
                    || rest.starts_with(Aside::Damaged.suffix())
                    || rest.starts_with(Aside::Replaced.suffix())
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use viareto_core::feature::Platform;
    use viareto_core::settings::SettingsFile;
    use viareto_core::sync::Start;

    fn folder() -> tempfile::TempDir {
        tempfile::tempdir().expect("a temporary folder")
    }

    fn with_variables(variables: &[(&str, &str)]) -> Result<FileStore, PortError> {
        let variables: BTreeMap<&str, &str> = variables.iter().copied().collect();
        FileStore::from_variables(&|name| variables.get(name).map(OsString::from))
    }

    #[test]
    fn the_files_are_in_the_documented_locations() {
        let store = with_variables(&[
            ("HOME", "/home/me"),
            ("APPDATA", r"C:\Users\me\AppData\Roaming"),
        ])
        .unwrap();
        let settings = store.path(Record::Settings);
        let history = store.path(Record::History);
        if cfg!(windows) {
            let folder = Path::new(r"C:\Users\me\AppData\Roaming\Viareto");
            assert_eq!(settings, folder.join("settings.json"));
            assert_eq!(history, folder.join("history.json"));
        } else if cfg!(target_os = "macos") {
            let folder = Path::new("/home/me/Library/Application Support/Viareto");
            assert_eq!(settings, folder.join("settings.json"));
            assert_eq!(history, folder.join("history.json"));
        } else {
            assert_eq!(
                settings,
                Path::new("/home/me/.config/viareto/settings.json")
            );
            assert_eq!(
                history,
                Path::new("/home/me/.local/state/viareto/history.json")
            );
        }
        // Without a place for the application to listen there are settings
        // all the same.
        let run = (!cfg!(windows)).then(|| {
            let folder = if cfg!(all(target_os = "macos", feature = "mac-app-sandbox")) {
                "/home/me/.viareto"
            } else if cfg!(target_os = "macos") {
                "/home/me/Library/Application Support/Viareto/run"
            } else {
                "/home/me/.local/state/viareto/run"
            };
            PathBuf::from(folder)
        });
        assert_eq!(store.run, run);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_xdg_variables_move_the_files_unless_they_are_relative() {
        let store = with_variables(&[
            ("HOME", "/home/me"),
            ("XDG_CONFIG_HOME", "/etc/me"),
            ("XDG_STATE_HOME", "relative"),
        ])
        .unwrap();
        assert_eq!(
            store.path(Record::Settings),
            Path::new("/etc/me/viareto/settings.json")
        );
        assert_eq!(
            store.path(Record::History),
            Path::new("/home/me/.local/state/viareto/history.json")
        );
    }

    #[test]
    fn a_variable_puts_everything_into_one_folder() {
        let store = with_variables(&[(FOLDER_VARIABLE, "there")]).unwrap();
        assert_eq!(store, FileStore::in_folder("there"));
        assert!(with_variables(&[]).is_err());
    }

    #[test]
    fn a_previous_writers_temporary_file_is_not_ours_to_remove() {
        // Use a fresh process so even an implementation that starts its file
        // counter at zero must handle a left-over file from an earlier PID.
        const CHILD: &str = "VIARETO_TEST_TEMPORARY_OWNER";
        if std::env::var_os(CHILD).is_none() {
            let output = Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "store::tests::a_previous_writers_temporary_file_is_not_ours_to_remove",
                    "--nocapture",
                ])
                .env(CHILD, "1")
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
            assert!(String::from_utf8_lossy(&output.stdout).contains("1 passed"));
            return;
        }
        let folder = folder();
        let other = folder.path().join(format!(
            "{}{TEMPORARY}{}-0",
            sync::FILE_NAME,
            std::process::id()
        ));
        fs::write(&other, b"unfinished").unwrap();
        let saved = Shared.replace(folder.path(), b"complete");
        assert_eq!(fs::read(&other).unwrap(), b"unfinished");
        saved.unwrap();
        assert_eq!(Shared.read(folder.path()).unwrap().unwrap(), b"complete");
    }

    #[test]
    fn only_one_writer_can_start_the_shared_file() {
        let home = folder();
        let path = home.path();
        let start = std::sync::Barrier::new(8);
        let win = std::thread::scope(|scope| {
            let writers = (0..8u8)
                .map(|writer| {
                    let start = &start;
                    scope.spawn(move || {
                        let bytes = vec![writer; 32 * 1024];
                        start.wait();
                        Shared.create(path, &bytes).ok().map(|()| bytes)
                    })
                })
                .collect::<Vec<_>>();
            writers
                .into_iter()
                .filter_map(|task| task.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(win.len(), 1);
        assert_eq!(Shared.read(path).unwrap().unwrap(), win[0]);
        assert!(Shared.create(path, b"later").is_err());
        assert_eq!(Shared.read(path).unwrap().unwrap(), win[0]);
        assert_eq!(fs::read_dir(path).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let other = path.join("ordinary");
            fs::write(&other, b"").unwrap();
            let mode = |file| fs::metadata(file).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(path.join(sync::FILE_NAME)), mode(other));
        }
    }

    #[test]
    fn a_failed_file_replacement_leaves_the_original_and_no_scratch_file() {
        let home = folder();
        let path = home.path().join(sync::FILE_NAME);
        fs::create_dir(&path).unwrap();
        fs::write(path.join("marker"), b"keep").unwrap();
        assert!(
            Shared
                .replace(home.path(), b"cannot replace a directory")
                .is_err()
        );
        assert_eq!(fs::read(path.join("marker")).unwrap(), b"keep");
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 1);
    }

    #[test]
    fn content_is_replaced_and_leaves_no_temporary_file() {
        let folder = folder();
        let store = FileStore::in_folder(folder.path().join("a/b"));
        assert_eq!(store.read(Record::Settings), Ok(None));
        assert_eq!(store.stamp(Record::Settings), None);
        store.replace(Record::Settings, b"one").unwrap();
        let first = store.stamp(Record::Settings);
        store.replace(Record::Settings, b"two!").unwrap();
        assert_eq!(store.read(Record::Settings), Ok(Some(b"two!".to_vec())));
        assert_ne!(store.stamp(Record::Settings), first);
        let names: Vec<_> = fs::read_dir(folder.path().join("a/b"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
    }

    #[test]
    #[cfg(unix)]
    fn only_the_user_can_read_the_files() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = folder();
        let store = FileStore::in_folder(folder.path().join("viareto"));
        store.replace(Record::History, b"x").unwrap();
        let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&store.path(Record::History)), 0o600);
        assert_eq!(mode(&folder.path().join("viareto")), 0o700);
    }

    #[test]
    #[cfg(unix)]
    fn a_link_to_the_file_stays_a_link() {
        let folder = folder();
        let real = folder.path().join("dotfiles.json");
        fs::write(&real, b"old").unwrap();
        let store = FileStore::in_folder(folder.path().join("viareto"));
        fs::create_dir(folder.path().join("viareto")).unwrap();
        std::os::unix::fs::symlink(&real, store.path(Record::Settings)).unwrap();
        store.replace(Record::Settings, b"new").unwrap();
        assert!(
            fs::symlink_metadata(store.path(Record::Settings))
                .unwrap()
                .is_symlink()
        );
        assert_eq!(fs::read(real).unwrap(), b"new");
    }

    #[test]
    fn an_unfinished_write_does_not_touch_the_file() {
        let folder = folder();
        let store = FileStore::in_folder(folder.path());
        store.replace(Record::Settings, b"good").unwrap();
        // What a crash in the middle of a write leaves behind.
        fs::write(folder.path().join("settings.json.tmp-1-0"), b"ha").unwrap();
        assert_eq!(store.read(Record::Settings), Ok(Some(b"good".to_vec())));
        store.replace(Record::Settings, b"better").unwrap();
        assert_eq!(store.read(Record::Settings), Ok(Some(b"better".to_vec())));
    }

    #[test]
    fn a_damaged_file_is_kept_beside_the_new_one() {
        let folder = folder();
        let store = FileStore::in_folder(folder.path());
        for content in ["{ one", "{ two"] {
            fs::write(store.path(Record::Settings), content).unwrap();
            let (_, message) = SettingsFile::open(store.clone());
            let message = message.expect("the user is told");
            assert!(message.contains("settings.json.damaged-"), "{message}");
            assert_eq!(SettingsFile::open(store.clone()).1, None);
        }
        let kept = fs::read_dir(folder.path())
            .unwrap()
            .filter(|entry| {
                let name = entry.as_ref().unwrap().file_name();
                name.to_string_lossy().contains(Aside::Damaged.suffix())
            })
            .count();
        assert_eq!(kept, 2);
    }

    #[test]
    fn deleting_removes_what_viareto_made_and_nothing_else() {
        let folder = folder();
        let home = folder.path().join("viareto");
        let store = FileStore::in_folder(&home);
        store.replace(Record::Settings, b"{}").unwrap();
        for record in Record::ALL {
            store.replace(record, b"{}").unwrap();
        }
        store.exclusive(&mut || Ok(())).unwrap();
        fs::create_dir(home.join("run")).unwrap();
        fs::write(home.join("run/links.sock"), b"").unwrap();
        fs::write(home.join("run/links.lock"), b"").unwrap();
        fs::write(home.join("settings.json.damaged-1"), b"").unwrap();
        fs::write(home.join("settings.json.before-1"), b"").unwrap();
        fs::write(home.join("history.json.tmp-1-1"), b"").unwrap();
        // Both copies can still hold a local folder permission.
        fs::write(home.join("shared.json.damaged-1"), b"").unwrap();
        fs::write(home.join("shared.json.tmp-1-1"), b"").unwrap();
        fs::write(home.join("notes.txt"), b"mine").unwrap();
        fs::write(home.join("settings.json.mine"), b"mine").unwrap();
        fs::write(home.join(Record::Browsers.file_name()), b"mine").unwrap();
        let removed = store.remove_all().unwrap();
        let removed: Vec<_> = removed
            .iter()
            .map(|path| Path::new(path).strip_prefix(&home).unwrap())
            .collect();
        // Every kind of file that `docs/settings.md` lists.
        let expected = [
            "access.json",
            "crash.json",
            "history.json",
            "history.json.tmp-1-1",
            "memory.json",
            "run",
            "run/links.lock",
            "run/links.sock",
            "safari.json",
            "settings.json",
            "settings.json.before-1",
            "settings.json.damaged-1",
            "shared.json",
            "shared.json.damaged-1",
            "shared.json.tmp-1-1",
            "viareto.lock",
            "waiting.json",
        ];
        assert_eq!(removed, expected.map(Path::new));
        let mut left: Vec<_> = fs::read_dir(&home)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["browsers.json", "notes.txt", "settings.json.mine"]);

        fs::remove_file(home.join("browsers.json")).unwrap();
        fs::remove_file(home.join("notes.txt")).unwrap();
        fs::remove_file(home.join("settings.json.mine")).unwrap();
        store.remove_all().unwrap();
        assert!(!home.exists());
        assert_eq!(store.remove_all(), Ok(Vec::new()));
    }

    // The test program has no open panel. Use a fresh folder and the same
    // executable in a second process to exercise actual bookmark resolution.
    #[cfg(all(target_os = "macos", feature = "mac-app-sandbox"))]
    #[test]
    fn another_process_can_reopen_the_shared_folder() {
        const NEXT: &str = "VIARETO_TEST_FOLDER_RELOAD";
        if let Some(place) = std::env::var_os(NEXT) {
            let store = FileStore::in_folder(place);
            let (loaded, folder) = sync::peek(&store, &Shared, SystemTime::now())
                .unwrap()
                .unwrap();
            assert!(folder.trouble.is_none());
            assert!(loaded.settings.links.https);
            println!("reopened the folder");
            return;
        }

        let place = folder();
        let data = place.path().join("data");
        let store = FileStore::in_folder(&data);
        let shared = place.path().join("chosen");
        fs::create_dir(&shared).unwrap();
        sync::begin(
            &store,
            &Shared,
            &shared,
            Platform::Macos,
            Start::Create,
            SystemTime::now(),
        )
        .unwrap();
        let here = store.read(Record::Shared).unwrap().unwrap();
        let there = shared.join(sync::FILE_NAME);
        let remote = FileStore::in_folder(place.path().join("other"));
        sync::begin(
            &remote,
            &Shared,
            &shared,
            Platform::Macos,
            Start::Take,
            SystemTime::now(),
        )
        .unwrap();
        let (mut second, _) = SettingsFile::open(remote.clone());
        second
            .update(|settings| settings.links.https = true)
            .unwrap();
        assert_eq!(
            sync::exchange(&remote, &Shared, SystemTime::now())
                .unwrap()
                .trouble,
            None
        );
        // Only a new read of viareto.json sees that change.
        assert!(!SettingsFile::open(store.clone()).0.settings().links.https);
        assert!(there.is_file());
        let next = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "store::tests::another_process_can_reopen_the_shared_folder",
                "--nocapture",
            ])
            .env(NEXT, data)
            .output()
            .unwrap();
        assert!(
            next.status.success(),
            "{}",
            String::from_utf8_lossy(&next.stderr)
        );
        assert!(String::from_utf8_lossy(&next.stdout).contains("reopened the folder"));
        assert!(store.read(Record::Shared).unwrap().as_ref() == Some(&here));
    }

    #[test]
    fn several_computers_share_a_folder() {
        let place = folder();
        let shared = place.path().join("with a space");
        let computer = |name: &str| FileStore::in_folder(place.path().join(name));
        let (one, two) = (computer("one"), computer("two"));
        let system = Platform::Macos;
        let begin = |store: &FileStore| {
            let start = if Shared.read(&shared)?.is_none() {
                Start::Create
            } else {
                Start::Take
            };
            sync::begin(store, &Shared, &shared, system, start, SystemTime::now())
        };
        // Nobody makes the folder: it can be a disk that is not there.
        let why = begin(&one).unwrap_err().to_string();
        assert!(why.contains("with a space"), "{why}");
        fs::create_dir(&shared).unwrap();
        let (mut file, _) = SettingsFile::open(one.clone());
        file.update(|settings| settings.links.https = true).unwrap();
        assert_eq!(begin(&one), Ok(None));
        assert!(!one.path(Record::Settings).exists());
        begin(&two).unwrap();
        assert!(SettingsFile::open(two.clone()).0.settings().links.https);

        file.refresh();
        file.update(|settings| settings.links.clean = false)
            .unwrap();
        let exchange =
            |store: &FileStore| sync::exchange(store, &Shared, SystemTime::now()).unwrap();
        exchange(&one);
        assert!(exchange(&two).has_news);
        assert!(!SettingsFile::open(two.clone()).0.settings().links.clean);
        let numbers = [&one, &two].map(|store| sync::local(store).unwrap().unwrap().computer);
        assert_ne!(numbers[0], numbers[1]);

        // Nothing else is left in the folder, and it goes and comes.
        let there = || fs::read_dir(&shared).unwrap().count();
        assert_eq!(there(), 1);
        let away = place.path().join("away");
        fs::rename(&shared, &away).unwrap();
        file.refresh();
        file.update(|settings| settings.links.unwrap = false)
            .unwrap();
        let trouble = exchange(&one).trouble.unwrap();
        if cfg!(all(target_os = "macos", feature = "mac-app-sandbox")) {
            // The grant followed the folder away from the chosen path.
            assert_eq!(trouble, viareto_core::say!("mac-folder-denied"));
        } else {
            assert!(trouble.starts_with("there is no folder"), "{trouble}");
        }
        assert!(!shared.exists());
        fs::rename(&away, &shared).unwrap();
        assert_eq!(exchange(&one).trouble, None);
        exchange(&two);
        assert!(!SettingsFile::open(two).0.settings().links.unwrap);
    }

    #[cfg(unix)]
    #[test]
    fn a_shared_file_keeps_its_place_and_its_rights() {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        let place = folder();
        let (dotfiles, shared) = (place.path().join("dotfiles"), place.path().join("shared"));
        fs::create_dir(&dotfiles).unwrap();
        fs::create_dir(&shared).unwrap();
        let real = dotfiles.join("viareto.json");
        fs::write(&real, b"old").unwrap();
        fs::set_permissions(&real, fs::Permissions::from_mode(0o664)).unwrap();
        let link = shared.join(sync::FILE_NAME);
        symlink(&real, &link).unwrap();
        Shared.replace(&shared, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"new");
        let mode = fs::metadata(&real).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o664);
    }

    #[test]
    fn a_reset_leaves_the_running_application_alone() {
        let folder = folder();
        let store = FileStore::in_folder(folder.path().join("viareto"));
        let run = folder.path().join("viareto/run");
        let resident = handover::Resident::start(&run).unwrap().unwrap();
        assert_eq!(store.remove_all(), Ok(Vec::new()));
        assert!(run.join("links.sock").exists());
        drop(resident);
        let mut removed = Vec::new();
        assert!(handover::is_soon(|| {
            removed = store.remove_all().unwrap();
            !removed.is_empty()
        }));
        assert_eq!(removed.len(), 4);
        assert!(!folder.path().join("viareto").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_preferences_of_an_application_can_be_removed() {
        let application = format!("com.example.viareto-test-{}", std::process::id());
        let status = Command::new("/usr/bin/defaults")
            .args(["write", &application, "place", "here"])
            .status();
        assert!(status.unwrap().success());
        assert!(remove_preferences(&application));
        assert!(!remove_preferences(&application));
    }

    #[test]
    fn changes_of_two_programs_at_once_are_both_kept() {
        let folder = folder();
        let store = FileStore::in_folder(folder.path());
        std::thread::scope(|scope| {
            for writer in 0..4 {
                let store = store.clone();
                scope.spawn(move || {
                    let (mut file, _) = SettingsFile::open(store);
                    for host in 0..10 {
                        file.update(|settings| {
                            settings
                                .links
                                .expand_hosts
                                .push(format!("w{writer}h{host}.example"));
                        })
                        .unwrap();
                    }
                });
            }
        });
        let (file, message) = SettingsFile::open(store);
        assert_eq!(message, None);
        assert_eq!(file.settings().links.expand_hosts.len(), 40);
    }
}

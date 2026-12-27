//! Reads the profiles of a browser from the browser's own files. Nothing is
//! written to its folder, and a file that is missing, locked or of another
//! version only makes the list shorter.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rusqlite::{Connection, OpenFlags};
use viareto_core::browsers::{self, GROUPS, Known, Member};
use viareto_core::target::{Browser, Family, Profile, ProfileId, ProfilesUnknown};

use crate::containers;

/// More than any of these files needs. A larger one is not read.
const LIMIT: u64 = 64 * 1024 * 1024;

/// A folder a browser may keep its data in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DataFolder {
    pub path: PathBuf,
    /// The name of the same folder inside the browser's sandbox.
    pub inside: PathBuf,
}

impl From<PathBuf> for DataFolder {
    fn from(path: PathBuf) -> DataFolder {
        DataFolder {
            inside: path.clone(),
            path,
        }
    }
}

/// What a browser's files say.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Profiles {
    pub list: Vec<Profile>,
    pub data: Option<DataFolder>,
    pub unknown: Option<ProfilesUnknown>,
}

/// The profiles from the first folder that has a list of them.
pub fn read(known: &Known, folders: Vec<DataFolder>) -> Profiles {
    let file = match known.family {
        Family::Chromium => "Local State",
        Family::Firefox => "profiles.ini",
        Family::Safari | Family::Other => return Profiles::default(),
    };
    for folder in folders {
        let (list, unknown) = match contents(&folder.path.join(file)) {
            Ok(text) if known.family == Family::Chromium => {
                (browsers::chromium_profiles(&text, &folder.path), None)
            }
            Ok(text) => (firefox(&String::from_utf8_lossy(&text), &folder.path), None),
            Err(error) => match error.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => continue,
                io::ErrorKind::PermissionDenied => {
                    (Vec::new(), Some(ProfilesUnknown::NotPermitted))
                }
                _ => (Vec::new(), Some(ProfilesUnknown::Unreadable)),
            },
        };
        return Profiles {
            list,
            data: Some(folder),
            unknown,
        };
    }
    // The browser was never started.
    Profiles::default()
}

pub(crate) fn contents(file: &Path) -> io::Result<Vec<u8>> {
    if fs::metadata(file)?.len() > LIMIT {
        return Err(io::ErrorKind::FileTooLarge.into());
    }
    fs::read(file)
}

fn firefox(profiles_ini: &str, data: &Path) -> Vec<Profile> {
    let mut listed = browsers::firefox_profiles(profiles_ini);
    // Firefox makes a profile with this name beside the one it really uses.
    listed.retain(|listed| {
        listed.profile.name != "default"
            || data
                .join(listed.profile.id.as_str())
                .join("prefs.js")
                .exists()
    });
    let mut profiles = browsers::with_groups(listed, data, |group| {
        members(&data.join(GROUPS).join(format!("{group}.sqlite"))).unwrap_or_default()
    });
    for profile in &mut profiles {
        // The pictures of Firefox itself are not files.
        profile.picture = profile.picture.take().filter(|picture| picture.is_file());
    }
    profiles
}

/// The profiles in the database of a group.
///
/// Firefox may be writing to it, and SQLite may create files beside a
/// database it only reads. So a copy is read.
fn members(database: &Path) -> Option<Vec<Member>> {
    let folder = tempfile::tempdir().ok()?;
    let copy = folder.path().join("group.sqlite");
    let log = database.with_extension("sqlite-wal");
    for _ in 0..3 {
        let before = (state(database), state(&log));
        fs::write(&copy, contents(database).ok()?).ok()?;
        // Changes that are not in the database itself yet. The file only
        // exists while Firefox runs or after it crashed.
        let log_copy = copy.with_extension("sqlite-wal");
        match contents(&log) {
            Ok(changes) => fs::write(log_copy, changes).ok()?,
            Err(_) => fs::write(log_copy, []).ok()?,
        }
        if before == (state(database), state(&log)) {
            break;
        }
    }
    query(&copy).ok()
}

fn state(file: &Path) -> Option<(u64, SystemTime)> {
    let found = fs::metadata(file).ok()?;
    Some((found.len(), found.modified().ok()?))
}

fn query(database: &Path) -> rusqlite::Result<Vec<Member>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(database, flags)?;
    let mut statement =
        connection.prepare("SELECT path, name, avatar FROM Profiles ORDER BY id")?;
    let rows = statement.query_map([], |row| {
        Ok(Member {
            path: row.get(0)?,
            name: row.get(1)?,
            avatar: row.get(2).unwrap_or_default(),
        })
    })?;
    // One row that cannot be read does not cost the others.
    Ok(rows.filter_map(Result::ok).collect())
}

/// Where a browser is on the disk.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Installed {
    /// The folder the program is in.
    pub program: Option<PathBuf>,
    /// The folder its profiles were read from.
    pub data: Option<PathBuf>,
}

/// Firefox and its editions share one list of profiles, and an older version
/// refuses a profile that a newer one has used. So a profile stays only with
/// the edition that used it last, if that one is installed. `installed`
/// belongs to the browsers one by one.
pub fn separate(browsers: &mut [Browser], installed: &[Installed]) {
    // The registry and Firefox can spell the same path differently.
    let lower = |path: &Path| PathBuf::from(path.to_string_lossy().to_lowercase());
    for (at, browser) in browsers.iter_mut().enumerate() {
        let (Family::Firefox, Some(data)) = (browser.family, &installed[at].data) else {
            continue;
        };
        let others: Vec<PathBuf> = installed
            .iter()
            .enumerate()
            .filter(|(other, installed)| *other != at && installed.data.as_ref() == Some(data))
            .filter_map(|(_, installed)| installed.program.as_deref().map(lower))
            .collect();
        if others.is_empty() {
            continue;
        }
        let own = installed[at].program.as_deref().map(lower);
        browser.profiles.retain(|profile| {
            let Some(last) = last_program(&data.join(profile.id.as_str())) else {
                return true;
            };
            let last = lower(&last);
            own.as_ref().is_some_and(|own| last.starts_with(own))
                || !others.iter().any(|other| last.starts_with(other))
        });
    }
}

/// Puts the containers of Firefox beside their profiles, where the extension
/// can open them. `answers` says whether this browser can start the program
/// that the extension talks to. An error means that it never can.
pub fn add_containers(
    browsers: &mut [Browser],
    installed: &[Installed],
    answers: &dyn Fn(&Browser) -> Result<bool, String>,
) {
    for (browser, installed) in browsers.iter_mut().zip(installed) {
        let (Family::Firefox, Some(data)) = (browser.family, &installed.data) else {
            continue;
        };
        let read = |profile: &ProfileId| {
            let folder = data.join(profile.as_str());
            let file = contents(&folder.join("containers.json")).unwrap_or_default();
            (browsers::containers(&file), containers::are_open(&folder))
        };
        let has_some = browser
            .profiles
            .iter()
            .any(|profile| !read(&profile.id).0.is_empty());
        let Some(answers) = has_some.then(|| answers(browser)).and_then(Result::ok) else {
            continue;
        };
        let found = std::mem::take(&mut browser.profiles);
        let is_closed = &mut browser.closed_containers;
        browser.profiles = browsers::with_containers(found, |profile| {
            let (all, are_open) = read(profile);
            if all.is_empty() || are_open && answers {
                return all;
            }
            *is_closed = true;
            Vec::new()
        });
    }
}

/// The folder of the Firefox that used a profile last.
fn last_program(profile: &Path) -> Option<PathBuf> {
    let text = contents(&profile.join("compatibility.ini")).ok()?;
    String::from_utf8_lossy(&text)
        .lines()
        .find_map(|line| line.trim().strip_prefix("LastPlatformDir="))
        .map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::feature::Platform;
    use viareto_core::ports::fake::{browser, profile};

    fn fixtures(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    fn known(id: &str) -> &'static Known {
        browsers::known(&id.into(), Path::new(""), Platform::Macos).unwrap()
    }

    fn names(profiles: &Profiles) -> Vec<(&str, &str)> {
        profiles
            .list
            .iter()
            .map(|profile| (profile.id.as_str(), profile.name.as_str()))
            .collect()
    }

    /// Copies the files of a fixture, so that a test may change them.
    fn copy(from: &Path, to: &Path) {
        fs::create_dir_all(to).unwrap();
        for entry in fs::read_dir(from).unwrap().flatten() {
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                copy(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).unwrap();
            }
        }
    }

    #[test]
    fn a_profile_list_of_chromium_156_is_read() {
        let data = fixtures("chromium-156");
        let found = read(known("org.chromium.Chromium"), vec![data.clone().into()]);
        assert_eq!(
            names(&found),
            [
                ("Default", "Your Chromium"),
                ("Profile 1", "Person 1"),
                ("Profile 2", "Person 2"),
            ]
        );
        assert_eq!(found.data, Some(data.into()));
        assert_eq!(found.unknown, None);
    }

    #[test]
    fn a_profile_group_of_firefox_153_is_read_without_a_trace() {
        let folder = tempfile::tempdir().unwrap();
        copy(&fixtures("firefox-153"), folder.path());
        let found = read(
            known("org.mozilla.firefox"),
            vec![folder.path().to_owned().into()],
        );
        // The second name is only in the write-ahead log. The profile
        // `default` was never used.
        assert_eq!(
            names(&found),
            [
                ("3y90du9d.default-esr", "Original profile"),
                ("SCqILIRB.Profile 1", "Work é"),
            ]
        );
        assert!(found.list.iter().all(|profile| profile.picture.is_none()));
        let mut files: Vec<String> = fs::read_dir(folder.path().join(GROUPS))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(files, ["13d360c2.sqlite", "13d360c2.sqlite-wal"]);
    }

    #[test]
    fn a_broken_group_leaves_the_classic_profiles() {
        let folder = tempfile::tempdir().unwrap();
        copy(&fixtures("firefox-153"), folder.path());
        let database = folder.path().join(GROUPS).join("13d360c2.sqlite");
        let read = || {
            read(
                known("org.mozilla.firefox"),
                vec![folder.path().to_owned().into()],
            )
        };
        fs::write(&database, "not a database").unwrap();
        assert_eq!(names(&read()), [("3y90du9d.default-esr", "default-esr")]);
        fs::remove_file(&database).unwrap();
        fs::create_dir_all(folder.path().join("bi18zmrj.default")).unwrap();
        fs::write(folder.path().join("bi18zmrj.default/prefs.js"), "").unwrap();
        assert_eq!(
            names(&read()),
            [
                ("3y90du9d.default-esr", "default-esr"),
                ("bi18zmrj.default", "default"),
            ]
        );
    }

    #[test]
    fn a_picture_of_the_users_is_a_file_of_the_group() {
        let folder = tempfile::tempdir().unwrap();
        copy(&fixtures("firefox-153"), folder.path());
        let groups = folder.path().join(GROUPS);
        let connection = Connection::open(groups.join("13d360c2.sqlite")).unwrap();
        connection
            .execute("UPDATE Profiles SET avatar = 'a0b1' WHERE id = 1", [])
            .unwrap();
        fs::create_dir(groups.join("avatars")).unwrap();
        fs::write(groups.join("avatars/a0b1"), "picture").unwrap();
        // Read while Firefox holds the database open.
        let found = read(
            known("org.mozilla.firefox"),
            vec![folder.path().to_owned().into()],
        );
        assert_eq!(
            found.list[0].picture,
            Some(groups.join("avatars").join("a0b1"))
        );
        assert_eq!(found.list[1].picture, None);
        drop(connection);
    }

    #[test]
    fn the_first_folder_with_a_list_counts() {
        let folder = tempfile::tempdir().unwrap();
        let real = fixtures("chromium-156");
        let chromium = known("org.chromium.Chromium");
        let missing: DataFolder = folder.path().join("missing").into();
        let found = read(chromium, vec![missing.clone(), real.clone().into()]);
        assert_eq!(found.data, Some(real.into()));
        assert_eq!(read(chromium, vec![missing]), Profiles::default());
    }

    #[test]
    fn a_list_that_cannot_be_read_is_unknown_and_not_empty() {
        let folder = tempfile::tempdir().unwrap();
        // A folder in the place of the file fails on every system.
        fs::create_dir(folder.path().join("Local State")).unwrap();
        let found = read(
            known("org.chromium.Chromium"),
            vec![folder.path().to_owned().into()],
        );
        assert!(found.unknown.is_some());
        assert_eq!(found.data, Some(folder.path().to_owned().into()));
    }

    #[cfg(unix)]
    #[test]
    fn a_refusal_of_the_system_is_named() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Local State");
        fs::write(&file, "{}").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read(&file).is_ok() {
            eprintln!("skipped: the system refuses this user nothing");
            return;
        }
        let found = read(
            known("org.chromium.Chromium"),
            vec![folder.path().to_owned().into()],
        );
        assert_eq!(found.unknown, Some(ProfilesUnknown::NotPermitted));
    }

    #[test]
    fn a_profile_stays_with_the_edition_that_used_it_last() {
        let folder = tempfile::tempdir().unwrap();
        let used = |name: &str, program: &str| {
            fs::create_dir(folder.path().join(name)).unwrap();
            fs::write(
                folder.path().join(name).join("compatibility.ini"),
                format!("[Compatibility]\nLastVersion=1\nLastPlatformDir={program}\n"),
            )
            .unwrap();
        };
        used("release", "/Applications/Firefox.app/Contents/Resources");
        used("dev", "/Applications/Firefox Dev.app/Contents/Resources");
        used(
            "gone",
            "/Applications/Firefox Nightly.app/Contents/Resources",
        );
        let edition = |id: &str| {
            let mut browser = browser(id, id, Family::Firefox);
            browser.profiles = ["release", "dev", "gone", "new"]
                .map(|id| profile(id, id))
                .to_vec();
            browser
        };
        let installed = |program: &str, data: &Path| Installed {
            program: Some(program.into()),
            data: Some(data.to_owned()),
        };
        let left = |browser: &Browser| -> Vec<String> {
            browser
                .profiles
                .iter()
                .map(|profile| profile.name.clone())
                .collect()
        };
        let mut listed = [edition("firefox"), edition("dev"), edition("flatpak")];
        separate(
            &mut listed,
            &[
                installed("/Applications/firefox.app", folder.path()),
                installed("/Applications/Firefox Dev.app", folder.path()),
                installed("/usr/bin", Path::new("/elsewhere")),
            ],
        );
        assert_eq!(left(&listed[0]), ["release", "gone", "new"]);
        assert_eq!(left(&listed[1]), ["dev", "gone", "new"]);
        assert_eq!(left(&listed[2]), ["release", "dev", "gone", "new"]);
    }

    #[test]
    fn containers_are_offered_where_the_extension_can_open_them() {
        let folder = tempfile::tempdir().unwrap();
        let put = |name: &str, content: &str| {
            let file = folder.path().join("a").join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, content).unwrap();
        };
        let installed = [Installed {
            program: None,
            data: Some(folder.path().to_owned()),
        }];
        let names = |answers: Result<bool, String>| -> (Vec<String>, bool) {
            let mut firefox = browser("firefox", "Firefox", Family::Firefox);
            firefox.profiles = vec![profile("a", "default")];
            let mut listed = [firefox];
            add_containers(&mut listed, &installed, &|_| answers.clone());
            let [firefox] = listed;
            let names = firefox.profiles.into_iter().map(|it| it.name);
            (names.collect(), firefox.closed_containers)
        };
        let only = |is_closed| (vec!["default".to_owned()], is_closed);
        assert_eq!(names(Ok(true)), only(false));
        put(
            "containers.json",
            r#"{"identities":[{"userContextId":2,"public":true,"color":"orange"}]}"#,
        );
        assert_eq!(names(Ok(true)), only(true));
        let allowed = |permissions: &str| {
            format!(
                r#"{{"{}":{{"permissions":[{permissions}]}}}}"#,
                crate::hosts::FIREFOX
            )
        };
        put(
            "extension-preferences.json",
            &allowed(r#""nativeMessaging""#),
        );
        assert_eq!(names(Ok(true)), only(true));
        put(
            "extension-preferences.json",
            &allowed(r#""cookies","nativeMessaging""#),
        );
        let both = (vec!["default".to_owned(), "Work".to_owned()], false);
        assert_eq!(names(Ok(true)), both);
        // The file for the program is not there yet, or a sandbox is around it.
        assert_eq!(names(Ok(false)), only(true));
        assert_eq!(names(Err("a sandbox".to_owned())), only(false));
        let addon = |active| {
            format!(
                r#"{{"addons":[{{"id":"{}","active":{active}}}]}}"#,
                crate::hosts::FIREFOX
            )
        };
        put("extensions.json", &addon(true));
        assert_eq!(names(Ok(true)), both);
        put("extensions.json", &addon(false));
        assert_eq!(names(Ok(true)), only(true));
    }
}

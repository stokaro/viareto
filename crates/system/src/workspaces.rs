//! The workspaces that the Slack app is signed in to.
//!
//! The app keeps them in `storage/root-state.json` in the folder with its
//! data. Viareto reads the identity, the domain and the name of each one. The
//! file has more, and the folder has the user's session, so nothing else is
//! kept, not even in the text of an error. The field names come from Browsers,
//! see `THIRD_PARTY_NOTICES.md`.

use std::collections::BTreeMap;
use std::fmt;
use std::fs::File;
use std::io::{BufReader, ErrorKind, Read as _};
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use viareto_core::target::{ProfilesUnknown, Workspace, Workspaces};

/// A larger file is not the one that Viareto knows.
const MOST: u64 = 64 << 20;

/// The list of the edition that was used last. The app writes the file when
/// somebody signs in or out.
#[cfg(not(windows))]
pub fn newest(folders: impl Iterator<Item = PathBuf>) -> Workspaces {
    let written = |folder: &PathBuf| {
        let about = folder.join("storage").join("root-state.json").metadata();
        about.and_then(|about| about.modified()).ok()
    };
    let last = folders.max_by_key(written);
    last.map_or(Workspaces::None, |folder| read(&folder, None))
}

/// Only a missing file can mean migration from a previous installation.
/// An empty list, denied access and a damaged file all belong to this one.
pub fn read(folder: &Path, fallback: Option<&Path>) -> Workspaces {
    let file = match File::open(folder.join("storage").join("root-state.json")) {
        Ok(file) => file,
        Err(error) => {
            return match error.kind() {
                ErrorKind::NotFound => fallback.map_or_else(
                    || Workspaces::Known(Vec::new()),
                    |previous| read(previous, None),
                ),
                ErrorKind::PermissionDenied => Workspaces::Unknown(ProfilesUnknown::NotPermitted),
                _ => Workspaces::Unknown(ProfilesUnknown::Unreadable),
            };
        }
    };
    let state: Result<State, _> = serde_json::from_reader(BufReader::new(file.take(MOST)));
    match state {
        Ok(State {
            workspaces: Some(found),
        }) => list(found),
        // The text of the error can have a part of the file.
        _ => Workspaces::Unknown(ProfilesUnknown::Unreadable),
    }
}

fn list(found: BTreeMap<String, Entry>) -> Workspaces {
    let mut all = Vec::new();
    let mut malformed = false;
    for (key, entry) in found {
        if entry.id.0.as_ref() != Some(&key) {
            // The domain cannot safely be assigned to either identity.
            malformed = true;
            continue;
        }
        if key.starts_with('E') {
            continue;
        }
        let Some(domain) = entry.domain.0.filter(|domain| is_domain(domain)) else {
            malformed = true;
            continue;
        };
        if !is_workspace(&key) {
            malformed = true;
            continue;
        }
        all.push(Workspace {
            name: entry.name.0.unwrap_or_else(|| domain.clone()),
            id: key,
            domain,
        });
    }
    // A changed format is not evidence that the user signed out. Keep
    // using valid workspaces when just one entry is damaged.
    if malformed && all.is_empty() {
        return Workspaces::Unknown(ProfilesUnknown::Unreadable);
    }
    all.sort_by_key(|workspace| (workspace.name.to_lowercase(), workspace.id.clone()));
    Workspaces::Known(all)
}

/// An organization has an identity with an E. Its links have another host.
fn is_workspace(id: &str) -> bool {
    id.len() > 1
        && id.starts_with('T')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit())
}

fn is_domain(domain: &str) -> bool {
    !domain.is_empty()
        && domain
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

#[derive(serde::Deserialize)]
struct State {
    workspaces: Option<BTreeMap<String, Entry>>,
}

#[derive(Default, serde::Deserialize)]
#[serde(default)]
struct Entry {
    id: Text,
    domain: Text,
    name: Text,
}

/// A text, or nothing when the file has something else there. One strange
/// workspace does not hide the others.
#[derive(Default)]
struct Text(Option<String>);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Text, D::Error> {
        struct Any;

        impl<'de> Visitor<'de> for Any {
            type Value = Text;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a text")
            }

            fn visit_str<E>(self, text: &str) -> Result<Text, E> {
                Ok(Text(Some(text.to_owned())))
            }

            fn visit_unit<E>(self) -> Result<Text, E> {
                Ok(Text(None))
            }

            fn visit_bool<E>(self, _: bool) -> Result<Text, E> {
                Ok(Text(None))
            }

            fn visit_i64<E>(self, _: i64) -> Result<Text, E> {
                Ok(Text(None))
            }

            fn visit_u64<E>(self, _: u64) -> Result<Text, E> {
                Ok(Text(None))
            }

            fn visit_f64<E>(self, _: f64) -> Result<Text, E> {
                Ok(Text(None))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut all: A) -> Result<Text, A::Error> {
                while all.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Text(None))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut all: A) -> Result<Text, A::Error> {
                while all.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Text(None))
            }
        }

        deserializer.deserialize_any(Any)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn state(content: &str) -> Workspaces {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("storage")).unwrap();
        fs::write(folder.path().join("storage/root-state.json"), content).unwrap();
        read(folder.path(), None)
    }

    /// The form of the file, with made-up values. Everything that is not for
    /// Viareto has a mark.
    const STATE: &str = r#"{
        "settings": { "token": "SECRET-1", "userTheme": "dark" },
        "workspaces": {
            "T09NY5SBT": {
                "domain": "zebra", "id": "T09NY5SBT", "name": "Zebra", "order": 0,
                "icon": { "image_68": "https://icons.example/SECRET-2.png" },
                "token": "SECRET-3"
            },
            "T05ALPT0XU6": {
                "domain": "acme", "id": "T05ALPT0XU6", "name": "Acme Inc.", "order": 1,
                "url": "https://acme.slack.com/?t=SECRET-4"
            },
            "E05ALPT0XU6": { "domain": "acme-org", "id": "E05ALPT0XU6", "name": "All of Acme" },
            "T1": { "domain": 7, "id": "T1", "name": "No domain" },
            "T2": { "domain": "two", "id": "T2", "name": ["SECRET-5"] },
            "T3": { "domain": "../three", "id": "T3", "name": "Strange" }
        },
        "teams": { "T09NY5SBT": { "email": "SECRET-6" } }
    }"#;

    #[test]
    fn the_workspaces_are_read_and_nothing_else() {
        let found = state(STATE);
        let of = |id: &str, domain: &str, name: &str| Workspace {
            id: id.to_owned(),
            domain: domain.to_owned(),
            name: name.to_owned(),
        };
        let expected = [
            of("T05ALPT0XU6", "acme", "Acme Inc."),
            of("T2", "two", "two"),
            of("T09NY5SBT", "zebra", "Zebra"),
        ];
        assert_eq!(found.all(), expected);
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn contradictory_entries_cannot_assign_a_domain_to_another_workspace() {
        let found = state(
            r#"{"workspaces":{
            "T1":{"domain":"acme","id":"T2","name":"SECRET-1"},
            "T2":{"domain":"other","id":"T2","name":"Other"},
            "T":{"domain":"broken","id":"T","name":"SECRET-2"}
        }}"#,
        );
        assert_eq!(
            found,
            Workspaces::Known(vec![Workspace {
                id: "T2".into(),
                domain: "other".into(),
                name: "Other".into(),
            }])
        );
        assert!(!format!("{found:?}").contains("SECRET"));
    }

    #[test]
    fn a_changed_workspace_entry_is_not_a_sign_out() {
        for content in [
            r#"{"workspaces":{"T1":{"domain":"acme","team_id":"T1","extra":"SECRET"}}}"#,
            r#"{"workspaces":{"T1":{"domain":"acme","id":"T2"}}}"#,
            r#"{"workspaces":{"T1":{"domain":true,"id":"T1"}}}"#,
            r#"{"workspaces":{"T":{"domain":"acme","id":"T"}}}"#,
        ] {
            let found = state(content);
            assert_eq!(found, Workspaces::Unknown(ProfilesUnknown::Unreadable));
            assert!(!format!("{found:?}").contains("SECRET"));
        }
        // A recognized organization is not an ordinary workspace.
        assert_eq!(
            state(r#"{"workspaces":{"E1":{"id":"E1","domain":"acme"}}}"#),
            Workspaces::Known(Vec::new()),
        );
    }

    #[test]
    fn a_file_that_has_changed_is_unknown_and_none_is_empty() {
        let unreadable = Workspaces::Unknown(ProfilesUnknown::Unreadable);
        for content in [
            "",
            "SECRET",
            r#"{"workspaces":"#,
            r#"{"teams":{}}"#,
            r#"{"workspaces":null}"#,
            r#"{"workspaces":["SECRET"]}"#,
            r#"{"workspaces":{"T1":"SECRET"}}"#,
        ] {
            let found = state(content);
            assert_eq!(found, unreadable, "{content}");
        }
        assert_eq!(state(r#"{"workspaces":{}}"#), Workspaces::Known(Vec::new()));
        // Nobody has signed in yet.
        let folder = tempfile::tempdir().unwrap();
        assert_eq!(read(folder.path(), None), Workspaces::Known(Vec::new()));
    }

    #[cfg(unix)]
    #[test]
    fn a_file_that_the_system_keeps_is_not_an_empty_one() {
        use std::os::unix::fs::PermissionsExt as _;
        let folder = tempfile::tempdir().unwrap();
        let storage = folder.path().join("storage");
        fs::create_dir(&storage).unwrap();
        fs::write(storage.join("root-state.json"), STATE).unwrap();
        fs::set_permissions(&storage, fs::Permissions::from_mode(0o000)).unwrap();
        let found = read(folder.path(), None);
        fs::set_permissions(&storage, fs::Permissions::from_mode(0o700)).unwrap();
        // The administrator reads everything.
        let is_kept = found == Workspaces::Unknown(ProfilesUnknown::NotPermitted);
        assert!(is_kept || !found.all().is_empty());
    }
}

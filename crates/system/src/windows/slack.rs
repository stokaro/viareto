//! Read the workspace list of the handler Windows selected for slack:.
//! The last writer of a state file may be a different installation.

use std::path::Path;

use viareto_core::target::{ProfilesUnknown, Workspaces};

use crate::workspaces;

// Slack names both families and the migration from the classic installer
// to the deployment MSIX. See docs/reference/platforms.md.
const STORE: &str = "91750D7E.Slack_8she8kybcnzg4";
const DEPLOYMENT: &str = "com.tinyspeck.slackdesktop_8yrtsj140pw4g";

pub(super) fn listed(
    app_id: Option<&str>,
    program: &Path,
    roaming: Option<&Path>,
    local: Option<&Path>,
) -> Workspaces {
    let unknown = Workspaces::Unknown(ProfilesUnknown::Unreadable);
    let classic = roaming.map(|root| root.join("Slack"));
    if let Some((family, app)) = app_id.and_then(|id| id.split_once('!')) {
        let Some(local) = local else { return unknown };
        if app.is_empty() || app.contains('!') {
            return unknown;
        }
        let (package, fallback) = if family.eq_ignore_ascii_case(STORE) {
            (STORE, None)
        } else if family.eq_ignore_ascii_case(DEPLOYMENT) {
            (DEPLOYMENT, classic.as_deref())
        } else {
            return unknown;
        };
        let folder = local
            .join("Packages")
            .join(package)
            .join("LocalCache/Roaming/Slack");
        return workspaces::read(&folder, fallback);
    }

    // A package can lack both an executable and a usable app ID. Never
    // substitute the roaming list for an unidentified packaged handler.
    let is_slack = program
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("slack.exe"));
    let packaged = program
        .iter()
        .any(|part| part.eq_ignore_ascii_case("WindowsApps"));
    match classic {
        Some(folder) if is_slack && !packaged => workspaces::read(&folder, None),
        _ => unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, UNIX_EPOCH};

    const UNRELATED: &str = "OtherSlackTools_example";

    fn package(home: &Path, family: &str) -> PathBuf {
        home.join("Packages")
            .join(family)
            .join("LocalCache/Roaming")
    }

    fn state(parent: &Path, text: &str) -> PathBuf {
        let folder = parent.join("Slack/storage");
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("root-state.json");
        fs::write(&file, text).unwrap();
        file
    }

    fn signed_in(parent: &Path, id: &str, time: u64) {
        let entry = serde_json::json!({"workspaces": {id: {"domain":"acme","id":id}}});
        let file = state(parent, &entry.to_string());
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + time))
            .unwrap();
    }

    fn installed(home: &Path, family: &str) -> Workspaces {
        listed(
            Some(&format!("{family}!App")),
            Path::new(""),
            Some(home),
            Some(home),
        )
    }

    #[test]
    fn the_registered_handler_matters_more_than_the_newest_file() {
        let data = tempfile::tempdir().unwrap();
        let home = data.path();
        signed_in(&package(home, STORE), "TSTORE", 1);
        signed_in(&package(home, DEPLOYMENT), "TMSIX", 2);
        signed_in(home, "TDIRECT", 3);
        signed_in(&package(home, UNRELATED), "TOTHER", 4);

        let direct = listed(None, Path::new("app/Slack.exe"), Some(home), Some(home));
        assert_eq!(direct.all()[0].id, "TDIRECT");
        assert_eq!(installed(home, &STORE.to_lowercase()).all()[0].id, "TSTORE");
        assert_eq!(installed(home, DEPLOYMENT).all()[0].id, "TMSIX");
        let unknown = Workspaces::Unknown(ProfilesUnknown::Unreadable);
        assert_eq!(installed(home, UNRELATED), unknown);
        for program in ["", "other.exe", "WindowsApps/Unknown/Slack.exe"] {
            assert_eq!(
                listed(None, Path::new(program), Some(home), Some(home)),
                unknown
            );
        }
        let app = format!("{STORE}!App");
        assert_eq!(
            listed(Some(&app), Path::new("Slack.exe"), Some(home), None),
            unknown
        );
        assert_eq!(
            listed(None, Path::new("Slack.exe"), None, Some(home)),
            unknown
        );
    }

    #[test]
    fn only_a_missing_deployment_file_can_use_the_previous_installer() {
        let data = tempfile::tempdir().unwrap();
        let home = data.path();
        signed_in(home, "TPREVIOUS", 1);
        let empty = Workspaces::Known(Vec::new());
        assert_eq!(installed(home, STORE), empty);
        assert_eq!(installed(home, DEPLOYMENT).all()[0].id, "TPREVIOUS");

        let package = package(home, DEPLOYMENT);
        state(&package, r#"{"workspaces":{}}"#);
        assert_eq!(installed(home, DEPLOYMENT), empty);
        let file = state(&package, "not a workspace list");
        assert_eq!(
            installed(home, DEPLOYMENT),
            Workspaces::Unknown(ProfilesUnknown::Unreadable)
        );

        // A directory in place of the file cannot be opened for reading
        // on Windows. The previous list must stay out of use either way.
        fs::remove_file(&file).unwrap();
        fs::create_dir(&file).unwrap();
        assert!(matches!(
            installed(home, DEPLOYMENT),
            Workspaces::Unknown(_)
        ));
    }
}

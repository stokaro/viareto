//! What Viareto takes away itself before the installer for Windows removes
//! its files. The installer knows the files and the registration, but neither
//! the entry for the start at login nor the settings, which only the user can
//! give up.

use std::process::ExitCode;
use std::time::Duration;

use viareto_core::ports::{AtLogin, Availability, PortError, Startup as _, Store as _};
use viareto_platform_windows as shell;
use viareto_system::LoginItem;
use viareto_system::store::FileStore;
use viareto_ui_model::{Alert, Button, ButtonRole, Tone};

use crate::{program, report};

/// How long the running application may take to end.
const LIMIT: Duration = Duration::from_secs(10);
const STAYS: &str = "the running Viareto does not end";
const DELETE: &str = "delete";
const KEEP: &str = "keep";

fn question() -> Alert {
    Alert {
        title: "Delete your settings too?".to_owned(),
        text: "Viareto is being removed. Your settings, rules and history can stay for a later \
               installation."
            .to_owned(),
        tone: Tone::Plain,
        buttons: vec![
            Button::new(KEEP, "Keep Settings").role(ButtonRole::Default),
            Button::new(DELETE, "Delete Everything").role(ButtonRole::Destructive),
        ],
    }
}

fn not_at_login() -> Result<(), PortError> {
    let item = LoginItem::new(program().to_owned());
    // An entry of another copy of Viareto stays.
    if item.at_login()? != Availability::Available(AtLogin::Off) {
        item.start_at_login(false)?;
    }
    Ok(())
}

/// Ends the running application for a new version.
pub fn make_room() -> ExitCode {
    if shell::end_running(program(), LIMIT) {
        return ExitCode::SUCCESS;
    }
    report(&[STAYS.to_owned()]);
    ExitCode::FAILURE
}

/// `settings` is what happens with them: `keep`, `delete` or `ask`.
pub fn leave(settings: &str) -> ExitCode {
    let mut problems = Vec::new();
    // It would write its files once more while it ends.
    if !shell::end_running(program(), LIMIT) {
        problems.push(STAYS.to_owned());
    }
    if let Err(error) = not_at_login() {
        problems.push(error.to_string());
    }
    let is_unwanted = match settings {
        "ask" => shell::ask(&question()).is_some_and(|key| key.as_str() == DELETE),
        answer => answer == DELETE,
    };
    if is_unwanted && let Err(error) = FileStore::standard().and_then(|store| store.remove_all()) {
        problems.push(error.to_string());
    }
    report(&problems);
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

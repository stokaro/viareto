//! What Viareto takes away itself before the installer for Windows removes
//! its files. The installer knows the files and the registration, but neither
//! the entry for the start at login nor the settings, which only the user can
//! give up.

use std::process::ExitCode;
use std::time::Duration;

use viareto_core::memory::Memory;
use viareto_core::ports::{
    AtLogin, Availability, Catalog as _, PageHosts as _, PortError, Registration as _,
    Startup as _, Store as _,
};
use viareto_core::role;
use viareto_core::say;
use viareto_core::settings::SettingsFile;
use viareto_platform_windows as shell;
use viareto_system::store::FileStore;
use viareto_system::{Hosts, LoginItem, Registrar, System};
use viareto_ui_model::{Alert, Button, ButtonRole, Tone};

use crate::{program, report};

/// How long the running application may take to end.
const LIMIT: Duration = Duration::from_secs(10);
const DELETE: &str = "delete";
const KEEP: &str = "keep";

fn question(links: &str) -> Alert {
    Alert {
        title: say!("leave-title"),
        text: [say!("leave-going").as_str(), links, &say!("leave-keep")]
            .into_iter()
            .filter(|sentence| !sentence.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
        tone: Tone::Plain,
        buttons: vec![
            Button::new(KEEP, say!("leave-settings")).role(ButtonRole::Default),
            Button::new(DELETE, say!("delete-everything")).role(ButtonRole::Destructive),
        ],
    }
}

/// What happens to the links that Viareto gets until now. Only the user can
/// choose another browser on Windows, so the old one gets a name here.
fn links() -> Result<String, PortError> {
    let registrar = Registrar::new(program().to_owned());
    let has_links = match registrar.status()? {
        Availability::Available(now) => now.has_http() || now.has_https(),
        Availability::Unavailable(_) => false,
    };
    if !has_links {
        return Ok(String::new());
    }
    let browsers = System::default().browsers()?;
    let roles = Memory::read(&FileStore::standard()?).roles;
    let (file, _) = SettingsFile::open(FileStore::standard()?);
    let primary = file.settings().primary.as_ref();
    let names = role::names(&roles.successors(primary, &browsers), &browsers);
    Ok(match names.as_slice() {
        [] => say!("leave-windows"),
        names => say!(
            "leave-windows-before",
            browsers = names.join(&say!("list-and"))
        ),
    })
}

/// Without this a later installation would take the removal for a loss.
fn give_up() -> Result<(), PortError> {
    let store = FileStore::standard()?;
    let mut memory = Memory::read(&store);
    let old = memory.roles.clone();
    memory.roles.give_up();
    if memory.roles == old {
        return Ok(());
    }
    memory.write(&store)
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
    report(&[say!("start-stays")]);
    ExitCode::FAILURE
}

/// `settings` is what happens with them: `keep`, `delete` or `ask`.
pub fn leave(settings: &str) -> ExitCode {
    let mut problems = Vec::new();
    // It would write its files once more while it ends.
    if !shell::end_running(program(), LIMIT) {
        problems.push(say!("start-stays"));
    }
    if let Err(error) = not_at_login() {
        problems.push(error.to_string());
    }
    // No browser may start a program that is gone.
    if let Err(error) = Hosts::new(program()).remove() {
        problems.push(error.to_string());
    }
    let is_unwanted = match settings {
        "ask" => {
            let question = question(&links().unwrap_or_default());
            shell::ask(&question).is_some_and(|key| key.as_str() == DELETE)
        }
        answer => answer == DELETE,
    };
    let result = if is_unwanted {
        let files = FileStore::standard().and_then(|store| store.remove_all());
        files.map(|_| ())
    } else {
        give_up()
    };
    if let Err(error) = result {
        problems.push(error.to_string());
    }
    report(&problems);
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

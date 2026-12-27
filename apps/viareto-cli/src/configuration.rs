//! `settings`: export, import and deletion of what Viareto stores, and how
//! the other commands read and change it.

use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal as _, Write as _};

use serde_json::json;
use viareto_core::ports::{PageHosts as _, PortError, Record, Store as _};
use viareto_core::settings::{self, FileState, Settings, SettingsFile};
use viareto_system::Hosts;
use viareto_system::handover;
use viareto_system::store::FileStore;

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, pretty};

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Failed(error.to_string())
}

pub fn store() -> Result<FileStore, Failure> {
    FileStore::standard().map_err(failed)
}

/// The settings of the desktop application, for a command that only looks. A
/// file with a mistake is reported and stays as it is.
pub fn read() -> Result<Settings, Failure> {
    let store = store()?;
    let content = store
        .read(Record::Settings)
        .map_err(|error: PortError| failed(error))?;
    let Some(content) = content else {
        return Ok(Settings::default());
    };
    let loaded = settings::read(&content);
    let path = store.path(Record::Settings);
    match loaded.state {
        FileState::Newer { version } => eprintln!(
            "viareto-cli: {} is from a newer version of Viareto (format {version}); parts of it may be missing here",
            path.display()
        ),
        FileState::Damaged { problems } => {
            for problem in problems {
                eprintln!("viareto-cli: {}: {problem}", path.display());
            }
        }
        FileState::Missing | FileState::Current | FileState::Migrated { .. } => {}
    }
    Ok(loaded.settings)
}

/// Changes the settings and tells the running application, which shows the
/// change at once.
pub fn change(work: impl FnOnce(&mut Settings)) -> Result<(), Failure> {
    let (mut file, message) = SettingsFile::open(store()?);
    if let Some(message) = message {
        eprintln!("viareto-cli: {message}");
    }
    file.update(work).map_err(failed)?;
    announce();
    Ok(())
}

fn announce() {
    // Without the folder there is no running application either.
    if let Ok(folder) = handover::folder() {
        handover::announce_settings(&folder);
    }
}

pub fn export(arguments: &Parsed) -> Outcome {
    let content = settings::export(&read()?, viareto_system::host());
    print_or_write(arguments, content, "The settings are")
}

/// Prints a document, or writes it to the file of `--to`.
pub fn print_or_write(arguments: &Parsed, content: Vec<u8>, what: &str) -> Outcome {
    let text = String::from_utf8(content).map_err(failed)?;
    let Some(path) = arguments.value("--to") else {
        return Ok(text.trim_end().to_owned());
    };
    let mut options = OpenOptions::new();
    options.write(true);
    if arguments.has("--force") {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    options
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(|error| match error.kind() {
            io::ErrorKind::AlreadyExists => {
                failed(format!("{path} exists; add --force to replace it"))
            }
            _ => failed(format!("{path}: {error}")),
        })?;
    Ok(if arguments.has("--json") {
        pretty(&json!({ "schema_version": SCHEMA_VERSION, "file": path }))
    } else {
        format!("{what} in {path}.")
    })
}

pub fn import(arguments: &Parsed) -> Outcome {
    let path = &arguments.operands[0];
    let content = fs::read(path).map_err(|error| failed(format!("{path}: {error}")))?;
    let loaded = settings::read(&content);
    match loaded.state {
        FileState::Newer { version } => {
            return Err(failed(format!(
                "{path} has format {version} and needs a newer Viareto; nothing was changed"
            )));
        }
        // Half of a file is not what the user asked for.
        FileState::Damaged { problems } => {
            return Err(failed(format!(
                "{path} cannot be read, and nothing was changed: {}",
                problems.join("; ")
            )));
        }
        FileState::Missing | FileState::Current | FileState::Migrated { .. } => {}
    }
    let mut imported = loaded.settings;
    let automations = imported.distrust();
    let rules = imported.rules.len();
    change(|settings| *settings = imported)?;

    let origin = settings::exported_from(&content);
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "rules": rules,
            "automations_to_confirm": automations,
            "platform": origin.map(|origin| origin.key()),
        })));
    }
    let mut text = format!("The settings were replaced. They have {rules} rules.");
    let host = viareto_system::host();
    if let Some(origin) = origin.filter(|origin| Some(*origin) != host) {
        text.push_str(&format!(
            "\nThe file comes from {}. Browsers and apps have other identities there: a rule whose \
             destination is not found here is kept, and its links open in the primary browser.",
            origin.name()
        ));
    }
    if automations > 0 {
        text.push_str(&format!(
            "\nAutomations and launch arguments to confirm before they count: {automations}."
        ));
    }
    Ok(text)
}

pub fn reset(arguments: &Parsed) -> Outcome {
    let store = store()?;
    if !arguments.has("--yes") {
        if !io::stdin().is_terminal() {
            return Err(Failure::Usage(
                "settings reset deletes files and needs --yes when nobody can answer".to_owned(),
            ));
        }
        eprint!(
            "This deletes all settings, rules and history in {}. Type yes to go on: ",
            store
                .path(Record::Settings)
                .parent()
                .unwrap_or_else(|| std::path::Path::new("."))
                .display()
        );
        let mut answer = String::new();
        io::stdin().read_line(&mut answer).map_err(failed)?;
        if answer.trim() != "yes" {
            return Err(failed("nothing was deleted"));
        }
    }
    let mut removed = store.remove_all().map_err(failed)?;
    let program = std::env::current_exe().map_err(failed)?;
    removed.extend(Hosts::new(&program).remove().map_err(failed)?);
    announce();
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "deleted": removed,
        })));
    }
    Ok(if removed.is_empty() {
        "There was nothing to delete.".to_owned()
    } else {
        format!("Deleted:\n{}", removed.join("\n"))
    })
}

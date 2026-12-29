//! `settings`: export, import and deletion of what Viareto stores, and how
//! the other commands read and change it.

use std::fs::{self, OpenOptions};
use std::io::{self, IsTerminal as _, Write as _};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, SystemTime};

use serde_json::json;
use viareto_core::managed::{self, Managed, Permission};
use viareto_core::ports::{PageHosts as _, Record, Store as _};
use viareto_core::settings::{self, FileState, Settings, SettingsFile};
use viareto_core::sync::{self, Folder, Found, Start};
use viareto_system::Hosts;
use viareto_system::handover;
use viareto_system::store::{FileStore, Shared};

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
    let own = read_own()?;
    match managed::read(&store()?) {
        Ok(Some(managed)) => Ok(managed.over(&own)),
        Ok(None) => Ok(own),
        Err(why) => {
            eprintln!("viareto-cli: what your organization has set does not count: {why}");
            Ok(own)
        }
    }
}

/// The settings of the user alone, without those of an organization.
pub fn read_own() -> Result<Settings, Failure> {
    let store = store()?;
    let (known, shared) = settings::load_own(&store).map_err(failed)?;
    let own = store.clone();
    let there = move || sync::peek(&own, &Shared, SystemTime::now());
    let shared = match shared.map(|folder| (in_time(there), folder)) {
        None => None,
        Some((Some(found), _)) => found.map_err(failed)?,
        Some((None, folder)) => {
            let trouble = Some(NO_ANSWER.to_owned());
            Some((known.clone(), Folder { trouble, ..folder }))
        }
    };
    let (loaded, path) = match shared {
        Some((loaded, folder)) => {
            if let Some(why) = folder.trouble {
                eprintln!("viareto-cli: the last known settings are used: {why}");
            }
            (loaded, folder.path.join(sync::FILE_NAME))
        }
        None => (known, store.path(Record::Settings)),
    };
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
    let store = store()?;
    // The change is about what the other computers have by now.
    exchange(&store);
    let (mut file, message) = SettingsFile::open(store);
    if let Some(message) = message {
        eprintln!("viareto-cli: {message}");
    }
    file.update(work).map_err(failed)?;
    exchange(file.store());
    announce();
    Ok(())
}

/// Brings the folder with the settings up to date, if there is one. Without it
/// the change waits on this computer.
fn exchange(store: &FileStore) {
    let is_allowed = |managed: &Managed| managed.allows(Permission::SettingsFolder);
    if matches!(managed::read(store), Ok(Some(managed)) if !is_allowed(&managed)) {
        return;
    }
    let store = store.clone();
    match in_time(move || sync::exchange(&store, &Shared, SystemTime::now())) {
        None => eprintln!("viareto-cli: {NO_ANSWER}. The change waits on this computer."),
        Some(Ok(exchanged)) => {
            let conflicts = exchanged.conflicts.iter().map(ToString::to_string);
            for line in conflicts.chain(exchanged.trouble) {
                eprintln!("viareto-cli: {line}");
            }
        }
        Some(Err(error)) => eprintln!("viareto-cli: {error}"),
    }
}

const NO_ANSWER: &str = "the folder with the settings does not answer";

/// Does something with the folder, which can be on a network. A folder that
/// does not answer is left alone after a while, and every file in it is
/// replaced in one step, so nothing is half done when the program ends.
fn in_time<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(work()));
    receiver.recv_timeout(Duration::from_secs(5)).ok()
}

fn announce() {
    // Without the folder there is no running application either.
    if let Ok(folder) = handover::folder() {
        handover::announce_settings(&folder);
    }
}

pub fn export(arguments: &Parsed) -> Outcome {
    let content = settings::export(&read_own()?, viareto_system::host());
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
    change(|settings| {
        // What the organization has set is no part of what is replaced.
        *settings = match settings.managed.take() {
            Some(managed) => managed.over(&imported),
            None => imported,
        };
    })?;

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

/// `settings folder`: where the settings are, and another place for them.
pub fn folder(arguments: &Parsed) -> Outcome {
    let store = store()?;
    let [take, add, off] = ["--take", "--add", "--off"].map(|name| arguments.has(name));
    let mut kept = None;
    match (arguments.operands.as_slice(), off) {
        ([], false) if !take && !add => {}
        ([], true) if !take && !add => {
            sync::end(&store).map_err(failed)?;
            announce();
        }
        ([folder], false) if !(take && add) => {
            if let Ok(Some(managed)) = managed::read(&store)
                && !managed.allows(Permission::SettingsFolder)
            {
                let by = managed.organization();
                return Err(failed(format!("{by} does not allow settings in a folder")));
            }
            let folder = std::path::absolute(folder).map_err(failed)?;
            let found = sync::look(&Shared, &folder).map_err(failed)?;
            let start = match (found, take, add) {
                (Found::Nothing, _, _) => Start::Create,
                (_, true, _) => Start::Take,
                (_, _, true) => Start::TakeAndAdd,
                (Found::Settings { rules }, false, false) => {
                    return Err(failed(format!(
                        "{} has settings with {rules} rules already; add --take to use them in \
                         place of yours, or --add to put your rules behind them",
                        folder.display()
                    )));
                }
            };
            let system = viareto_system::host().ok_or_else(|| failed("this system is unknown"))?;
            let now = SystemTime::now();
            kept = sync::begin(&store, &Shared, &folder, system, start, now).map_err(failed)?;
            announce();
        }
        _ => {
            return Err(Failure::Usage(
                "settings folder takes a folder, with --take or --add when it has settings, or \
                 --off alone"
                    .to_owned(),
            ));
        }
    }
    let local = sync::local(&store).map_err(failed)?;
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "folder": local.as_ref().map(|local| &local.folder.path),
            "problem": local.as_ref().and_then(|local| local.folder.trouble.as_ref()),
            "kept": kept,
        })));
    }
    let Some(local) = local else {
        return Ok("The settings are on this computer only.".to_owned());
    };
    let mut text = format!("The settings are in {}.", local.folder.path.display());
    if let Some(kept) = kept {
        text.push_str(&format!(" The old ones are kept as {kept}."));
    }
    if let Some(trouble) = local.folder.trouble {
        text.push_str(&format!(
            "\nThey cannot be used at the moment, and the last known ones count: {trouble}."
        ));
    }
    Ok(text)
}

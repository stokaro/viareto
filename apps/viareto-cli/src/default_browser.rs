//! `default-browser`: whether Viareto opens the links of this system, and how
//! that changes.

use std::path::PathBuf;

use serde_json::json;
use viareto_core::memory::Memory;
use viareto_core::ports::{
    Availability, Catalog as _, DefaultBrowser, NextStep, Registration as _,
};
use viareto_core::settings::SettingsFile;
use viareto_core::target::{AppId, Target};
use viareto_system::{Registrar, System};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, pretty};

fn failed(error: impl std::fmt::Display) -> Failure {
    Failure::Failed(error.to_string())
}

/// The desktop program, which is installed beside this one.
pub fn program() -> Result<PathBuf, Failure> {
    let own = std::env::current_exe().map_err(failed)?;
    Ok(own.with_file_name(format!("viareto{}", std::env::consts::EXE_SUFFIX)))
}

fn status(registrar: &Registrar) -> Result<DefaultBrowser, Failure> {
    match registrar.status().map_err(failed)? {
        Availability::Available(status) => Ok(status),
        Availability::Unavailable(why) => Err(failed(why)),
    }
}

pub fn show(arguments: &Parsed) -> Outcome {
    let status = status(&Registrar::new(program()?))?;
    let before = Memory::read(&configuration::store()?)
        .browser_before
        .filter(|_| status.is_viareto());
    let name = |id: &AppId| {
        let app = System::default().app(id);
        app.map_or_else(|| id.to_string(), |app| app.name)
    };
    let current = status.current.as_ref().map(name);
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "is_viareto": status.is_viareto(),
            "http": status.http,
            "https": status.https,
            "current": status.current,
            "name": current,
            "before": before,
        })));
    }
    Ok(match (status.is_viareto(), current) {
        (true, _) => match before.as_ref().map(name) {
            Some(before) => format!("Viareto is the default browser. Before, it was {before}."),
            None => "Viareto is the default browser.".to_owned(),
        },
        (false, Some(name)) => format!("{name} is the default browser."),
        (false, None) => "The system names no default browser.".to_owned(),
    })
}

pub fn set(arguments: &Parsed) -> Outcome {
    let registrar = Registrar::new(program()?);
    let before = status(&registrar)?;
    let store = configuration::store()?;
    let mut memory = Memory::read(&store);
    memory.see_default(before.current.as_ref());
    // Without it only the way back is less exact.
    let _ = memory.write(&store);
    // Without this, links without a rule would open in the first browser of
    // the list and not in the one the user had.
    if !before.is_viareto()
        && let Some(previous) = before.current.filter(is_browser)
    {
        let (file, _) = SettingsFile::open(store);
        if file.settings().primary.is_none() {
            configuration::change(|settings| settings.primary = Some(Target::browser(previous)))?;
        }
    }
    let next = registrar.request().map_err(failed)?;
    if arguments.has("--json") {
        let (next, command) = match next {
            NextStep::Done => ("done", None),
            NextStep::Consent => ("consent", None),
            NextStep::Settings => ("settings", None),
            NextStep::Command(command) => ("command", Some(command)),
        };
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "next": next,
            "command": command,
        })));
    }
    Ok(match next {
        NextStep::Done => "Viareto is the default browser.".to_owned(),
        NextStep::Consent => "Confirm the question of the system.".to_owned(),
        NextStep::Settings => {
            "Viareto is registered. Choose it on the page of Settings that has opened.".to_owned()
        }
        NextStep::Command(command) => format!("Run this command to finish:\n{command}"),
    })
}

fn is_browser(id: &AppId) -> bool {
    System::default()
        .browsers()
        .is_ok_and(|browsers| browsers.iter().any(|browser| browser.id == *id))
}

pub fn remove(arguments: &Parsed) -> Outcome {
    // The browser from before, or the primary one when that is gone.
    let before = Memory::read(&configuration::store()?).browser_before;
    let primary = configuration::read()?.primary;
    let successor = before
        .into_iter()
        .chain(primary.and_then(|primary| primary.app_id().cloned()))
        .find(is_browser);
    Registrar::new(program()?)
        .remove(successor.as_ref())
        .map_err(failed)?;
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "registered": false,
        })));
    }
    Ok("Viareto is no longer registered as a browser.".to_owned())
}

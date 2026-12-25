//! `default-browser`: whether Viareto opens the links of this system, and how
//! that changes.

use std::path::PathBuf;

use serde_json::json;
use viareto_core::memory::Memory;
use viareto_core::ports::{
    Availability, Catalog as _, DefaultBrowser, NextStep, Registration as _,
};
use viareto_core::role;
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
    let roles = Memory::read(&configuration::store()?).roles;
    let before = roles.before().filter(|_| status.is_viareto());
    let name = |id: &AppId| {
        let app = System::default().app(id);
        app.map_or_else(|| id.to_string(), |app| app.name)
    };
    let current = status.https.as_ref().or(status.http.as_ref());
    let current_name = current.map(name);
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "is_viareto": status.is_viareto(),
            "http": status.has_http(),
            "https": status.has_https(),
            "current": current,
            "name": current_name,
            "holders": { "http": status.http, "https": status.https },
            "before": before,
        })));
    }
    Ok(match role::others(&status, &System::default()) {
        Some(others) => others,
        None => match before.map(name) {
            Some(before) => format!("Viareto is the default browser. Before, it was {before}."),
            None => "Viareto is the default browser.".to_owned(),
        },
    })
}

pub fn set(arguments: &Parsed) -> Outcome {
    let registrar = Registrar::new(program()?);
    let before = status(&registrar)?;
    let store = configuration::store()?;
    let mut memory = Memory::read(&store);
    memory.roles.see(&before);
    // Without it only the way back is less exact.
    let _ = memory.write(&store);
    // Without this, links without a rule would open in the first browser of
    // the list and not in the one the user had.
    if !before.is_viareto()
        && let Some(previous) = before.https.or(before.http).filter(is_browser)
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
    let store = configuration::store()?;
    let mut memory = Memory::read(&store);
    let primary = configuration::read()?.primary;
    let browsers = System::default().browsers().unwrap_or_default();
    let successors = memory.roles.successors(primary.as_ref(), &browsers);
    Registrar::new(program()?)
        .remove(&successors)
        .map_err(failed)?;
    // Or the application would take it for a loss.
    memory.roles.give_up();
    let _ = memory.write(&store);
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "registered": false,
            "before": { "http": successors.http, "https": successors.https },
        })));
    }
    let names = role::names(&successors, &browsers).join(" and ");
    let then = match (cfg!(windows), names.is_empty()) {
        (false, true) => String::new(),
        (false, false) => format!(" The links go to {names}."),
        (true, true) => " Windows asks at the next link which browser to use.".to_owned(),
        (true, false) => format!(
            " Windows asks at the next link which browser to use. Before Viareto it was {names}."
        ),
    };
    Ok(format!(
        "Viareto is no longer registered as a browser.{then}"
    ))
}

//! `mode`: the mode in force and the switch to another one.

use std::time::SystemTime;

use serde_json::{Value, json};
use viareto_core::modes::{self, Current, Why, millis};
use viareto_core::ports::Zone;
use viareto_core::settings::Settings;
use viareto_system::System;

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, pretty};

/// The identity of the mode with this name or identity.
pub fn find(settings: &Settings, name: &str) -> Result<String, Failure> {
    let found = settings.find_mode(name).map(str::to_owned);
    found.ok_or_else(|| {
        let names: Vec<&str> = settings.mode_names().map(|(_, name)| name).collect();
        let names = names.join(", ");
        Failure::NotFound(format!("there is no mode {name}; the modes are: {names}"))
    })
}

/// Switches the settings of a dry run to the mode of `--mode`.
pub fn act_as(arguments: &Parsed, settings: &mut Settings, zone: &dyn Zone) -> Result<(), Failure> {
    if let Some(name) = arguments.value("--mode") {
        let id = find(settings, name)?;
        settings.switch_mode(&id, SystemTime::now(), zone);
    }
    Ok(())
}

/// The time of a moment that comes, with the day unless it is within the next
/// 24 hours.
pub fn moment(at: SystemTime, now: SystemTime, zone: &dyn Zone) -> String {
    const DAY: u64 = 24 * 60 * 60;
    let (day, time) = modes::shown(at, zone);
    match at.duration_since(now) {
        Ok(left) if left.as_secs() >= DAY => format!("{} {time}", day.name()),
        _ => time.to_string(),
    }
}

/// The mode, and why and how long it is in force.
pub fn sentence(mode: &Current, now: SystemTime, zone: &dyn Zone) -> String {
    let until = mode.until.map(|until| moment(until, now, zone));
    let more = match (mode.why, until) {
        (Why::Nothing, _) => String::new(),
        (Why::Focus, _) => ", until the focus ends".to_owned(),
        (Why::Chosen, None) => ", because you switched to it".to_owned(),
        (Why::Chosen, Some(until)) => {
            format!(", because you switched to it, until the schedule changes it at {until}")
        }
        (Why::Schedule, None) => ", by the schedule".to_owned(),
        (Why::Schedule, Some(until)) => format!(", by the schedule, until {until}"),
    };
    format!("The mode is {}{more}.", mode.name)
}

/// The mode in force as a record.
pub fn entry(mode: &Current) -> Value {
    json!({
        "id": mode.id,
        "name": mode.name,
        "because": mode.why,
        "until": mode.until.map(millis),
    })
}

pub fn show(arguments: &Parsed) -> Outcome {
    let settings = configuration::read()?;
    let (now, zone) = (SystemTime::now(), System::default());
    let mode = settings.current_mode(now, &zone);
    Ok(if arguments.has("--json") {
        pretty(&json!({ "schema_version": SCHEMA_VERSION, "mode": entry(&mode) }))
    } else {
        sentence(&mode, now, &zone)
    })
}

pub fn list(arguments: &Parsed) -> Outcome {
    let settings = configuration::read()?;
    let current = settings.current_mode(SystemTime::now(), &System::default());
    if arguments.has("--json") {
        let records = settings.mode_names().map(|(id, name)| {
            let own = settings.mode(id);
            json!({
                "id": id,
                "name": name,
                "in_force": id == current.id,
                "primary": own.map_or(settings.primary.as_ref(), |own| own.primary.as_ref()),
                "alternative": own.map_or(Some(&settings.alternative), |own| own.alternative.as_ref()),
                "schedule": own.map(|own| &own.schedule),
            })
        });
        let records: Vec<Value> = records.collect();
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "modes": records,
        })));
    }
    let lines = settings.mode_names().map(|(id, name)| {
        let mark = if id == current.id { " (in force)" } else { "" };
        format!("{name}{mark}")
    });
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

pub fn set(arguments: &Parsed) -> Outcome {
    let id = find(&configuration::read()?, &arguments.operands[0])?;
    let (now, zone) = (SystemTime::now(), System::default());
    configuration::change(|settings| settings.switch_mode(&id, now, &zone))?;
    show(arguments)
}

pub fn next(arguments: &Parsed) -> Outcome {
    let (now, zone) = (SystemTime::now(), System::default());
    configuration::change(|settings| {
        let current = settings.current_mode(now, &zone);
        let next = settings.mode_after(&current.id).to_owned();
        settings.switch_mode(&next, now, &zone);
    })?;
    show(arguments)
}

pub fn reset(arguments: &Parsed) -> Outcome {
    configuration::change(Settings::follow_schedule)?;
    show(arguments)
}

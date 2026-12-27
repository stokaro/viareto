//! `policies`: what an organization has set on this computer, and the files
//! for those who manage computers.

use serde_json::json;
use viareto_core::managed::templates::{Template, table};
use viareto_core::managed::{self, Managed};

use crate::args::{Failure, Outcome, Parsed};
use crate::configuration::store;
use crate::{SCHEMA_VERSION, pretty};

pub fn print(arguments: &Parsed) -> Outcome {
    if let Some(kind) = arguments.value("--template") {
        // The table is for the documentation of Viareto.
        if kind == "markdown" {
            return Ok(table());
        }
        let template = Template::from_key(kind).ok_or_else(|| {
            Failure::Usage(format!(
                "{kind} is no template; there are admx, adml, mobileconfig and json"
            ))
        })?;
        return Ok(template.content().trim_end().to_owned());
    }
    let managed = managed::read(&store()?).map_err(|why| {
        Failure::Failed(format!(
            "what your organization has set does not count: {why}"
        ))
    })?;
    if arguments.has("--json") {
        let managed = managed.as_deref();
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "organization": managed.map(Managed::organization),
            "rules": managed.map_or(&[][..], Managed::rules),
            "settings": managed.map(|managed| managed.options()[0]),
            "recommended": managed.map(|managed| managed.options()[1]),
            "forbidden": managed.map(|managed| managed.forbidden().collect::<Vec<_>>()),
            "unknown": managed.map(|managed| &managed.unknown),
        })));
    }
    let Some(managed) = managed else {
        return Ok("No organization manages Viareto on this computer.".to_owned());
    };
    let mut lines = vec![format!("Managed by {}.", managed.organization())];
    for rule in managed.rules() {
        let does = crate::rules::does(&rule.target);
        lines.push(format!("Rule \"{}\" {does}", rule.name));
    }
    let [locked, recommended] = managed.options();
    let locked = locked
        .iter()
        .map(|(path, value)| format!("{path} is {value}"));
    let recommended = recommended.iter();
    let recommended =
        recommended.map(|(path, value)| format!("{path} is {value}, unless you change it"));
    lines.extend(locked.chain(recommended));
    lines.extend(managed.forbidden().map(|name| format!("{name} is false")));
    let unknown = managed.unknown.iter();
    lines.extend(unknown.map(|name| format!("Unknown to this version: {name}")));
    Ok(lines.join("\n"))
}

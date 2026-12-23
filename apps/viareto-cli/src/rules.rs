//! `rules list`, `rules export` and `rules import`.

use std::fs;
use std::io::Read as _;

use serde_json::{Value, json};
use viareto_core::rules::file::{self, FileProblem};
use viareto_core::target::Target;

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, pretty};

pub fn list(arguments: &Parsed) -> Outcome {
    let rules = configuration::read()?.rules;
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "rules": rules,
        })));
    }
    if rules.is_empty() {
        return Ok("There are no rules.".to_owned());
    }
    let lines = rules.iter().enumerate().map(|(index, rule)| {
        let off = if rule.enabled { "" } else { " (off)" };
        let place = rule.target.label();
        format!("{}. \"{}\" opens {place}{off}", index + 1, rule.name)
    });
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

pub fn export(arguments: &Parsed) -> Outcome {
    let rules = configuration::read()?.rules;
    let content = file::write(&rules, viareto_system::host());
    configuration::print_or_write(arguments, content, "The rules are")
}

pub fn import(arguments: &Parsed) -> Outcome {
    let path = &arguments.operands[0];
    let failed = |why: String| Failure::Failed(format!("{path}: {why}"));
    let mut content = Vec::new();
    // One byte more shows that the file is too large.
    let limit = file::MOST_BYTES as u64 + 1;
    fs::File::open(path)
        .and_then(|file| file.take(limit).read_to_end(&mut content))
        .map_err(|error| failed(error.to_string()))?;
    let import = file::read(&content).map_err(|why: FileProblem| failed(why.to_string()))?;
    let is_automation = |target: &Target| matches!(target, Target::Automation(_));
    let there = import.rules.len();
    let automations = import.rules.iter();
    let automations = automations
        .filter(|rule| is_automation(&rule.target))
        .count();
    let mut added = 0;
    configuration::change(|settings| added = file::add(&mut settings.rules, import.rules))?;

    let refused: Vec<String> = import
        .refused
        .iter()
        .map(|refused| format!("\"{}\" was left out: {}", refused.name, refused.why))
        .collect();
    let output = if arguments.has("--json") {
        let refused = import.refused.iter();
        let refused: Vec<Value> = refused
            .map(|refused| json!({ "name": refused.name, "why": refused.why }))
            .collect();
        pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "added": added,
            "there_already": there - added,
            "refused": refused,
            "automations_to_confirm": automations,
            "platform": import.platform.map(|platform| platform.key()),
        }))
    } else {
        let mut text = format!("Rules added: {added}. There already: {}.", there - added);
        if automations > 0 {
            text.push_str(&format!(
                "\nRules with an automation are off until you confirm them: {automations}."
            ));
        }
        text
    };
    if refused.is_empty() {
        return Ok(output);
    }
    Err(Failure::Incomplete {
        output,
        why: refused.join("\n"),
    })
}

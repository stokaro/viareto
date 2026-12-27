//! `rules list`, `rules check`, `rules export` and `rules import`.

use std::fs;
use std::io::Read as _;

use serde_json::{Value, json};
use viareto_core::ports::{
    Availability, Catalog as _, HeldKeys as _, TitleAccess, WindowTitles as _,
};
use viareto_core::rules::Rule;
use viareto_core::rules::file::{self, FileProblem};
use viareto_core::rules::review::{self, Check, Finding, Fix, Local};
use viareto_core::target::Target;
use viareto_system::System;

use crate::args::{Failure, Outcome, Parsed};
use crate::opening::platform;
use crate::{SCHEMA_VERSION, configuration, pretty};

/// What a rule with this destination does.
pub fn does(target: &Target) -> String {
    match target {
        Target::Nothing => "keeps its links closed".to_owned(),
        Target::Copy => "copies its links".to_owned(),
        Target::Absent => "has no destination on this system yet".to_owned(),
        _ => format!("opens {}", target.label()),
    }
}

pub fn list(arguments: &Parsed) -> Outcome {
    let settings = configuration::read()?;
    let rules = &settings.rules;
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
        let what = does(&rule.target);
        let managed = settings.managed_by().filter(|_| rule.managed);
        let managed = managed.map(|by| format!(" (managed by {by})"));
        let managed = managed.unwrap_or_default();
        format!("{}. \"{}\" {what}{off}{managed}", index + 1, rule.name)
    });
    Ok(lines.collect::<Vec<_>>().join("\n"))
}

pub fn check(arguments: &Parsed) -> Outcome {
    let settings = configuration::read()?;
    let system = System::default();
    // Without a desktop, such as over SSH, nobody knows what the desktop tells.
    let has_desktop = !cfg!(target_os = "linux")
        || ["DISPLAY", "WAYLAND_DISPLAY"]
            .map(std::env::var_os)
            .iter()
            .any(Option::is_some);
    let keys = system.held();
    let local = Local {
        taken: settings.held_key(platform()?),
        no_keys: match &keys {
            Availability::Unavailable(why) if has_desktop => Some(why),
            _ => None,
        },
        no_titles: match system.access() {
            TitleAccess::Never(why) if has_desktop => Some(why),
            _ => None,
        },
        modes: &settings.modes,
        cleans: settings.links.clean,
    };
    let rules = settings.rules;
    let browsers = system.browsers();
    let findings = match &browsers {
        Ok(browsers) => {
            let missing = review::destinations(browsers, |id| system.app(id));
            review::review(&rules, local, missing)
        }
        // What the rules match can still be said.
        Err(_) => review::review(&rules, local, |_| None),
    };
    let unknown = browsers.err().map(|error| error.to_string());
    let checked = rules.iter().filter(|rule| rule.enabled).count();
    let output = if arguments.has("--json") {
        let mut document = json!({
            "schema_version": SCHEMA_VERSION,
            "checked": checked,
            "findings": findings.iter().map(|one| entry(one, &rules)).collect::<Vec<_>>(),
        });
        if let Some(why) = &unknown {
            document["destinations_unknown"] = json!(why);
        }
        pretty(&document)
    } else {
        let mut lines: Vec<String> = findings.iter().map(|one| line(one, &rules)).collect();
        if lines.is_empty() {
            lines.push(format!("Rules checked: {checked}. Nothing was found."));
        }
        if let Some(why) = &unknown {
            lines.push(format!("The destinations were not checked: {why}."));
        }
        lines.join("\n")
    };
    let is_dead = |finding: &&Finding| matches!(finding.check, Check::CannotMatch(_));
    match findings.iter().filter(is_dead).count() {
        0 => Ok(output),
        count => Err(Failure::Incomplete {
            output,
            why: match count {
                1 => "no link can match one rule".to_owned(),
                _ => format!("no link can match {count} rules"),
            },
        }),
    }
}

/// The place of the rule in the list, counted from one, and its name.
fn place<'a>(id: &str, rules: &'a [Rule]) -> (usize, &'a str) {
    let at = rules.iter().position(|rule| rule.id == id);
    at.map_or((0, ""), |at| (at + 1, &rules[at].name))
}

fn value<'a>(finding: &Finding, rules: &'a [Rule]) -> Option<&'a str> {
    let place = finding.place?;
    let rule = rules.iter().find(|rule| rule.id == finding.rule)?;
    let matchers = if place.in_exceptions {
        &rule.except.matchers
    } else {
        &rule.matchers
    };
    let values = &matchers.get(place.matcher)?.values;
    values.get(place.value).map(String::as_str)
}

fn entry(finding: &Finding, rules: &[Rule]) -> Value {
    let (number, name) = place(&finding.rule, rules);
    let mut entry = json!({
        "rule": finding.rule,
        "number": number,
        "name": name,
        "check": finding.check.id(),
        "text": finding.check.to_string(),
    });
    if let Some(place) = finding.place {
        entry["matcher"] = json!({
            "index": place.matcher,
            "value": value(finding, rules),
            "in_exceptions": place.in_exceptions,
        });
    }
    if let Check::Hidden { by: other, .. } | Check::Equal { to: other, .. } = &finding.check {
        entry["other"] = json!(other);
    }
    if let Some(fix) = &finding.fix {
        entry["fix"] = match fix {
            Fix::Text(text) => json!({ "id": fix.id(), "text": text }),
            Fix::MoveAbove(other) => json!({ "id": fix.id(), "rule": other }),
        };
    }
    entry
}

fn line(finding: &Finding, rules: &[Rule]) -> String {
    let (number, name) = place(&finding.rule, rules);
    let value = value(finding, rules).map_or_else(String::new, |value| format!(" ({value})"));
    let fix = match &finding.fix {
        Some(Fix::Text(text)) => format!(" Use {text} instead."),
        Some(Fix::MoveAbove(other)) => {
            format!(" Move this one above rule {}.", place(other, rules).0)
        }
        None => String::new(),
    };
    format!("{number}. \"{name}\"{value}: {}{fix}", finding.check)
}

pub fn export(arguments: &Parsed) -> Outcome {
    let settings = configuration::read_own()?;
    let content = file::write(&settings.rules, &settings.modes, viareto_system::host());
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
    let mut import = file::read(&content).map_err(|why: FileProblem| failed(why.to_string()))?;
    let there = import.rules.len();
    let automations = import.rules.iter();
    let automations = automations.filter(|rule| rule.waits_for_consent()).count();
    let later = import.rules.iter();
    let later = later.filter(|rule| rule.is_of_another_version()).count();
    let mut added = 0;
    let mut new_modes = Vec::new();
    configuration::change(|settings| {
        new_modes = import.settle(&settings.modes);
        settings.modes.extend(new_modes.iter().cloned());
        added = file::add(&mut settings.rules, std::mem::take(&mut import.rules));
    })?;
    let new_modes: Vec<&str> = new_modes.iter().map(|mode| mode.name.as_str()).collect();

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
            "added_modes": new_modes,
            "automations_to_confirm": automations,
            "of_another_version": later,
            "platform": import.platform.map(|platform| platform.key()),
        }))
    } else {
        let mut text = format!("Rules added: {added}. There already: {}.", there - added);
        if !new_modes.is_empty() {
            text.push_str(&format!(
                "\nNew modes without browsers of their own: {}.",
                new_modes.join(", ")
            ));
        }
        if automations > 0 {
            text.push_str(&format!(
                "\nRules with an automation or launch arguments are off until you confirm them: \
                 {automations}."
            ));
        }
        if later > 0 {
            text.push_str(&format!(
                "\nRules with a condition that this version does not know are off: {later}."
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

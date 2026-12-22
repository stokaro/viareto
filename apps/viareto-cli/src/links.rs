//! `route`, `rules test`, `clean` and `browsers`: the way of a link, without
//! opening it.

use std::fmt::Write as _;

use serde_json::{Value, json};
use viareto_core::choice;
use viareto_core::event::{Event, EventKind, Reason, Recorder, Stage};
use viareto_core::link::Link;
use viareto_core::links::clean as cleaning;
use viareto_core::ports::{Availability, Catalog as _, NoAutomations, Ports, ProcessClock};
use viareto_core::request::{Channel, Confidence, Key, Keys, Request, Source, SourceApp};
use viareto_core::route::{Decision, Destination, Router};
use viareto_core::rules::{Hit, Miss, Rule, Rules, Subject};
use viareto_core::target::AppId;
use viareto_script::Scripts;
use viareto_system::{System, Web};

use crate::args::{Failure, Outcome, Parsed};
use crate::{SCHEMA_VERSION, configuration, pretty};

fn link(text: &str) -> Result<Link, Failure> {
    Link::parse(text).map_err(|error| Failure::Failed(format!("{text}: {error}")))
}

fn links(arguments: &Parsed) -> Result<Vec<Link>, Failure> {
    arguments.operands.iter().map(|text| link(text)).collect()
}

/// The app the user names stands for a sender the system is sure of.
fn source(arguments: &Parsed, system: &System) -> Source {
    match arguments.value("--source") {
        Some(id) => {
            let id = AppId::new(id);
            Source::Known(SourceApp {
                name: system
                    .app(&id)
                    .map_or_else(|| id.to_string(), |app| app.name),
                id,
                confidence: Confidence::Certain,
            })
        }
        None => Source::Unknown("no app was named".to_owned()),
    }
}

fn keys(arguments: &Parsed) -> Result<Keys, Failure> {
    let Some(names) = arguments.value("--keys") else {
        return Ok(Keys::NONE);
    };
    names
        .split(',')
        .map(|name| {
            Key::from_key(name.trim())
                .ok_or_else(|| Failure::Usage(format!("{name} is not the name of a key")))
        })
        .collect()
}

pub fn route(arguments: &Parsed) -> Outcome {
    if !arguments.has("--dry-run") {
        return Err(Failure::NotBuilt(
            "opening links from the command line is not built yet; add --dry-run to see where they go"
                .to_owned(),
        ));
    }
    let platform = viareto_system::host()
        .ok_or_else(|| Failure::Failed("this system is not supported".to_owned()))?;
    let system = System::default();
    let mut request = Request::new(Channel::CommandLine, links(arguments)?);
    request.source = source(arguments, &system);
    request.keys = Availability::Available(keys(arguments)?);
    let mut settings = configuration::read()?;
    if arguments.has("--offline") {
        settings.links.expand = false;
    }
    let rules = Rules::compile(&settings.rules);
    let events = Recorder::default();
    let router = Router {
        settings: &settings,
        rules: &rules,
        ports: Ports {
            catalog: &system,
            launcher: &system,
            automations: &NoAutomations,
            session: &system,
            network: &Web::default(),
            scripts: &Scripts,
            clock: &ProcessClock::default(),
        },
        platform,
        listener: Some(&events),
    };
    let decisions = router.decide(&request);
    let events = events.into_events();
    Ok(if arguments.has("--json") {
        pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "decisions": decisions,
            "events": events,
        }))
    } else {
        decisions
            .iter()
            .map(|decision| decision_text(decision, &events))
            .collect::<Vec<_>>()
            .join("\n\n")
    })
}

fn decision_text(decision: &Decision, events: &[Event]) -> String {
    let mut text = decision.arrived.to_string();
    let events = events.iter().filter(|event| event.index == decision.index);
    for event in events {
        match &event.kind {
            EventKind::Changed {
                stage, after, how, ..
            } => {
                let _ = write!(text, "\n  {}", changed_by(*stage));
                if !how.is_empty() {
                    let _ = write!(text, " ({how})");
                }
                let _ = write!(text, ": {after}");
            }
            EventKind::Console { line, .. } => {
                let _ = write!(text, "\n  console: {line}");
            }
            EventKind::StageFailed { error, .. } => {
                let _ = write!(text, "\n  skipped: {error}");
            }
            EventKind::RuleSkipped { name, why, .. } => {
                let _ = write!(text, "\n  rule \"{name}\" passed over: {why}");
            }
            EventKind::ServiceSkipped { name, why, .. } => {
                let _ = write!(text, "\n  the app of {name} passed over: {why}");
            }
            EventKind::OptionDropped { option, why } => {
                let _ = write!(text, "\n  {option} left out: {why}");
            }
            _ => {}
        }
    }
    let mut options = Vec::new();
    if decision.options.background {
        options.push("in the background");
    }
    if decision.options.new_window {
        options.push("in a new window");
    }
    let options = match options.as_slice() {
        [] => String::new(),
        options => format!(", {}", options.join(", ")),
    };
    let _ = match &decision.destination {
        Destination::Nowhere { error } => write!(text, "\n  does not open: {error}"),
        destination => write!(
            text,
            "\n  opens in {}{options}, because {}",
            destination.name(),
            reason(&decision.reason)
        ),
    };
    for notice in &decision.notices {
        let _ = write!(text, "\n  {notice}");
    }
    text
}

fn changed_by(stage: Stage) -> &'static str {
    match stage {
        Stage::Unwrap => "unwrapped",
        Stage::Expand => "expanded",
        Stage::Clean => "cleaned",
        Stage::Script => "changed by the script",
        Stage::RuleScript => "changed by the rule's script",
        Stage::Https => "moved to HTTPS",
        Stage::Rules | Stage::Open => "changed",
    }
}

fn reason(reason: &Reason) -> String {
    match reason {
        Reason::Primary => "no rule matches and this is the primary browser".to_owned(),
        Reason::Alternative { key } => format!("{} is held", key.key()),
        Reason::Rule { name, .. } => format!("the rule \"{name}\" matches"),
        Reason::Service { name, .. } => format!("it is a link of {name}"),
        Reason::Requested => "the sender asked for it".to_owned(),
        Reason::Chosen => "it was chosen".to_owned(),
        Reason::Fallback { from, error } => format!("{from} cannot be used: {error}"),
    }
}

pub fn test_rules(arguments: &Parsed) -> Outcome {
    let link = link(&arguments.operands[0])?;
    let source = source(arguments, &System::default());
    let settings = configuration::read()?;
    let rules = Rules::compile(&settings.rules);
    let subject = Subject::new(&link, &source, Channel::Click);
    let mut tested: Vec<(&Rule, Result<Hit, Miss>)> = Vec::new();
    for (rule, result) in rules.explain(&subject) {
        let matches = result.is_ok();
        tested.push((rule, result));
        if matches {
            break;
        }
    }
    Ok(if arguments.has("--json") {
        pretty(&rules_json(&link, &tested, settings.rules.len()))
    } else {
        rules_text(&tested)
    })
}

/// The value of the rule that fits, if it has link matchers.
fn matched<'a>(rule: &'a Rule, hit: &Hit) -> Option<(&'a str, &'a str)> {
    let Hit::Link { matcher, value } = *hit else {
        return None;
    };
    let matcher = rule.matchers.get(matcher)?;
    Some((matcher.kind.key(), matcher.values.get(value)?))
}

fn rules_json(link: &Link, tested: &[(&Rule, Result<Hit, Miss>)], count: usize) -> Value {
    let records: Vec<Value> = tested
        .iter()
        .map(|(rule, result)| {
            let mut record = json!({
                "id": rule.id,
                "name": rule.name,
                "matches": result.is_ok(),
            });
            match result {
                Ok(hit) => {
                    record["target"] = json!(rule.target);
                    if let Some((kind, value)) = matched(rule, hit) {
                        record["matcher"] = json!({ "type": kind, "value": value });
                    }
                }
                Err(miss) => record["why"] = json!(miss.to_string()),
            }
            record
        })
        .collect();
    let hit = tested.last().filter(|(_, result)| result.is_ok());
    json!({
        "schema_version": SCHEMA_VERSION,
        "link": link,
        "matched": hit.map(|(rule, _)| &rule.id),
        "tested": records,
        "rules": count,
    })
}

fn rules_text(tested: &[(&Rule, Result<Hit, Miss>)]) -> String {
    if tested.is_empty() {
        return "There are no rules.".to_owned();
    }
    let mut lines: Vec<String> = tested
        .iter()
        .map(|(rule, result)| match result {
            Ok(hit) => {
                let by = matched(rule, hit)
                    .map(|(kind, value)| format!(" by {kind} {value}"))
                    .unwrap_or_default();
                format!(
                    "\"{}\" matches{by} and opens {}",
                    rule.name,
                    rule.target.label()
                )
            }
            Err(miss) => format!("\"{}\" does not match: {miss}", rule.name),
        })
        .collect();
    if tested.iter().all(|(_, result)| result.is_err()) {
        lines.push("No rule matches.".to_owned());
    }
    lines.join("\n")
}

pub fn clean(arguments: &Parsed) -> Outcome {
    let cleaned: Vec<(Link, Link, Vec<String>)> = links(arguments)?
        .into_iter()
        .map(|link| match cleaning::clean(&link) {
            Some(cleaned) => (link, cleaned.link, cleaned.removed),
            None => (link.clone(), link, Vec::new()),
        })
        .collect();
    Ok(if arguments.has("--json") {
        let records: Vec<Value> = cleaned
            .iter()
            .map(|(link, clean, removed)| {
                json!({ "link": link, "cleaned": clean, "removed": removed })
            })
            .collect();
        pretty(&json!({ "schema_version": SCHEMA_VERSION, "links": records }))
    } else {
        cleaned
            .iter()
            .map(|(_, clean, _)| clean.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

pub fn browsers(arguments: &Parsed) -> Outcome {
    let browsers = System::default()
        .browsers()
        .map_err(|error| Failure::Failed(error.to_string()))?;
    if arguments.has("--json") {
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "browsers": browsers,
        })));
    }
    if browsers.is_empty() {
        return Ok("No browser is installed.".to_owned());
    }
    let width = browsers
        .iter()
        .map(|browser| browser.name.chars().count())
        .max()
        .unwrap_or(0);
    Ok(browsers
        .iter()
        .map(|browser| {
            let mark = if browser.is_browser {
                ""
            } else {
                "  (not a browser)"
            };
            let mut text = format!("{:width$}  {}{mark}", browser.name, browser.id);
            for profile in &browser.profiles {
                let _ = write!(text, "\n    {}  {}", profile.name, profile.id);
            }
            if browser.profiles_unknown.is_some()
                && let Some(why) = choice::why_no_profiles(browser)
            {
                let _ = write!(text, "\n    {why}");
            }
            text
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

//! `route`, `rules test`, `clean`, `expand` and `browsers`: the way of a link,
//! without opening it.

use std::fmt::Write as _;
use std::time::SystemTime;

use serde_json::{Value, json};
use viareto_core::choice;
use viareto_core::event::{Event, EventKind, Recorder};
use viareto_core::link::Link;
use viareto_core::links::{clean as cleaning, expand as expanding};
use viareto_core::ports::{
    Availability, Catalog as _, NoAutomations, PortError, Ports, ProcessClock, TitleAccess,
    WindowTitles,
};
use viareto_core::request::{Channel, Confidence, Keys, Request, Source, SourceApp};
use viareto_core::route::{Decision, Destination, Router};
use viareto_core::rules::{Hit, Miss, Rule, Rules, Subject};
use viareto_core::target::AppId;
use viareto_script::Scripts;
use viareto_system::{BriefClipboard, System, Web};

use crate::args::{Failure, Outcome, Parsed};
use crate::opening::platform;
use crate::{SCHEMA_VERSION, configuration, modes, pretty};

fn link(text: &str) -> Result<Link, Failure> {
    Link::from_argument(text).map_err(|error| Failure::Failed(format!("{text}: {error}")))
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
    Keys::parse(&names.replace(',', "+"))
        .ok_or_else(|| Failure::Usage(format!("{names} are not names of keys")))
}

fn channel(arguments: &Parsed, usual: Channel) -> Result<Channel, Failure> {
    let Some(name) = arguments.value("--channel") else {
        return Ok(usual);
    };
    Channel::from_key(name).ok_or_else(|| {
        let known = Channel::ALL.map(Channel::key).join(", ");
        Failure::Usage(format!("{name} is not one of the ways: {known}"))
    })
}

/// The title that the user names stands for the one of the window.
struct NamedTitle(Availability<String>);

impl NamedTitle {
    fn of(arguments: &Parsed) -> NamedTitle {
        NamedTitle(
            arguments
                .value("--window-title")
                .map_or(Availability::unavailable("no title was named"), |title| {
                    Availability::Available(title.to_owned())
                }),
        )
    }
}

impl WindowTitles for NamedTitle {
    fn title(&self, _: &Source) -> Availability<String> {
        self.0.clone()
    }

    fn access(&self) -> TitleAccess {
        TitleAccess::Open
    }

    fn ask_for_access(&self) -> Result<(), PortError> {
        Ok(())
    }
}

pub fn route(arguments: &Parsed) -> Outcome {
    let platform = platform()?;
    let system = System::default();
    let mut request = Request::new(channel(arguments, Channel::CommandLine)?, links(arguments)?);
    request.source = source(arguments, &system);
    request.keys = Availability::Available(keys(arguments)?);
    let mut settings = configuration::read()?;
    if arguments.has("--offline") {
        settings.links.expand = false;
    }
    modes::act_as(arguments, &mut settings, &system)?;
    let now = settings.in_force(SystemTime::now(), &system);
    let rules = Rules::compile(&settings.rules);
    let events = Recorder::default();
    let router = Router {
        settings: &settings,
        now: &now,
        rules: &rules,
        ports: Ports {
            catalog: &system,
            launcher: &system,
            automations: &NoAutomations,
            clipboard: &BriefClipboard,
            session: &system,
            titles: &NamedTitle::of(arguments),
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
                let _ = write!(text, "\n  {}", stage.done());
                if !how.is_empty() {
                    let _ = write!(text, " ({how})");
                }
                let _ = write!(text, ": {after}");
            }
            EventKind::InMode { name, .. } => {
                let _ = write!(text, "\n  in the mode {name}");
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
    let _ = match &decision.destination {
        Destination::Nowhere { error } => write!(text, "\n  does not open: {error}"),
        destination => {
            let what = match destination {
                Destination::Nothing => "does not open".to_owned(),
                Destination::Copy => "is copied and does not open".to_owned(),
                _ => {
                    let options = decision.options.in_words();
                    format!("opens in {}{options}", destination.name())
                }
            };
            write!(text, "\n  {what}, because {}", decision.because())
        }
    };
    for notice in &decision.notices {
        let _ = write!(text, "\n  {notice}");
    }
    text
}

pub fn test_rules(arguments: &Parsed) -> Outcome {
    let link = link(&arguments.operands[0])?;
    let system = System::default();
    let source = source(arguments, &system);
    let mut settings = configuration::read()?;
    modes::act_as(arguments, &mut settings, &system)?;
    let mode = settings.current_mode(SystemTime::now(), &system);
    let rules = Rules::compile(&settings.rules);
    let subject = Subject::new(&link, &source, channel(arguments, Channel::Click)?)
        .in_mode(&mode.id)
        .with_keys(Availability::Available(keys(arguments)?))
        .with_title(NamedTitle::of(arguments).0);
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
        rules_text(&tested, settings.managed_by())
    })
}

/// The value of the rule that fits. An app has none.
fn matched<'a>(rule: &'a Rule, hit: &Hit) -> Option<(&'a str, &'a str)> {
    let Hit::Value { matcher, value } = *hit else {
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
            if rule.managed {
                record["managed"] = json!(true);
            }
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

fn rules_text(tested: &[(&Rule, Result<Hit, Miss>)], managed_by: Option<&str>) -> String {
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
                let what = super::rules::does(&rule.target);
                let managed = managed_by.filter(|_| rule.managed);
                let managed = managed.map(|by| format!(" (managed by {by})"));
                let managed = managed.unwrap_or_default();
                format!("\"{}\"{managed} matches{by} and {what}", rule.name)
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

/// Follows shortened links. A link that is not on the lists is not asked for.
pub fn expand(arguments: &Parsed) -> Outcome {
    let links = links(arguments)?;
    let settings = configuration::read()?;
    let hosts = settings.links.expand_hosts.iter();
    let hosts: Vec<_> = hosts
        .filter_map(|line| expanding::ShortHost::parse(line))
        .collect();
    let network = Web::default();
    let mut failed = Vec::new();
    let mut records = Vec::new();
    let mut lines = Vec::new();
    for link in &links {
        let expansion = expanding::expand(link, &hosts, &network);
        let last = expansion.steps.last().map_or(link, |step| &step.to);
        if let Some(error) = &expansion.error {
            failed.push(format!("{link}: {error}"));
        }
        lines.push(last.to_string());
        let steps = expansion.steps.iter().map(|step| &step.to);
        records.push(json!({
            "link": link,
            "expanded": last,
            "steps": steps.collect::<Vec<_>>(),
            "error": expansion.error,
        }));
    }
    let output = if arguments.has("--json") {
        pretty(&json!({ "schema_version": SCHEMA_VERSION, "links": records }))
    } else {
        lines.join("\n")
    };
    if failed.is_empty() {
        return Ok(output);
    }
    Err(Failure::Incomplete {
        output,
        why: failed.join("\n"),
    })
}

pub fn browsers(arguments: &Parsed) -> Outcome {
    let browsers = System::default()
        .browsers()
        .map_err(|error| Failure::Failed(error.to_string()))?;
    if arguments.has("--json") {
        let settings = configuration::read()?;
        let shown = choice::shown(&settings, &browsers);
        let choices = choice::all(&settings, &browsers).into_iter();
        let choices: Vec<Value> = choices
            .map(|choice| {
                json!({
                    "name": choice.name,
                    "target": choice.place.target(),
                    "shown": shown.iter().any(|shown| shown.place == choice.place),
                })
            })
            .collect();
        return Ok(pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "browsers": browsers,
            "choices": choices,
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

//! Rules in a file of their own, to carry them to another machine.
//!
//! `docs/rules.md` describes the format. A file can come from anybody, so it
//! is read with limits, a rule with a problem stays out and is reported, and
//! nothing in it runs a program before the user has allowed it.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Rule, RuleProblem, fresh_id};
use crate::feature::Platform;
use crate::import::{Primary, Tool};
use crate::link::Link;
use crate::modes::{self, DEFAULT, Mode};
use crate::settings::Shown;
use crate::{say, word};

/// The ending of the file's name, without the dot.
pub const EXTENSION: &str = "viareto-rules";

/// Whether the name of a file has the ending.
pub fn has_name(path: &Path) -> bool {
    path.extension()
        .is_some_and(|name| name.eq_ignore_ascii_case(EXTENSION))
}

/// The path when a system passes such a file in place of a link: a full path
/// or a `file:` link.
pub fn path_of(argument: &str) -> Option<PathBuf> {
    let link = Link::from_argument(argument).ok()?;
    let path = link.is_file().then(|| link.url().to_file_path().ok())?;
    path.filter(|path| has_name(path))
}

/// The version of the format this program writes.
pub const VERSION: u64 = 1;

/// A larger file is not read.
pub const MOST_BYTES: usize = 4 << 20;

/// A file with more rules is refused. Every click compares the link with
/// every rule.
pub const MOST_RULES: usize = 1000;

/// The field that names the format, and what it says.
const FORMAT: (&str, &str) = ("format", "viareto-rules");

/// A mode that a rule of the file is limited to. Its browsers and its schedule
/// stay out, because they are no part of the rules.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

/// The content of a file with these rules, and the names of the modes that
/// they are limited to. It names the platform, because the identities of
/// browsers and apps differ between platforms.
pub fn write(rules: &[Rule], modes: &[Mode], platform: Option<Platform>) -> Vec<u8> {
    #[derive(Serialize)]
    struct File<'a> {
        format: &'static str,
        version: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        platform: Option<&'static str>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        modes: Vec<Named>,
        rules: &'a [Rule],
    }
    let is_used = |mode: &&Mode| rules.iter().any(|rule| rule.modes.contains(&mode.id));
    let named = |mode: &Mode| Named {
        id: mode.id.clone(),
        name: mode.name.clone(),
    };
    let file = File {
        format: FORMAT.1,
        version: VERSION,
        platform: platform.map(Platform::key),
        modes: modes.iter().filter(is_used).map(named).collect(),
        rules,
    };
    let mut content =
        serde_json::to_vec_pretty(&file).expect("rules are strings, numbers and lists");
    content.push(b'\n');
    content
}

/// Why nothing in a file can be used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FileProblem {
    TooLarge,
    NotJson(String),
    /// The file is JSON and holds something else.
    NotRules,
    Newer(u64),
    TooMany(usize),
}

impl fmt::Display for FileProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileProblem::TooLarge => {
                formatter.write_str(&say!("file-too-large", size = MOST_BYTES >> 20))
            }
            FileProblem::NotJson(why) => formatter.write_str(&say!("file-not-json", why = why)),
            FileProblem::NotRules => formatter.write_str(word!("file-not-rules")),
            FileProblem::Newer(version) => {
                formatter.write_str(&say!("file-newer", version = version.to_string()))
            }
            FileProblem::TooMany(count) => formatter.write_str(&say!(
                "file-too-many",
                count = *count,
                most_rules = MOST_RULES
            )),
        }
    }
}

/// A rule of the file that cannot be used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refused {
    /// Its name, or its place in the file.
    pub name: String,
    pub why: String,
}

/// What a file holds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Import {
    /// The rules that can be added. One that runs an automation is off, and
    /// the automation is not confirmed. One with a condition that this version
    /// does not know is off too, and never matches.
    pub rules: Vec<Rule>,
    pub refused: Vec<Refused>,
    /// The modes that the file names.
    pub modes: Vec<Named>,
    /// The platform the file comes from, if it names one.
    pub platform: Option<Platform>,
    /// The other router that the file belongs to.
    pub tool: Option<Tool>,
    /// What became different in a rule of another router, by its place in
    /// `rules`.
    pub notes: BTreeMap<usize, Vec<String>>,
    /// The same for the whole file.
    pub remarks: Vec<String>,
    /// The browser of the other router for links without a rule.
    pub primary: Option<Primary>,
    /// The browsers of the other router in its order.
    pub list: Vec<Shown>,
}

/// Reads the content of a file.
pub fn read(content: &[u8]) -> Result<Import, FileProblem> {
    if content.len() > MOST_BYTES {
        return Err(FileProblem::TooLarge);
    }
    let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(content);
    let value: Value =
        serde_json::from_slice(content).map_err(|error| FileProblem::NotJson(error.to_string()))?;
    let Value::Object(mut fields) = value else {
        return Err(FileProblem::NotRules);
    };
    if fields.get(FORMAT.0).and_then(Value::as_str) != Some(FORMAT.1) {
        return Err(FileProblem::NotRules);
    }
    match fields.get("version").and_then(Value::as_u64) {
        Some(version) if version > VERSION => return Err(FileProblem::Newer(version)),
        Some(1..) => {}
        _ => return Err(FileProblem::NotRules),
    }
    let platform = platform(&fields);
    let Some(Value::Array(entries)) = fields.remove("rules") else {
        return Err(FileProblem::NotRules);
    };
    if entries.len() > MOST_RULES {
        return Err(FileProblem::TooMany(entries.len()));
    }
    let modes = fields.remove("modes").unwrap_or_default();
    let mut import = Import {
        platform,
        // A rule that needs one that is not here is refused below.
        modes: serde_json::from_value(modes).unwrap_or_default(),
        ..Import::default()
    };
    for (index, entry) in entries.into_iter().enumerate() {
        match rule(entry, index, &import.modes) {
            Ok(rule) => import.rules.push(rule),
            Err(refused) => import.refused.push(refused),
        }
    }
    Ok(import)
}

fn platform(fields: &Map<String, Value>) -> Option<Platform> {
    let key = fields.get("platform")?.as_str()?;
    Platform::ALL
        .into_iter()
        .find(|platform| platform.key() == key)
}

fn rule(mut entry: Value, index: usize, modes: &[Named]) -> Result<Rule, Refused> {
    let name = entry
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map_or_else(
            || say!("file-rule-number", number = index + 1),
            str::to_owned,
        );
    let refused = |why: String| Refused {
        name: name.clone(),
        why,
    };
    // Every rule gets an identity of its own when it is added, so a file
    // written by hand needs none.
    if let Value::Object(fields) = &mut entry {
        fields.insert("id".to_owned(), Value::String(String::new()));
    }
    let mut rule: Rule =
        serde_json::from_value(entry).map_err(|error| refused(error.to_string()))?;
    let (later, problems): (Vec<_>, Vec<_>) = rule
        .problems()
        .into_iter()
        .partition(RuleProblem::is_of_another_version);
    if !problems.is_empty() {
        let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
        return Err(refused(problems.join(word!("list-semicolon"))));
    }
    let is_known = |id: &String| id == DEFAULT || modes.iter().any(|mode| mode.id == *id);
    if !rule.modes.iter().all(is_known) {
        return Err(refused(say!("file-no-mode")));
    }
    if !later.is_empty() {
        rule.enabled = false;
    }
    if rule.distrust() {
        rule.enabled = false;
    }
    Ok(rule)
}

impl Import {
    /// Limits the rules to the modes of this user that have the same names,
    /// whatever their identities are. Returns the modes that are missing here.
    /// They have the browsers of the default mode until the user gives them
    /// others.
    #[must_use]
    pub fn settle(&mut self, own: &[Mode]) -> Vec<Mode> {
        let mut all = own.to_vec();
        for rule in &mut self.rules {
            for id in rule.modes.iter_mut().filter(|id| *id != DEFAULT) {
                let mut named = self.modes.iter();
                let Some(wanted) = named.find(|mode| mode.id == *id) else {
                    continue;
                };
                let name = wanted.name.trim();
                let same = |mode: &&Mode| mode.name.trim().to_lowercase() == name.to_lowercase();
                *id = match all.iter().find(same) {
                    Some(mode) => mode.id.clone(),
                    None => {
                        all.push(Mode {
                            id: modes::fresh_id(&all),
                            name: name.to_owned(),
                            ..Mode::default()
                        });
                        all[all.len() - 1].id.clone()
                    }
                };
            }
        }
        self.modes.clear();
        all.split_off(own.len())
    }
}

/// Whether one of the rules does the same under the same name already. Its
/// switch does not count.
pub fn has(rules: &[Rule], wanted: &Rule) -> bool {
    let bare = |rule: &Rule| {
        let mut rule = rule.clone();
        rule.id.clear();
        rule.enabled = true;
        rule.distrust();
        rule
    };
    let wanted = bare(wanted);
    rules.iter().any(|rule| bare(rule) == wanted)
}

/// Puts the rules after the ones that are there, without those that are there
/// already. Returns how many were added.
pub fn add(rules: &mut Vec<Rule>, new: Vec<Rule>) -> usize {
    let before = rules.len();
    for mut rule in new {
        if !has(rules, &rule) {
            rule.id = fresh_id(rules);
            rules.push(rule);
        }
    }
    rules.len() - before
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Matcher, MatcherKind, Position};
    use crate::target::{AutomationTarget, Extra, Launch, Target};
    use serde_json::json;

    #[test]
    fn a_file_with_rules_is_known_by_its_path() {
        let path = std::env::temp_dir().join("My Rules.Viareto-Rules");
        let text = path.to_str().unwrap();
        let link = Link::from_argument(text).unwrap();
        assert!(link.is_file());
        assert_eq!(path_of(text), Some(path.clone()));
        assert_eq!(path_of(link.as_str()), Some(path.clone()));
        let page = std::env::temp_dir().join("page.html");
        for other in [
            page.to_str().unwrap(),
            "My Rules.viareto-rules",
            "https://a.example/a.viareto-rules",
            "viareto:open?url=file:///a.viareto-rules",
            "",
        ] {
            assert_eq!(path_of(other), None, "{other}");
        }
    }

    fn rule(name: &str, host: &str) -> Rule {
        let mut rule = Rule::new("mine", name, Target::browser("firefox"));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
        rule
    }

    fn file(rules: &Value) -> Vec<u8> {
        json!({ "format": "viareto-rules", "version": 1, "rules": rules })
            .to_string()
            .into_bytes()
    }

    #[test]
    fn rules_survive_the_way_through_a_file() {
        let mut full = rule("Work", "work.example");
        full.enabled = false;
        full.position = Position::AfterApps;
        full.background = true;
        full.script = Some("url.hash = ''".to_owned());
        full.extra.insert("later".to_owned(), json!([1]));
        let rules = [full, rule("Home", "home.example")];

        let import = read(&write(&rules, &[], Some(Platform::Macos))).unwrap();
        assert_eq!(import.platform, Some(Platform::Macos));
        assert_eq!(import.refused, []);
        let mut added = Vec::new();
        assert_eq!(add(&mut added, import.rules), 2);
        assert_eq!(
            added
                .iter()
                .map(|rule| rule.id.as_str())
                .collect::<Vec<_>>(),
            ["rule-1", "rule-2"]
        );
        for (added, rule) in added.iter().zip(&rules) {
            assert_eq!(
                Rule {
                    id: rule.id.clone(),
                    ..added.clone()
                },
                *rule
            );
        }
    }

    #[test]
    fn nothing_is_overwritten_and_nothing_is_there_twice() {
        let mut rules = vec![rule("Work", "work.example")];
        let mut known = rule("Work", "work.example");
        known.enabled = false;
        // The same name with another condition is another rule.
        let other = rule("Work", "other.example");
        let import = read(&write(&[known, other.clone(), other], &[], None)).unwrap();
        assert_eq!(add(&mut rules, import.rules), 1);
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0], rule("Work", "work.example"));
        assert_eq!(rules[1].id, "rule-1");
        assert_eq!(rules[1].matchers[0].values, ["other.example"]);
    }

    #[test]
    fn an_automation_from_a_file_waits_for_the_user() {
        let mut runs = rule("Save", "read.example");
        runs.target = Target::Automation(AutomationTarget {
            run: "Read Later".to_owned(),
            arguments: Vec::new(),
            confirmed: true,
            extra: Extra::new(),
        });
        let import = read(&write(&[runs], &[], None)).unwrap();
        assert!(!import.rules[0].enabled);
        assert!(matches!(
            &import.rules[0].target,
            Target::Automation(automation) if !automation.confirmed
        ));
    }

    #[test]
    fn arguments_from_a_file_wait_for_the_user() {
        let mut starts = rule("Work", "work.example");
        starts.app_window = true;
        starts.launch = Launch {
            arguments: vec!["--start-maximized".to_owned()],
            confirmed: true,
            extra: Extra::new(),
        };
        let import = read(&write(&[starts], &[], None)).unwrap();
        let rule = &import.rules[0];
        assert!(!rule.enabled && rule.waits_for_consent());
        assert!(rule.launch.allowed().is_empty());
        assert!(rule.app_window, "nothing can go wrong with this one");
    }

    #[test]
    fn a_rule_finds_its_modes_by_their_names() {
        let mode = |id: &str, name: &str| Mode {
            id: id.to_owned(),
            name: name.to_owned(),
            primary: Some(Target::browser("firefox")),
            ..Mode::default()
        };
        let mut limited = rule("Work", "work.example");
        limited.modes = ["mode-1", "default", "mode-2"].map(str::to_owned).to_vec();
        let own = [
            mode("mode-1", "Work"),
            mode("mode-2", "Night"),
            mode("mode-3", "Unused"),
        ];
        let content = write(&[limited.clone(), limited], &own, None);
        let mut import = read(&content).unwrap();
        let names: Vec<&str> = import.modes.iter().map(|mode| &*mode.name).collect();
        assert_eq!(names, ["Work", "Night"]);

        let new = import.settle(&[mode("mode-1", "Night"), mode("mode-5", "work ")]);
        assert_eq!(new, []);
        for rule in &import.rules {
            assert_eq!(rule.modes, ["mode-5", "default", "mode-1"]);
        }
        let mut import = read(&content).unwrap();
        let new = import.settle(&[mode("mode-1", "Night")]);
        assert_eq!(new.len(), 1);
        assert_eq!((&*new[0].id, &*new[0].name), ("mode-2", "Work"));
        assert_eq!(new[0].primary, None);
        assert_eq!(import.rules[1].modes, ["mode-2", "default", "mode-1"]);

        let mut value: Value = serde_json::from_slice(&content).unwrap();
        value["modes"] = json!([{ "id": "mode-1", "name": "Work" }]);
        let import = read(value.to_string().as_bytes()).unwrap();
        assert_eq!((import.rules.len(), import.refused.len()), (0, 2));
    }

    #[test]
    fn a_rule_that_cannot_be_used_is_reported() {
        let good = json!({
            "name": "Good",
            "matchers": [{ "type": "domain", "values": ["a.example"] }],
            "target": { "type": "prompt" },
        });
        let import = read(&file(&json!([
            { "name": "Open", "matchers": [{ "type": "regex", "values": ["("] }],
              "target": { "type": "prompt" } },
            { "matchers": [], "target": { "type": "prompt" } },
            { "name": "Everything", "target": { "type": "prompt" } },
            { "name": "Nowhere", "matchers": [{ "type": "domain", "values": ["b.example"] }],
              "target": { "type": "teleport" } },
            "text",
            good,
        ])))
        .unwrap();
        assert_eq!(import.rules.len(), 1);
        assert_eq!(import.rules[0].name, "Good");
        let names: Vec<&str> = import
            .refused
            .iter()
            .map(|refused| refused.name.as_str())
            .collect();
        assert_eq!(names, ["Open", "Rule 2", "Everything", "Nowhere", "Rule 5"]);
        assert!(import.refused[0].why.contains("unclosed group"));
    }

    #[test]
    fn a_condition_of_a_later_version_is_kept_and_does_nothing() {
        let known = json!([{ "type": "domain", "values": ["a.example"] }]);
        let shape = json!([{ "type": "polygon", "values": ["x"], "sides": 5 }]);
        let prompt = json!({ "type": "prompt" });
        let entries = json!([
            { "name": "Shape", "matchers": shape, "target": prompt },
            { "name": "Join", "match": "most", "matchers": known, "target": prompt },
            { "name": "Except", "matchers": known, "except": { "matchers": shape },
              "target": prompt },
        ]);
        let import = read(&file(&entries)).unwrap();
        assert_eq!(import.refused, []);
        assert_eq!(import.rules.len(), 3);
        assert!(import.rules.iter().all(|rule| !rule.enabled));
        // Another export has all of it, for the version that knows it.
        let written = read(&write(&import.rules, &[], None)).unwrap();
        assert_eq!(written.rules, import.rules);
        for (rule, entry) in import.rules.iter().zip(entries.as_array().unwrap()) {
            let rule = serde_json::to_value(rule).unwrap();
            for (name, value) in entry.as_object().unwrap() {
                assert_eq!(rule.get(name), Some(value));
            }
        }
    }

    #[test]
    fn a_file_that_holds_something_else_is_refused() {
        let nested = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
        for (content, problem) in [
            ("[]".to_owned(), FileProblem::NotRules),
            (r#"{"schema_version":1}"#.to_owned(), FileProblem::NotRules),
            (
                r#"{"format":"viareto-rules","version":0,"rules":[]}"#.to_owned(),
                FileProblem::NotRules,
            ),
            (
                r#"{"format":"viareto-rules","version":1,"rules":{}}"#.to_owned(),
                FileProblem::NotRules,
            ),
            (
                r#"{"format":"viareto-rules","version":2}"#.to_owned(),
                FileProblem::Newer(2),
            ),
            (" ".repeat(MOST_BYTES + 1), FileProblem::TooLarge),
        ] {
            assert_eq!(read(content.as_bytes()), Err(problem));
        }
        for content in ["", "{", nested.as_str()] {
            assert!(matches!(
                read(content.as_bytes()),
                Err(FileProblem::NotJson(_))
            ));
        }
        let many = vec![json!({}); MOST_RULES + 1];
        assert_eq!(
            read(&file(&json!(many))),
            Err(FileProblem::TooMany(MOST_RULES + 1))
        );
    }
}

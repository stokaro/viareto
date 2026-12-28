//! The settings of one computer as a part of the shared ones.
//!
//! What names a browser or an app belongs to a system, because the identities
//! differ between the systems. The rest is the same everywhere. A few things
//! belong to one computer and are never in the file, see [`Local`].

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use super::document::{Document, Fields, Path, interleave};
use crate::browsers;
use crate::feature::Platform;
use crate::rules::Rule;
use crate::settings::Settings;
use crate::target::{AppId, Target};

/// The parts of the settings that name something of a system.
const OWN: [&str; 6] = [
    "primary",
    "alternative",
    "alternative_key",
    "browsers",
    "shortcuts",
    "apps",
];
/// The parts that belong to one computer: what counts only for a while, and
/// the choices of language and whether to keep a history there.
pub const LOCAL: [&str; 5] = ["switched", "focus", "for_now", "history", "language"];
/// The parts of a mode and of a rule that name something of a system.
const OWN_OF_MODE: [&str; 2] = ["primary", "alternative"];
const OWN_OF_RULE: [&str; 4] = ["target", "sources", "accept_likely_source", "launch"];
/// The apps in the exceptions of a rule.
const EXCEPT: &str = "except";
const SOURCES: &str = "sources";
const EXCEPT_SOURCES: &str = "except_sources";
const CONFIRMED: &str = "confirmed";

/// The entries of the settings, as they are on this system.
pub type Parts = BTreeMap<Path, Value>;

/// What the user has allowed to run on this computer. A line has all that it
/// runs, so a change of it needs a new yes.
pub type Allowed = BTreeSet<String>;

/// Takes `confirmed` out of everything that runs something, and notes what
/// was confirmed.
fn take_confirmed(value: &mut Value, allowed: &mut Allowed) {
    match value {
        Value::Object(fields) => {
            if let Some(confirmed) = fields.remove(CONFIRMED)
                && confirmed == Value::Bool(true)
            {
                allowed.insert(Value::Object(fields.clone()).to_string());
            }
            for value in fields.values_mut() {
                take_confirmed(value, allowed);
            }
        }
        Value::Array(values) => {
            for value in values {
                take_confirmed(value, allowed);
            }
        }
        _ => {}
    }
}

/// The other way around.
fn give_confirmed(value: &mut Value, allowed: &Allowed) {
    match value {
        Value::Object(fields) => {
            // An automation has a program, and a launch has arguments only.
            let runs = fields.contains_key("run") || fields.contains_key("arguments");
            if runs && !fields.contains_key(CONFIRMED) {
                let is_allowed = allowed.contains(&Value::Object(fields.clone()).to_string());
                fields.insert(CONFIRMED.to_owned(), is_allowed.into());
            }
            for value in fields.values_mut() {
                give_confirmed(value, allowed);
            }
        }
        Value::Array(values) => {
            for value in values {
                give_confirmed(value, allowed);
            }
        }
        _ => {}
    }
}

fn take(fields: &mut Fields, names: &[&str]) -> Fields {
    let taken = names.iter().filter_map(|name| {
        let value = fields.remove(*name)?;
        Some(((*name).to_owned(), value))
    });
    taken.collect()
}

/// The settings of this computer as entries. What belongs to it alone comes
/// apart, and so does what the user has allowed.
pub fn split(settings: &Settings, system: Platform) -> (Parts, Fields, Allowed) {
    let mut allowed = Allowed::new();
    let mut parts = Parts::new();
    let value = serde_json::to_value(settings).expect("settings are strings, numbers and lists");
    let Value::Object(mut fields) = value else {
        return (parts, Fields::new(), allowed);
    };
    let system = system.key().to_owned();
    let local = take(&mut fields, &LOCAL);
    for (name, mut value) in take(&mut fields, &OWN) {
        take_confirmed(&mut value, &mut allowed);
        parts.insert(Path::Own(system.clone(), name), value);
    }
    for (list, order, names) in [
        ("modes", Path::ModeOrder, &OWN_OF_MODE[..]),
        ("rules", Path::RuleOrder, &OWN_OF_RULE[..]),
    ] {
        let mut ids = Vec::new();
        let lines = match fields.remove(list) {
            Some(Value::Array(lines)) => lines,
            _ => Vec::new(),
        };
        for line in lines {
            let Value::Object(mut line) = line else {
                continue;
            };
            let id = line
                .remove("id")
                .and_then(|id| Some(id.as_str()?.to_owned()));
            let id = id.unwrap_or_default();
            let mut own = take(&mut line, names);
            if let Some(Value::Object(except)) = line.get_mut(EXCEPT) {
                if let Some(sources) = except.remove(SOURCES) {
                    own.insert(EXCEPT_SOURCES.to_owned(), sources);
                }
                if except.is_empty() {
                    line.remove(EXCEPT);
                }
            }
            let (path, own_path) = match list {
                "modes" => (
                    Path::Mode(id.clone()),
                    Path::OwnMode(system.clone(), id.clone()),
                ),
                _ => (
                    Path::Rule(id.clone()),
                    Path::OwnRule(system.clone(), id.clone()),
                ),
            };
            parts.insert(path, Value::Object(line));
            let mut own = Value::Object(own);
            take_confirmed(&mut own, &mut allowed);
            parts.insert(own_path, own);
            ids.push(Value::from(id));
        }
        if !ids.is_empty() {
            parts.insert(order, Value::Array(ids));
        }
    }
    for (section, value) in fields {
        match value {
            Value::Object(options) => {
                for (name, value) in options {
                    parts.insert(Path::Field(section.clone(), name), value);
                }
            }
            value => _ = parts.insert(Path::Whole(section), value),
        }
    }
    (parts, local, allowed)
}

/// Whether a destination of one system means the same on another one. A
/// browser does when Viareto knows both. A profile does not: its identity says
/// nothing elsewhere.
fn is_portable(target: &Target, from: Platform, to: Platform) -> bool {
    let is_known = |id: &AppId| browsers::is_on_both(id, from, to);
    match target {
        Target::Prompt | Target::Nothing | Target::Copy => true,
        Target::Browser(target) => target.profile.is_none() && is_known(&target.browser),
        Target::Private(target) => is_known(&target.app),
        Target::Running(several) | Target::LastUsed(several) | Target::Shortlist(several) => {
            let mut all = several.among.iter().chain(several.otherwise.as_deref());
            all.all(|target| is_portable(target, from, to))
        }
        Target::App(_) | Target::Automation(_) | Target::Absent | Target::Unknown(_) => false,
    }
}

fn portable(value: &Value, from: Platform, to: Platform) -> bool {
    let target = serde_json::from_value::<Target>(value.clone());
    target.is_ok_and(|target| is_portable(&target, from, to))
}

/// What a computer sees of the shared settings.
pub struct View<'a> {
    pub document: &'a Document,
    pub system: Platform,
    pub allowed: &'a Allowed,
}

impl View<'_> {
    /// The part of this system, or `None` when it has none.
    fn own(&self, path: impl Fn(String) -> Path) -> Option<&Value> {
        self.document.value(&path(self.system.key().to_owned()))
    }

    /// The latest part of another system that means the same here.
    fn elsewhere<T>(
        &self,
        path: impl Fn(String) -> Path,
        read: impl Fn(&Value, Platform) -> Option<T>,
    ) -> Option<T> {
        let others = Platform::ALL.into_iter().filter(|it| *it != self.system);
        let found = others.filter_map(|system| {
            let entry = self.document.entries.get(&path(system.key().to_owned()))?;
            let value = read(entry.value.as_ref()?, system)?;
            Some((entry.at, value))
        });
        // The first of two with one time, on every computer.
        let latest = found.reduce(|one, two| if two.0 > one.0 { two } else { one });
        latest.map(|(_, value)| value)
    }

    fn own_or_portable(&self, path: impl Fn(String) -> Path) -> Option<Value> {
        let is_fine = |value: &Value, from| portable(value, from, self.system);
        self.own(&path).cloned().or_else(|| {
            self.elsewhere(&path, |value, from| {
                is_fine(value, from).then(|| value.clone())
            })
        })
    }

    /// What the services do that the user has not decided about here.
    fn apps(&self) -> Option<Value> {
        let path = |system| Path::Own(system, "apps".to_owned());
        self.own(path).cloned().or_else(|| {
            self.elsewhere(path, |value, from| {
                let all = value.as_object()?.iter();
                let kept = all.filter(|(_, chosen)| {
                    chosen.is_string() || portable(chosen, from, self.system)
                });
                let kept = kept.map(|(service, chosen)| (service.clone(), chosen.clone()));
                Some(Value::Object(kept.collect()))
            })
        })
    }

    fn mode(&self, id: &str) -> Option<Fields> {
        let mut fields = self
            .document
            .value(&Path::Mode(id.to_owned()))?
            .as_object()?
            .clone();
        let path = |system| Path::OwnMode(system, id.to_owned());
        for name in OWN_OF_MODE {
            let own = self.own(path).map(|own| own.get(name).cloned());
            let own = own.unwrap_or_else(|| {
                self.elsewhere(path, |value, from| {
                    let target = value.get(name)?;
                    portable(target, from, self.system).then(|| target.clone())
                })
            });
            if let Some(own) = own {
                fields.insert(name.to_owned(), own);
            }
        }
        fields.insert("id".to_owned(), id.into());
        Some(fields)
    }

    fn rule(&self, id: &str) -> Option<Fields> {
        let mut fields = self
            .document
            .value(&Path::Rule(id.to_owned()))?
            .as_object()?
            .clone();
        let path = |system| Path::OwnRule(system, id.to_owned());
        let has_own = |own: &Value| own.get("target").is_some();
        let own = self.own(path).filter(|own| has_own(own)).cloned();
        let own = own.or_else(|| {
            self.elsewhere(path, |value, from| {
                let has_apps = [SOURCES, EXCEPT_SOURCES].iter().any(|name| {
                    let list = value.get(name).and_then(Value::as_array);
                    list.is_some_and(|list| !list.is_empty())
                });
                let target = value.get("target")?;
                let is_fine = !has_apps && portable(target, from, self.system);
                is_fine.then(|| value.clone())
            })
        });
        let own = own.unwrap_or_else(|| json!({ "target": Target::Absent }));
        for (name, value) in own.as_object().cloned().unwrap_or_default() {
            if name == EXCEPT_SOURCES {
                let except = fields.entry(EXCEPT).or_insert_with(|| json!({}));
                if let Some(except) = except.as_object_mut() {
                    except.insert(SOURCES.to_owned(), value);
                }
            } else {
                fields.insert(name, value);
            }
        }
        fields.insert("id".to_owned(), id.into());
        let mut value = Value::Object(fields);
        give_confirmed(&mut value, self.allowed);
        // What nobody has allowed here does not run, and the switch says so.
        if serde_json::from_value::<Rule>(value.clone()).is_ok_and(|rule| rule.waits_for_consent())
        {
            value["enabled"] = false.into();
        }
        match value {
            Value::Object(fields) => Some(fields),
            _ => None,
        }
    }

    /// The settings of this computer in the form of its own file. `local` has
    /// what belongs to it alone.
    pub fn fields(&self, local: &Fields) -> Fields {
        let mut fields = Fields::new();
        for (path, entry) in &self.document.entries {
            let Some(value) = &entry.value else { continue };
            match path {
                Path::Field(section, name) => {
                    let there = fields.entry(section.clone()).or_insert_with(|| json!({}));
                    there[name.as_str()] = value.clone();
                }
                Path::Whole(name) => _ = fields.insert(name.clone(), value.clone()),
                _ => {}
            }
        }
        for name in OWN {
            let path = |system| Path::Own(system, name.to_owned());
            let value = match name {
                "primary" | "alternative" => self.own_or_portable(path),
                "apps" => self.apps(),
                _ => self.own(path).cloned(),
            };
            if let Some(mut value) = value {
                give_confirmed(&mut value, self.allowed);
                fields.insert(name.to_owned(), value);
            }
        }
        let list = |order: &Path, line: &dyn Fn(&str) -> Option<Fields>| -> Vec<Value> {
            let ids = self.document.order(order);
            let lines = ids.iter().filter_map(|id| line(id));
            lines.map(Value::Object).collect()
        };
        let mut modes = Value::Array(list(&Path::ModeOrder, &|id| self.mode(id)));
        give_confirmed(&mut modes, self.allowed);
        let rules = list(&Path::RuleOrder, &|id| self.rule(id));
        fields.insert("modes".to_owned(), modes);
        fields.insert("rules".to_owned(), Value::Array(rules));
        for (name, value) in local {
            fields.insert(name.clone(), value.clone());
        }
        fields
    }
}

/// Changes the document as the user has changed the settings on this system.
/// Only what differs from before counts. So a part that this version cannot
/// read stays as it is, and so does what this system took from another one.
pub fn apply(document: &mut Document, before: &Parts, after: &Parts, computer: &str, now: u64) {
    let mut set = |path: Path, value| document.set(path, value, computer, now);
    for path in before.keys().filter(|path| !after.contains_key(path)) {
        match path {
            // A deleted rule is gone on every system.
            Path::OwnRule(..) | Path::OwnMode(..) => {}
            Path::Rule(id) => {
                set(path.clone(), None);
                for system in Platform::ALL {
                    set(Path::OwnRule(system.key().to_owned(), id.clone()), None);
                }
            }
            Path::Mode(id) => {
                set(path.clone(), None);
                for system in Platform::ALL {
                    set(Path::OwnMode(system.key().to_owned(), id.clone()), None);
                }
            }
            path => set(path.clone(), None),
        }
    }
    for (path, value) in after {
        let old = before.get(path);
        if old == Some(value) {
            continue;
        }
        let there = document.value(path);
        let value = match (old, value, there) {
            (Some(Value::Object(old)), Value::Object(new), Some(Value::Object(there))) => {
                let mut there = there.clone();
                there.retain(|name, _| new.contains_key(name) || !old.contains_key(name));
                for (name, value) in new {
                    if old.get(name) != Some(value) {
                        there.insert(name.clone(), value.clone());
                    }
                }
                Value::Object(there)
            }
            // Somebody can have a line that this computer cannot read.
            (_, new, Some(there)) if matches!(path, Path::ModeOrder | Path::RuleOrder) => {
                interleave(Some(new), Some(there)).unwrap_or_else(|| new.clone())
            }
            _ => value.clone(),
        };
        document.set(path.clone(), Some(value), computer, now);
    }
    document.tidy();
}

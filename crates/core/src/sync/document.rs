//! The settings that several computers share, as single entries with a
//! version each, and the file they are in.
//!
//! A rule is one entry, and so is each option. An entry knows how often each
//! computer has changed it. So two states of the file can be merged in any
//! order and on any computer with the same result, and it shows whether two
//! changes were made one after the other or without knowing of each other.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::settings::SCHEMA_VERSION;
use crate::{say, word};

pub type Fields = Map<String, Value>;

/// The lists whose lines are entries of their own.
const MODES: &str = "modes";
const RULES: &str = "rules";
const SYSTEMS: &str = "systems";
const CHANGES: &str = "changes";
const VERSION: &str = "schema_version";
const ID: &str = "id";

/// What an entry is about.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Path {
    /// An option in a section, such as `clean` in `links`.
    Field(String, String),
    /// A part of the settings that is no section.
    Whole(String),
    /// The order of the modes, by their identities.
    ModeOrder,
    RuleOrder,
    Mode(String),
    /// A rule without what differs between the systems.
    Rule(String),
    /// A part that differs between the systems, by the key of the system.
    Own(String, String),
    /// The browsers of a mode on a system.
    OwnMode(String, String),
    /// The destination and the apps of a rule on a system.
    OwnRule(String, String),
}

fn escaped(text: &str) -> String {
    text.replace('%', "%25").replace('/', "%2F")
}

impl fmt::Display for Path {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<&str> = match self {
            Path::Field(section, field) => vec![section, field],
            Path::Whole(name) => vec![name],
            Path::ModeOrder => vec![MODES],
            Path::RuleOrder => vec![RULES],
            Path::Mode(id) => vec![MODES, id],
            Path::Rule(id) => vec![RULES, id],
            Path::Own(system, name) => vec![SYSTEMS, system, name],
            Path::OwnMode(system, id) => vec![SYSTEMS, system, MODES, id],
            Path::OwnRule(system, id) => vec![SYSTEMS, system, RULES, id],
        };
        let parts: Vec<String> = parts.into_iter().map(escaped).collect();
        formatter.write_str(&parts.join("/"))
    }
}

impl Path {
    fn read(text: &str) -> Option<Path> {
        let parts = text.split('/');
        let parts: Vec<String> = parts
            .map(|part| part.replace("%2F", "/").replace("%25", "%"))
            .collect();
        let own = |text: &String| text.clone();
        Some(match parts.as_slice() {
            [name] if name == MODES => Path::ModeOrder,
            [name] if name == RULES => Path::RuleOrder,
            [name] => Path::Whole(own(name)),
            [list, id] if list == MODES => Path::Mode(own(id)),
            [list, id] if list == RULES => Path::Rule(own(id)),
            [systems, system, list, id] if systems == SYSTEMS && list == MODES => {
                Path::OwnMode(own(system), own(id))
            }
            [systems, system, list, id] if systems == SYSTEMS && list == RULES => {
                Path::OwnRule(own(system), own(id))
            }
            [systems, system, name] if systems == SYSTEMS => Path::Own(own(system), own(name)),
            [section, field] if section != SYSTEMS => Path::Field(own(section), own(field)),
            _ => return None,
        })
    }

    /// The rule that the entry belongs to.
    fn rule(&self) -> Option<&str> {
        match self {
            Path::Rule(id) | Path::OwnRule(_, id) => Some(id),
            _ => None,
        }
    }
}

/// How often each computer has changed an entry.
pub type Counts = BTreeMap<String, u32>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    /// `None` for one that a computer has deleted. The others have to hear of
    /// that.
    pub value: Option<Value>,
    /// When it changed last, in milliseconds since 1970.
    pub at: u64,
    pub by: Counts,
}

/// The line about an entry in the file.
#[derive(Deserialize, Serialize)]
struct Change {
    #[serde(default)]
    at: u64,
    #[serde(default)]
    by: Counts,
}

/// Which of two versions knows of the other. `None` when neither does.
fn compare(one: &Counts, two: &Counts) -> Option<Ordering> {
    let count = |of: &Counts, computer: &String| of.get(computer).copied().unwrap_or(0);
    let all = || one.keys().chain(two.keys());
    let has_more = all().any(|it| count(one, it) > count(two, it));
    let has_less = all().any(|it| count(one, it) < count(two, it));
    match (has_more, has_less) {
        (false, false) => Some(Ordering::Equal),
        (true, false) => Some(Ordering::Greater),
        (false, true) => Some(Ordering::Less),
        (true, true) => None,
    }
}

fn join(one: &Counts, two: &Counts) -> Counts {
    let mut both = one.clone();
    for (computer, count) in two {
        let there = both.entry(computer.clone()).or_default();
        *there = (*there).max(*count);
    }
    both
}

impl Entry {
    /// The later one of two that do not know of each other. Every computer
    /// has to come to the same answer, so the clock is not enough.
    fn is_later(&self, other: &Entry) -> bool {
        // A change counts more than a deletion: nothing gets lost.
        let key = |entry: &Entry| {
            let text = entry.value.as_ref().map(Value::to_string);
            (entry.value.is_some(), entry.at, text, entry.by.clone())
        };
        key(self) > key(other)
    }
}

/// Something that two computers have changed without knowing of each other.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Conflict {
    /// The later change counts, and the other one is a rule of its own.
    Rule { name: String },
    /// The later change counts.
    Mode { name: String },
}

impl fmt::Display for Conflict {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Conflict::Rule { name } => {
                formatter.write_str(&say!("shared-rule-conflict", name = name))
            }
            Conflict::Mode { name } => {
                formatter.write_str(&say!("shared-mode-conflict", name = name))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Document {
    pub entries: BTreeMap<Path, Entry>,
    /// The version of the settings that a program has written it for.
    pub version: u32,
}

impl Default for Document {
    fn default() -> Document {
        Document {
            entries: BTreeMap::new(),
            version: SCHEMA_VERSION,
        }
    }
}

fn name_of(value: Option<&Value>) -> String {
    let name = value.and_then(|value| value.get("name"));
    name.and_then(Value::as_str).unwrap_or_default().to_owned()
}

impl Document {
    pub fn value(&self, path: &Path) -> Option<&Value> {
        self.entries.get(path)?.value.as_ref()
    }

    /// Changes an entry on this computer.
    pub fn set(&mut self, path: Path, value: Option<Value>, computer: &str, now: u64) {
        if self.value(&path) == value.as_ref() {
            return;
        }
        let entry = self.entries.entry(path).or_default();
        entry.value = value;
        // The clock of the other computer can be ahead.
        entry.at = now.max(entry.at + 1);
        *entry.by.entry(computer.to_owned()).or_default() += 1;
    }

    /// The identities in an order. One that the order does not have comes
    /// last.
    pub fn order(&self, of: &Path) -> Vec<String> {
        let wanted = |path: &Path| match (of, path) {
            (Path::ModeOrder, Path::Mode(id)) | (Path::RuleOrder, Path::Rule(id)) => {
                Some(id.clone())
            }
            _ => None,
        };
        let there = self.entries.iter();
        let there = there.filter(|(_, entry)| entry.value.is_some());
        let mut there: Vec<String> = there.filter_map(|(path, _)| wanted(path)).collect();
        let list = self.value(of).and_then(Value::as_array);
        let mut order = Vec::with_capacity(there.len());
        for id in list.into_iter().flatten().filter_map(Value::as_str) {
            if let Some(at) = there.iter().position(|other| other == id) {
                order.push(there.remove(at));
            }
        }
        order.append(&mut there);
        order
    }

    /// The orders have every line that is there, as the file has them.
    pub fn tidy(&mut self) {
        for path in [Path::ModeOrder, Path::RuleOrder] {
            let order = self.order(&path);
            let order = order.into_iter().map(Value::from).collect::<Vec<_>>();
            let value = Some(Value::Array(order)).filter(|order| *order != json!([]));
            if value.is_some() || self.entries.contains_key(&path) {
                self.entries.entry(path).or_default().value = value;
            }
        }
    }

    /// Deletions that every computer knows of by now.
    pub fn forget_old(&mut self, before: u64) {
        self.entries
            .retain(|_, entry| entry.value.is_some() || entry.at >= before);
    }

    /// Two computers can have one number, after somebody has moved all data to
    /// a new computer. Then two changes look like the same one, but they have
    /// two times. Here the changes of `old` that the other file has too become
    /// changes of `new`. Returns whether there were any.
    pub fn part_from_twin(&mut self, other: &Document, old: &str, new: &str) -> bool {
        let mut is_twin = false;
        for (path, entry) in &mut self.entries {
            let Some(there) = other.entries.get(path) else {
                continue;
            };
            let is_same = entry.by == there.by && entry.value != there.value;
            let Some(count) = entry.by.get_mut(old).filter(|_| is_same) else {
                continue;
            };
            if entry.at == there.at {
                continue;
            }
            is_twin = true;
            *count -= 1;
            entry.by.retain(|_, count| *count > 0);
            entry.by.insert(new.to_owned(), 1);
        }
        is_twin
    }

    /// Counts what somebody has changed in the file by hand. Such a change
    /// has no version, so it looks like one that `known` has. This computer
    /// speaks for them.
    pub fn count_changes_by_hand(&mut self, known: &Document, computer: &str, now: u64) {
        for (path, entry) in &mut self.entries {
            let Some(old) = known.entries.get(path) else {
                continue;
            };
            if entry.value != old.value && entry.by == old.by {
                entry.at = now.max(old.at + 1);
                *entry.by.entry(computer.to_owned()).or_default() += 1;
            }
        }
    }

    // The file.

    pub fn read(content: &[u8]) -> Result<Document, String> {
        let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(content);
        let mut fields: Fields = match serde_json::from_slice(content) {
            Ok(Value::Object(fields)) => fields,
            Ok(_) => return Err(say!("shared-not-object")),
            Err(error) => return Err(say!("shared-json", error = error.to_string())),
        };
        let version = fields.remove(VERSION).and_then(|value| value.as_u64());
        let version = version
            .and_then(|version| u32::try_from(version).ok())
            .filter(|version| *version > 0)
            .ok_or(word!("shared-no-version"))?;
        let mut document = Document {
            entries: BTreeMap::new(),
            version,
        };
        let mut add = |path: Path, value: Value| {
            let entry = Entry {
                value: Some(value),
                ..Entry::default()
            };
            document.entries.insert(path, entry);
        };
        let changes = fields.remove(CHANGES);
        for (list, order) in [(MODES, Path::ModeOrder), (RULES, Path::RuleOrder)] {
            let mut ids: Vec<Value> = Vec::new();
            let lines = match fields.remove(list) {
                Some(Value::Array(lines)) => lines,
                _ => Vec::new(),
            };
            for (at, line) in lines.into_iter().enumerate() {
                let Value::Object(mut line) = line else {
                    continue;
                };
                let id = line.remove(ID);
                let id = id.and_then(|id| Some(id.as_str()?.to_owned()));
                let id = id.unwrap_or_else(|| format!("{list}-line-{}", at + 1));
                // The first of two with one identity counts.
                if ids.iter().any(|other| *other == *id) {
                    continue;
                }
                if let Some(Value::Object(systems)) = line.remove(SYSTEMS) {
                    for (system, own) in systems {
                        add(own_path(list, system, id.clone()), own);
                    }
                }
                let path = match list {
                    MODES => Path::Mode(id.clone()),
                    _ => Path::Rule(id.clone()),
                };
                add(path, Value::Object(line));
                ids.push(id.into());
            }
            if !ids.is_empty() {
                add(order, Value::Array(ids));
            }
        }
        if let Some(Value::Object(systems)) = fields.remove(SYSTEMS) {
            for (system, own) in systems {
                if let Value::Object(own) = own {
                    for (name, value) in own {
                        add(Path::Own(system.clone(), name), value);
                    }
                }
            }
        }
        for (section, value) in fields {
            match value {
                Value::Object(options) => {
                    for (name, value) in options {
                        add(Path::Field(section.clone(), name), value);
                    }
                }
                value => add(Path::Whole(section), value),
            }
        }
        if let Some(Value::Object(changes)) = changes {
            for (path, change) in changes {
                let change = serde_json::from_value::<Change>(change);
                if let (Some(path), Ok(change)) = (Path::read(&path), change) {
                    let entry = document.entries.entry(path).or_default();
                    (entry.at, entry.by) = (change.at, change.by);
                }
            }
        }
        Ok(document)
    }

    /// The content of the file. The same settings always give the same text,
    /// so that a version control system shows what has changed.
    pub fn write(&self) -> Vec<u8> {
        /// The parts in the order in which somebody reads them.
        #[derive(Serialize)]
        struct File {
            schema_version: u32,
            #[serde(flatten)]
            sections: BTreeMap<String, Value>,
            #[serde(skip_serializing_if = "BTreeMap::is_empty")]
            systems: BTreeMap<String, Value>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            modes: Vec<Line>,
            #[serde(skip_serializing_if = "Vec::is_empty")]
            rules: Vec<Line>,
            changes: BTreeMap<String, Value>,
        }
        #[derive(Serialize)]
        struct Line {
            id: String,
            #[serde(skip_serializing_if = "Option::is_none")]
            name: Option<Value>,
            #[serde(flatten)]
            rest: Fields,
            #[serde(skip_serializing_if = "BTreeMap::is_empty")]
            systems: BTreeMap<String, Value>,
        }
        let mut sections: BTreeMap<String, Value> = BTreeMap::new();
        let mut systems: BTreeMap<String, Value> = BTreeMap::new();
        let mut changes = BTreeMap::new();
        let put = |into: &mut BTreeMap<String, Value>, name: &str, field: &str, value: &Value| {
            let there = into.entry(name.to_owned()).or_insert_with(|| json!({}));
            there[field] = value.clone();
        };
        for (path, entry) in &self.entries {
            let change = Change {
                at: entry.at,
                by: entry.by.clone(),
            };
            if entry.at > 0 || !entry.by.is_empty() {
                changes.insert(path.to_string(), json!(change));
            }
            let Some(value) = &entry.value else { continue };
            match path {
                Path::Field(section, field) => put(&mut sections, section, field, value),
                Path::Own(system, name) => put(&mut systems, system, name, value),
                Path::Whole(name) => _ = sections.insert(name.clone(), value.clone()),
                _ => {}
            }
        }
        let lines = |order: &Path, list: &str| -> Vec<Line> {
            let line = |id: String| {
                let path = match list {
                    MODES => Path::Mode(id.clone()),
                    _ => Path::Rule(id.clone()),
                };
                let value = self.value(&path).cloned();
                let mut rest = match value {
                    Some(Value::Object(fields)) => fields,
                    _ => Fields::new(),
                };
                let own = self.entries.iter().filter_map(|(path, entry)| {
                    let (system, of) = match path {
                        Path::OwnMode(system, of) if list == MODES => (system, of),
                        Path::OwnRule(system, of) if list == RULES => (system, of),
                        _ => return None,
                    };
                    let value = entry.value.clone().filter(|_| *of == id)?;
                    Some((system.clone(), value))
                });
                let systems = own.collect();
                Line {
                    name: rest.remove("name"),
                    rest,
                    systems,
                    id,
                }
            };
            self.order(order).into_iter().map(line).collect()
        };
        let file = File {
            schema_version: self.version,
            sections,
            systems,
            modes: lines(&Path::ModeOrder, MODES),
            rules: lines(&Path::RuleOrder, RULES),
            changes,
        };
        let mut content =
            serde_json::to_vec_pretty(&file).expect("settings are strings, numbers and lists");
        content.push(b'\n');
        content
    }

    // Two states of the file.

    /// Everything that the two have. What only one of them has changed counts
    /// as it is there. Returns what both have changed without knowing of each
    /// other. The other order gives the same.
    pub fn merge(mut self, mut other: Document) -> (Document, Vec<Conflict>) {
        separate(&mut self, &mut other);
        let mut conflicts = Vec::new();
        let mut merged = Document {
            entries: BTreeMap::new(),
            version: self.version.max(other.version),
        };
        let mut both: Vec<Path> = self.entries.keys().cloned().collect();
        both.extend(other.entries.keys().cloned());
        both.sort();
        both.dedup();
        let nothing = Entry::default();
        // The state whose rule lost, for each rule that both have changed.
        let mut lost: BTreeMap<String, bool> = BTreeMap::new();
        for path in both {
            let one = self.entries.get(&path);
            let two = other.entries.get(&path);
            let (Some(one), Some(two)) = (one, two) else {
                let only = one.or(two).unwrap_or(&nothing);
                merged.entries.insert(path, only.clone());
                continue;
            };
            let by = join(&one.by, &two.by);
            let first = match compare(&one.by, &two.by) {
                _ if one.value == two.value => true,
                Some(Ordering::Greater) => true,
                Some(Ordering::Less) => false,
                Some(Ordering::Equal) => one.is_later(two),
                None => {
                    let first = one.is_later(two);
                    match &path {
                        Path::Mode(_) => {
                            let winner = if first { one } else { two };
                            let name = name_of(winner.value.as_ref());
                            conflicts.push(Conflict::Mode { name });
                        }
                        path => {
                            let has_lost = one.value.is_some() && two.value.is_some();
                            if let Some(id) = path.rule().filter(|_| has_lost) {
                                // The part that all systems share says which
                                // of the two is the copy.
                                lost.entry(id.to_owned()).or_insert(first);
                            }
                        }
                    }
                    first
                }
            };
            let (winner, loser) = if first { (one, two) } else { (two, one) };
            let value = match (&path, compare(&one.by, &two.by)) {
                (Path::ModeOrder | Path::RuleOrder, None) => {
                    interleave(winner.value.as_ref(), loser.value.as_ref())
                }
                _ => winner.value.clone(),
            };
            let at = one.at.max(two.at);
            merged.entries.insert(path, Entry { value, at, by });
        }
        for (id, second) in lost {
            let from = if second { &other } else { &self };
            if let Some(name) = merged.keep_copy(&id, from) {
                conflicts.push(Conflict::Rule { name });
            }
        }
        merged.tidy();
        conflicts.sort();
        conflicts.dedup();
        (merged, conflicts)
    }

    /// Adds the rule as another state has it, switched off and below the one
    /// that counts. Returns the name of the rule, or `None` when the copy says
    /// nothing new or is there already.
    fn keep_copy(&mut self, id: &str, from: &Document) -> Option<String> {
        let of_rule = |document: &Document| -> BTreeMap<Path, Value> {
            let all = document.entries.iter();
            all.filter(|(path, _)| path.rule() == Some(id))
                .filter_map(|(path, entry)| Some((path.clone(), entry.value.clone()?)))
                .collect()
        };
        let old = of_rule(from);
        if old == of_rule(self) {
            return None;
        }
        // Every computer has to give it the same identity.
        let path = Path::Rule(id.to_owned());
        let entry = from.entries.get(&path)?;
        let own = from.entries.iter();
        let own = own.filter(|(path, _)| path.rule() == Some(id));
        let sum: u32 = own.flat_map(|(_, entry)| entry.by.values()).sum();
        let last = entry.by.keys().next_back().cloned().unwrap_or_default();
        let copy = format!("{id}-{last}-{sum}");
        if self.entries.contains_key(&Path::Rule(copy.clone())) {
            return None;
        }
        let name = name_of(entry.value.as_ref());
        for (path, mut value) in old {
            let path = match path {
                Path::OwnRule(system, _) => Path::OwnRule(system, copy.clone()),
                _ => {
                    // A shared copy needs the same name on both computers, even
                    // when the people using them speak different languages.
                    value["name"] =
                        crate::text::english(|| say!("shared-rule-copy", name = &name)).into();
                    value["enabled"] = false.into();
                    Path::Rule(copy.clone())
                }
            };
            let entry = Entry {
                value: Some(value),
                at: entry.at,
                by: entry.by.clone(),
            };
            self.entries.insert(path, entry);
        }
        let mut order = self.order(&Path::RuleOrder);
        order.retain(|other| *other != copy);
        let at = order.iter().position(|other| other == id);
        order.insert(at.map_or(order.len(), |at| at + 1), copy);
        let order = Value::Array(order.into_iter().map(Value::from).collect());
        self.entries.entry(Path::RuleOrder).or_default().value = Some(order);
        Some(name)
    }
}

fn own_path(list: &str, system: String, id: String) -> Path {
    match list {
        MODES => Path::OwnMode(system, id),
        _ => Path::OwnRule(system, id),
    }
}

/// Two computers can give two new rules the same identity. These are two
/// rules, and the later one gets another identity. It is the same one on every
/// computer.
fn separate(one: &mut Document, two: &mut Document) {
    let both: Vec<Path> = one
        .entries
        .keys()
        .filter(|path| matches!(path, Path::Mode(_) | Path::Rule(_)))
        .filter(|path| two.entries.contains_key(path))
        .cloned()
        .collect();
    for path in both {
        let (first, second) = (&one.entries[&path], &two.entries[&path]);
        let is_new = |entry: &Entry| !entry.by.is_empty();
        let has_common = first.by.keys().any(|it| second.by.contains_key(it));
        let is_same = first.value == second.value;
        if is_same || has_common || !is_new(first) || !is_new(second) {
            continue;
        }
        let (Some(_), Some(_)) = (&first.value, &second.value) else {
            continue;
        };
        let first_is_later = first.is_later(second);
        let (Path::Mode(id) | Path::Rule(id)) = &path else {
            continue;
        };
        let id = id.clone();
        let later = if first_is_later { &mut *one } else { &mut *two };
        let computer = later.entries[&path].by.keys().next().cloned();
        let new = format!("{id}-{}", computer.unwrap_or_default());
        rename(later, &path, &id, &new);
    }
}

fn rename(document: &mut Document, path: &Path, id: &str, new: &str) {
    let is_mode = matches!(path, Path::Mode(_));
    let entries = std::mem::take(&mut document.entries);
    let replaced = |text: &Value| match text.as_str() == Some(id) {
        true => Value::from(new),
        false => text.clone(),
    };
    let in_list = |value: &mut Value| {
        if let Some(list) = value.as_array_mut() {
            *list = list.iter().map(replaced).collect();
        }
    };
    let order = if is_mode {
        Path::ModeOrder
    } else {
        Path::RuleOrder
    };
    for (mut path, mut entry) in entries {
        match &mut path {
            Path::Mode(own) | Path::OwnMode(_, own) if is_mode && own == id => {
                new.clone_into(own);
            }
            Path::Rule(own) | Path::OwnRule(_, own) if !is_mode && own == id => {
                new.clone_into(own);
            }
            Path::Rule(_) if is_mode => {
                let modes = entry.value.as_mut().and_then(|rule| rule.get_mut(MODES));
                if let Some(modes) = modes {
                    in_list(modes);
                }
            }
            _ => {}
        }
        if path == order
            && let Some(value) = &mut entry.value
        {
            in_list(value);
        }
        document.entries.insert(path, entry);
    }
}

/// The first order, with what only the second one has behind the line that it
/// is behind there.
pub fn interleave(first: Option<&Value>, second: Option<&Value>) -> Option<Value> {
    let list = |value: Option<&Value>| value.and_then(Value::as_array).cloned();
    let (Some(mut all), Some(others)) = (list(first), list(second)) else {
        return first.or(second).cloned();
    };
    let mut before: Option<&Value> = None;
    for id in &others {
        if !all.contains(id) {
            let at = before.and_then(|before| all.iter().position(|other| other == before));
            all.insert(at.map_or(0, |at| at + 1), id.clone());
        }
        before = Some(id);
    }
    Some(Value::Array(all))
}

//! Rules and settings that an organization sets on its computers.
//!
//! A management tool puts them where each system keeps such things, and the
//! store reads them as [`Record::Managed`]. They lie over the settings of the
//! user, which stay as they are: when the organization takes its settings
//! back, the user has the own ones again. `docs/managed-settings.md` is for
//! administrators.

pub mod templates;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::ports::{Record, Store};
use crate::rules::Rule;
use crate::settings::{self, FileState, Settings};
use crate::target::Target;
use crate::{say, word};

/// What the user can be kept from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Permission {
    /// The script for every link and those of rules.
    Scripts,
    /// Programs and shortcuts that a rule runs.
    Automations,
    /// Arguments that a rule or a browser of the list starts with.
    LaunchArguments,
    /// The question to a shortening service.
    Expansion,
    /// The history, and the last choice for a site.
    History,
    /// Settings in a folder for several computers.
    SettingsFolder,
}

impl Permission {
    /// The options that are off without it.
    const fn options(self) -> &'static [&'static str] {
        match self {
            Permission::Scripts => &["links.run_script"],
            Permission::Expansion => &["links.expand"],
            Permission::History => &["history.keep", "picker.last_choice"],
            Permission::Automations | Permission::LaunchArguments | Permission::SettingsFolder => {
                &[]
            }
        }
    }
}

/// What the value of a policy is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Text,
    /// A list or an object. Where a system stores texts only, it is JSON in a
    /// text.
    Json,
    /// Yes, unless the organization says no.
    Allowed(Permission),
}

/// One thing that an organization can set.
#[derive(Clone, Copy, Debug)]
pub struct Policy {
    /// The same on every system.
    pub name: &'static str,
    pub kind: Kind,
    pub title: &'static str,
    pub help: &'static str,
}

const ORGANIZATION: &str = "Organization";
const RULES: &str = "Rules";
const SETTINGS: &str = "Settings";
const RECOMMENDED: &str = "Recommended";

/// Every policy. The template for Windows and the table in the documentation
/// are made from it.
pub const POLICIES: [Policy; 10] = [
    Policy {
        name: ORGANIZATION,
        kind: Kind::Text,
        title: "Name of the organization",
        help: "Viareto shows this name beside everything that the organization has set.",
    },
    Policy {
        name: RULES,
        kind: Kind::Json,
        title: "Rules of the organization",
        help: "A list of rules in the format of the settings file. They come before the rules of the user, who sees them and cannot change them. A rule needs no \"id\".",
    },
    Policy {
        name: SETTINGS,
        kind: Kind::Json,
        title: "Settings that the user cannot change",
        help: "An object with parts of the settings file, such as {\"links\": {\"open_protected\": true}}. Every option in it is locked. The other options stay with the user.",
    },
    Policy {
        name: RECOMMENDED,
        kind: Kind::Json,
        title: "Settings that the user can change",
        help: "An object like the one for locked settings. It takes the place of Viareto's own defaults, until the user chooses something else.",
    },
    Policy {
        name: "AllowScripts",
        kind: Kind::Allowed(Permission::Scripts),
        title: "Allow scripts",
        help: "When this is off, the script for every link and the scripts in rules of the user do not run.",
    },
    Policy {
        name: "AllowAutomations",
        kind: Kind::Allowed(Permission::Automations),
        title: "Allow automations",
        help: "When this is off, a rule of the user cannot run a program, a script file or a shortcut. Its links open in the primary browser.",
    },
    Policy {
        name: "AllowLaunchArguments",
        kind: Kind::Allowed(Permission::LaunchArguments),
        title: "Allow launch arguments",
        help: "When this is off, browsers start without the arguments that the user has given them, and without those in rules of the user.",
    },
    Policy {
        name: "AllowExpansion",
        kind: Kind::Allowed(Permission::Expansion),
        title: "Allow the expansion of shortened links",
        help: "When this is off, Viareto asks no shortening service where a link leads. It then makes no network request at all.",
    },
    Policy {
        name: "AllowHistory",
        kind: Kind::Allowed(Permission::History),
        title: "Allow the history",
        help: "When this is off, Viareto keeps no history of opened links and does not remember the last choice for a site.",
    },
    Policy {
        name: "AllowSettingsFolder",
        kind: Kind::Allowed(Permission::SettingsFolder),
        title: "Allow settings in a shared folder",
        help: "When this is off, the user cannot keep the settings in a folder for several computers.",
    },
];

/// Parts of the settings that have one value.
const WHOLE: [&str; 4] = ["primary", "alternative", "alternative_key", "browsers"];
/// Those with an option for each entry.
const SECTIONS: [&str; 9] = [
    "picker",
    "tray",
    "default_browser",
    "notices",
    "links",
    "clipboard",
    "shortcuts",
    "history",
    "apps",
];

/// Each option by its path, such as `links.expand`.
type Options = BTreeMap<String, Value>;

/// Everything that the organization has set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Managed {
    organization: Option<String>,
    rules: Vec<Rule>,
    locked: Options,
    recommended: Options,
    forbidden: Vec<Permission>,
    /// What this version does not know. The rest counts.
    pub unknown: Vec<String>,
}

fn at<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    match path.split_once('.') {
        Some((section, option)) => value.get(section)?.get(option),
        None => value.get(path),
    }
}

/// `None` leaves out what has no value.
fn put(value: &mut Value, path: &str, new: Option<Value>) {
    let (section, option) = path.split_once('.').unwrap_or(("", path));
    let place = match section {
        "" => value,
        section => {
            if !value[section].is_object() {
                value[section] = Value::Object(Map::new());
            }
            &mut value[section]
        }
    };
    let Some(place) = place.as_object_mut() else {
        return;
    };
    match new {
        Some(new) => _ = place.insert(option.to_owned(), new),
        None => _ = place.remove(option),
    }
}

fn as_value(settings: &Settings) -> Value {
    let content = settings::write(settings);
    serde_json::from_slice(&content).expect("the settings have just been written")
}

fn from_value(value: &Value) -> settings::Loaded {
    settings::read(value.to_string().as_bytes())
}

/// The options in a policy, and the names that this version does not know.
fn options(name: &str, value: Value) -> Result<(Options, Vec<String>), String> {
    let Value::Object(fields) = value else {
        return Err(say!("policy-not-object", name = name));
    };
    let mut options = Options::new();
    let mut unknown = Vec::new();
    let defaults = as_value(&Settings::default());
    for (section, value) in fields {
        if WHOLE.contains(&section.as_str()) {
            options.insert(section, value);
            continue;
        }
        if !SECTIONS.contains(&section.as_str()) {
            unknown.push(say!("policy-section", name = name, section = section));
            continue;
        }
        let Value::Object(fields) = value else {
            return Err(say!(
                "policy-section-object",
                name = name,
                section = section
            ));
        };
        for (option, value) in fields {
            let path = format!("{section}.{option}");
            // These have no default for each name.
            let is_free = ["apps", "shortcuts"].contains(&section.as_str());
            if is_free || at(&defaults, &path).is_some() {
                options.insert(path, value);
            } else {
                unknown.push(say!("policy-section", name = name, section = path));
            }
        }
    }
    let mut all = defaults;
    for (path, value) in &options {
        put(&mut all, path, Some(value.clone()));
    }
    match from_value(&all).state {
        FileState::Damaged { problems } => Err(say!(
            "policy-problems",
            name = name,
            problems = problems.join(word!("list-semicolon"))
        )),
        _ => Ok((options, unknown)),
    }
}

/// The rules, with the ones that only another version can use.
fn rules(value: Value) -> Result<(Vec<Rule>, Vec<String>), String> {
    let Value::Array(lines) = value else {
        return Err(say!("policy-not-list", rules = RULES));
    };
    let mut unknown = Vec::new();
    let mut rules = Vec::with_capacity(lines.len());
    for (index, mut line) in lines.into_iter().enumerate() {
        let number = index + 1;
        if let Some(line) = line.as_object_mut() {
            line.insert("id".to_owned(), format!("managed/{number}").into());
        }
        let mut rule: Rule = serde_json::from_value(line).map_err(|error| {
            say!(
                "policy-rule-error",
                rules = RULES,
                number = number,
                error = error.to_string()
            )
        })?;
        rule.managed = true;
        // Whoever can write here can start programs on the computer anyway.
        rule.launch.confirmed = true;
        if let Target::Automation(automation) = &mut rule.target {
            automation.confirmed = true;
        }
        if !rule.modes.is_empty() {
            return Err(say!("policy-rule-modes", rules = RULES, number = number));
        }
        if rule.is_of_another_version() || matches!(rule.target, Target::Unknown(_)) {
            unknown.push(say!(
                "policy-rule-unknown",
                rules = RULES,
                number = number,
                name = &rule.name
            ));
        } else if let Some(problem) = rule.problems().first() {
            return Err(say!(
                "policy-rule-error",
                rules = RULES,
                number = number,
                error = problem.to_string()
            ));
        }
        rules.push(rule);
    }
    Ok((rules, unknown))
}

/// Windows has texts and numbers only.
fn unpacked(name: &str, value: Value) -> Result<Value, String> {
    match value {
        Value::String(text) => serde_json::from_str(&text)
            .map_err(|error| say!("policy-invalid", name = name, error = error.to_string())),
        value => Ok(value),
    }
}

fn is_yes(name: &str, value: &Value) -> Result<bool, String> {
    match (value.as_bool(), value.as_u64()) {
        (Some(yes), _) => Ok(yes),
        (_, Some(number)) if number <= 1 => Ok(number == 1),
        _ => Err(say!("policy-boolean", name = name)),
    }
}

impl Managed {
    /// Reads all policies. A mistake in one makes all of them useless: half
    /// the rules of an organization can be worse than none.
    pub fn parse(content: &[u8]) -> Result<Managed, String> {
        let fields: Map<String, Value> = serde_json::from_slice(content)
            .map_err(|error| say!("policy-json", error = error.to_string()))?;
        let mut managed = Managed::default();
        for (name, value) in fields {
            let Some(policy) = POLICIES.iter().find(|policy| policy.name == name) else {
                managed.unknown.push(name);
                continue;
            };
            match (policy.kind, policy.name) {
                (Kind::Text, _) => {
                    let text = value
                        .as_str()
                        .ok_or_else(|| say!("policy-text", name = &name))?;
                    let text = text.trim();
                    managed.organization = (!text.is_empty()).then(|| text.to_owned());
                }
                (Kind::Allowed(permission), _) => {
                    if !is_yes(&name, &value)? {
                        managed.forbidden.push(permission);
                    }
                }
                (Kind::Json, RULES) => {
                    let (rules, unknown) = rules(unpacked(&name, value)?)?;
                    managed.rules = rules;
                    managed.unknown.extend(unknown);
                }
                (Kind::Json, _) => {
                    let (options, unknown) = options(&name, unpacked(&name, value)?)?;
                    managed.unknown.extend(unknown);
                    match policy.name {
                        SETTINGS => managed.locked = options,
                        _ => managed.recommended = options,
                    }
                }
            }
        }
        for permission in &managed.forbidden {
            // The script of the organization itself is no script of the user.
            let is_own = *permission == Permission::Scripts && managed.is_locked("links.script");
            for option in permission.options().iter().filter(|_| !is_own) {
                managed.locked.insert((*option).to_owned(), false.into());
            }
        }
        let locked = &managed.locked;
        managed
            .recommended
            .retain(|path, _| !locked.contains_key(path));
        Ok(managed)
    }

    /// Who has set all this, for a sentence.
    pub fn organization(&self) -> &str {
        self.organization
            .as_deref()
            .unwrap_or(word!("route-organization"))
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// How many options the user cannot change.
    pub fn locked(&self) -> usize {
        self.locked.len()
    }

    /// The options that the user cannot change, and those with a
    /// recommendation, with their values.
    pub fn options(&self) -> [&BTreeMap<String, Value>; 2] {
        [&self.locked, &self.recommended]
    }

    /// What the user may not do, by the names of the policies.
    pub fn forbidden(&self) -> impl Iterator<Item = &'static str> {
        POLICIES.iter().filter_map(|policy| match policy.kind {
            Kind::Allowed(permission) if !self.allows(permission) => Some(policy.name),
            _ => None,
        })
    }

    pub fn allows(&self, permission: Permission) -> bool {
        !self.forbidden.contains(&permission)
    }

    fn is_locked(&self, path: &str) -> bool {
        self.locked.contains_key(path)
    }

    /// The settings that count, over those of the user.
    pub fn over(self: &Arc<Managed>, own: &Settings) -> Settings {
        let mut value = as_value(own);
        let defaults = as_value(&Settings::default());
        for (path, recommended) in &self.recommended {
            let is_chosen = at(&value, path) != at(&defaults, path);
            if !is_chosen && !own.chosen.contains(path) {
                put(&mut value, path, Some(recommended.clone()));
            }
        }
        for (path, locked) in &self.locked {
            put(&mut value, path, Some(locked.clone()));
        }
        let mut settings = from_value(&value).settings;
        let mut rules = self.rules.clone();
        rules.append(&mut settings.rules);
        settings.rules = rules;
        settings.managed = Some(Arc::clone(self));
        settings
    }

    /// The settings of the user after a change of the ones that count. A
    /// change of something that the organization has set is refused.
    pub fn under(
        &self,
        own: &Settings,
        before: &Settings,
        after: &Settings,
    ) -> Result<Settings, Refused> {
        let refused = |what: String| Refused {
            what,
            by: self.organization().to_owned(),
        };
        for rule in &self.rules {
            if !after.rules.contains(rule) {
                return Err(refused(say!("policy-rule", name = &rule.name)));
            }
        }
        let (own_value, old, new) = (as_value(own), as_value(before), as_value(after));
        for path in self.locked.keys() {
            if at(&old, path) != at(&new, path) {
                return Err(refused(format!("“{path}”")));
            }
        }
        let mut value = new.clone();
        let mut chosen = after.chosen.clone();
        for path in self.locked.keys().chain(self.recommended.keys()) {
            if at(&old, path) == at(&new, path) {
                put(&mut value, path, at(&own_value, path).cloned());
            } else {
                chosen.insert(path.clone());
            }
        }
        let mut settings = from_value(&value).settings;
        let rules = after.rules.iter().filter(|rule| !rule.managed);
        settings.rules = rules.cloned().collect();
        settings.chosen = chosen;
        Ok(settings)
    }
}

/// The user, or a program, wanted to change what the organization has set.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refused {
    pub what: String,
    pub by: String,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&say!("policy-refused", what = &self.what, by = &self.by))
    }
}

impl std::error::Error for Refused {}

/// What the organization has set on this computer, if it has.
pub fn read(store: &(impl Store + ?Sized)) -> Result<Option<Arc<Managed>>, String> {
    let content = store.read(Record::Managed);
    let Some(content) = content.map_err(|error| error.to_string())? else {
        return Ok(None);
    };
    Managed::parse(&content).map(|managed| Some(Arc::new(managed)))
}

/// The settings that count, when these are the ones of the user. Without a
/// readable layer they are the same.
pub fn over(store: &(impl Store + ?Sized), own: Settings) -> Settings {
    match read(store) {
        Ok(Some(managed)) => managed.over(&own),
        Ok(None) | Err(_) => own,
    }
}

impl Settings {
    /// Whether the user cannot change this option, such as `links.expand`.
    pub fn is_locked(&self, path: &str) -> bool {
        let managed = self.managed.as_ref();
        managed.is_some_and(|managed| managed.is_locked(path))
    }

    /// Whether the organization, if there is one, lets the user do this.
    pub fn allows(&self, permission: Permission) -> bool {
        let managed = self.managed.as_ref();
        managed.is_none_or(|managed| managed.allows(permission))
    }

    /// Who manages these settings, for a sentence.
    pub fn managed_by(&self) -> Option<&str> {
        Some(self.managed.as_ref()?.organization())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ports::fake::FakeStore;
    use crate::rules::{Matcher, MatcherKind};
    use crate::settings::{SettingsFile, UpdateError, Use};

    fn work() -> Value {
        json!({
            "name": "Intranet",
            "matchers": [{ "type": "domain", "values": ["corp.example"] }],
            "target": { "type": "browser", "browser": "chrome", "profile": "Work" },
        })
    }

    fn own_rule(name: &str) -> Rule {
        let mut rule = Rule::new("", name, Target::Prompt);
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["own.example"])];
        rule
    }

    fn store(own: &Settings, managed: &Value) -> FakeStore {
        let store = FakeStore::default();
        store
            .replace(Record::Settings, &settings::write(own))
            .unwrap();
        organize(&store, managed);
        store
    }

    fn organize(store: &FakeStore, managed: &Value) {
        let content = managed.to_string().into_bytes();
        store.replace(Record::Managed, &content).unwrap();
    }

    fn open(own: &Settings, managed: &Value) -> SettingsFile<FakeStore> {
        let (file, message) = SettingsFile::open(store(own, managed));
        assert_eq!(message, None);
        file
    }

    fn names(settings: &Settings) -> Vec<&str> {
        settings
            .rules
            .iter()
            .map(|rule| rule.name.as_str())
            .collect()
    }

    #[test]
    fn the_layer_lies_over_the_settings_and_goes_again() {
        let mut own = Settings::default();
        own.links.clean = false;
        own.rules = vec![own_rule("Mine")];
        let layer = json!({
            "Organization": "Example Corp",
            "Rules": [work()],
            "Settings": { "links": { "clean": true, "open_protected": true }, "primary": { "type": "prompt" } },
        });
        let mut file = open(&own, &layer);
        let settings = file.settings();
        assert_eq!(names(settings), ["Intranet", "Mine"]);
        assert!(settings.rules[0].managed && !settings.rules[1].managed);
        assert!(settings.links.clean && settings.links.open_protected);
        assert_eq!(settings.primary, Some(Target::Prompt));
        assert!(settings.is_locked("links.clean") && !settings.is_locked("links.https"));
        assert_eq!(settings.managed_by(), Some("Example Corp"));

        // The rest belongs to the user, and nothing of the layer gets into
        // the file.
        file.update(|settings| settings.links.https = true).unwrap();
        assert!(file.settings().links.https && file.settings().links.clean);
        let content = file.store().content(Record::Settings).unwrap();
        for word in ["Intranet", "managed", "Example"] {
            assert!(!content.contains(word), "{content}");
        }
        file.store().remove(Record::Managed).unwrap();
        assert!(file.refresh().0);
        let settings = file.settings();
        assert!(!settings.links.clean && settings.links.https);
        assert_eq!(
            (names(settings), settings.primary.clone()),
            (vec!["Mine"], None)
        );
        assert!(settings.managed.is_none());
    }

    #[test]
    fn what_the_organization_has_set_cannot_change() {
        let mut own = Settings {
            rules: vec![own_rule("A"), own_rule("B")],
            ..Settings::default()
        };
        own.rules[1].id = "b".to_owned();
        let layer = json!({
            "Rules": [work()],
            "Settings": { "links": { "expand": false }, "apps": { "zoom": "off" } },
        });
        let mut file = open(&own, &layer);
        let before = file.settings().clone();
        type Change = fn(&mut Settings);
        let refused: [(Change, &str); 6] = [
            (|settings| settings.links.expand = true, "links.expand"),
            (
                |settings| _ = settings.apps.insert("zoom".to_owned(), Use::App),
                "apps.zoom",
            ),
            (|settings| _ = settings.apps.remove("zoom"), "apps.zoom"),
            (|settings| _ = settings.rules.remove(0), "Intranet"),
            (|settings| settings.rules[0].enabled = false, "Intranet"),
            (|settings| settings.rules[0].name.push('!'), "Intranet"),
        ];
        for (change, what) in refused {
            let why = file.update(change).unwrap_err();
            assert!(matches!(why, UpdateError::Managed(_)), "{why}");
            let why = why.to_string();
            assert!(
                why.contains(what) && why.contains("your organization"),
                "{why}"
            );
            assert_eq!(*file.settings(), before);
        }
        // The order among the own ones can change, and a managed rule is the
        // first one again.
        file.update(|settings| settings.rules.reverse()).unwrap();
        assert_eq!(names(file.settings()), ["Intranet", "B", "A"]);
        // Nobody becomes managed by saying so.
        file.update(|settings| {
            let mut rule = own_rule("Fake");
            rule.managed = true;
            settings.rules.push(rule);
        })
        .unwrap();
        assert_eq!(names(file.settings()), ["Intranet", "B", "A"]);
    }

    #[test]
    fn a_recommendation_counts_until_the_user_chooses() {
        let mut own = Settings::default();
        own.picker.running_only = true;
        let layer = json!({ "Recommended": {
            "links": { "clean": false, "https": true },
            "picker": { "running_only": false },
        }});
        let mut file = open(&own, &layer);
        let links = &file.settings().links;
        assert!(!links.clean && links.https);
        assert!(
            file.settings().picker.running_only,
            "the user has chosen it before"
        );
        assert!(!file.settings().is_locked("links.clean"));
        // The choice is the same as the default of Viareto, and it counts.
        file.update(|settings| settings.links.clean = true).unwrap();
        assert!(file.settings().links.clean);
        file.update(|settings| settings.links.unwrap = false)
            .unwrap();
        let (again, _) = SettingsFile::open(file.store().clone());
        assert!(again.settings().links.clean && again.settings().links.https);
        // Without the recommendation it is Viareto's default again.
        file.store().remove(Record::Managed).unwrap();
        file.refresh();
        assert!(!file.settings().links.https);
    }

    #[test]
    fn what_is_not_allowed_is_off() {
        let mut own = Settings::default();
        own.links.run_script = true;
        own.history.keep = true;
        let layer = |value: &str| {
            let mut layer = json!({ "Settings": { "links": { "expand": true } } });
            for policy in POLICIES {
                if let Kind::Allowed(_) = policy.kind {
                    layer[policy.name] = serde_json::from_str(value).unwrap();
                }
            }
            layer
        };
        for no in ["false", "0"] {
            let file = open(&own, &layer(no));
            let settings = file.settings();
            assert!(!settings.links.run_script && !settings.links.expand);
            assert!(!settings.history.keep && settings.is_locked("picker.last_choice"));
            assert!(!settings.allows(Permission::Automations));
        }
        for yes in ["true", "1"] {
            let file = open(&own, &layer(yes));
            assert!(file.settings().links.run_script && file.settings().history.keep);
            assert!(file.settings().allows(Permission::Automations));
        }
    }

    #[test]
    fn a_layer_with_a_mistake_counts_nowhere() {
        let mut own = Settings::default();
        own.links.https = true;
        let bad_rule = |field: &str, value: Value| {
            let mut rule = work();
            rule[field] = value;
            json!({ "Rules": [work(), rule] })
        };
        for layer in [
            json!([]),
            json!({ "Rules": "{ half" }),
            json!({ "Rules": {} }),
            json!({ "Rules": [3] }),
            bad_rule("matchers", json!([])),
            bad_rule("matchers", json!([{ "type": "regex", "values": ["("] }])),
            bad_rule("modes", json!(["mode-1"])),
            bad_rule("name", json!(null)),
            json!({ "Settings": { "links": { "expand": "never" } } }),
            json!({ "Settings": { "links": false } }),
            json!({ "Settings": [] }),
            json!({ "Organization": 3 }),
            json!({ "AllowScripts": "no" }),
            json!({ "AllowScripts": 2 }),
            json!({ "Organization": "Example Corp", "Rules": [work()], "AllowHistory": null }),
        ] {
            let (mut file, message) = SettingsFile::open(store(&own, &layer));
            let message = message.unwrap_or_else(|| panic!("{layer} is fine"));
            assert!(message.contains("does not count"), "{message}");
            assert_eq!(*file.settings(), own, "{layer}");
            file.update(|settings| settings.links.clean = false)
                .unwrap();
            assert!(!file.settings().links.clean);
        }
    }

    #[test]
    fn a_newer_policy_leaves_the_others_alone() {
        let mut newer = work();
        newer["matchers"] = json!([{ "type": "moon-phase", "values": ["full"] }]);
        let layer = json!({
            "AllowTeleport": false,
            "Rules": [work(), newer],
            "Settings": { "links": { "teleport": true, "clean": false }, "moon": {} },
        });
        let managed = Managed::parse(layer.to_string().as_bytes()).unwrap();
        assert_eq!((managed.rules().len(), managed.locked()), (2, 1));
        assert_eq!(managed.unknown.len(), 4, "{:?}", managed.unknown);
    }

    #[test]
    fn windows_has_texts_and_numbers() {
        let layer = json!({
            "Organization": " Example Corp ",
            "Rules": json!([work()]).to_string(),
            "Settings": "{\n  \"links\": { \"clean\": false }\n}",
            "AllowScripts": 0,
        });
        let managed = Managed::parse(layer.to_string().as_bytes()).unwrap();
        assert_eq!(managed.organization(), "Example Corp");
        assert_eq!((managed.rules().len(), managed.locked()), (1, 2));
    }

    #[test]
    fn a_managed_primary_browser_counts_in_every_mode() {
        use std::time::{Duration, UNIX_EPOCH};

        let home = crate::modes::Mode {
            id: "m".to_owned(),
            name: "Home".to_owned(),
            primary: Some(Target::browser("firefox")),
            ..Default::default()
        };
        let own = Settings {
            modes: vec![home],
            ..Settings::default()
        };
        let layer =
            json!({ "Settings": { "primary": { "type": "browser", "browser": "chrome" } } });
        let mut file = open(&own, &layer);
        let at = UNIX_EPOCH + Duration::from_secs(86_400);
        file.update(|settings| {
            settings.switch_mode("m", at, &crate::ports::Utc);
            settings.lend(Target::Prompt, at + Duration::from_secs(600));
        })
        .unwrap();
        let settings = file.settings();
        let now = settings.in_force(at, &crate::ports::Utc);
        assert_eq!(now.primary, Some(&Target::browser("chrome")));
    }
}

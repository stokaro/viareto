//! The user's settings and rules, and the file they are kept in.
//!
//! `docs/settings.md` describes the file. Reading never fails: a part that
//! cannot be read falls back to its default and is reported, because a broken
//! file must not stop links from opening.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;
use std::time::SystemTime;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::feature::Platform;
use crate::managed::{self, Managed, Permission, Refused};
use crate::modes::{self, Focus, ForNow, Mode, Switched};
use crate::ports::{Aside, Place, PortError, Record, Stamp, Store};
use crate::request::Key;
use crate::rules::{Rule, RuleProblem, fresh_id};
use crate::shortcuts::{Command, Shortcut};
use crate::sync::{self, Folder, Renamed};
use crate::target::{Extra, Launch, Target};
use crate::{say, word};

/// The version of the file this program writes. Raise it when a field changes
/// its meaning or goes away, and add the step to [`MIGRATIONS`]. A new field
/// does not raise it.
pub const SCHEMA_VERSION: u32 = 2;

/// One step per released version: the step at index 0 turns a file of version
/// 1 into version 2. No version was released before 1.
const MIGRATIONS: &[fn(&mut Map<String, Value>)] = &[keep_primary_in_focus];

/// In version 1 a focus put its browser into `primary` and the one of the user
/// into its own `before`.
fn keep_primary_in_focus(fields: &mut Map<String, Value>) {
    let Some(Value::Object(focus)) = fields.get_mut("focus") else {
        return;
    };
    let before = focus.remove("before");
    if fields.get("primary") != fields["focus"].get("primary") {
        // The user has chosen another one since then.
        fields.remove("focus");
    } else if let Some(before) = before {
        fields.insert("primary".to_owned(), before);
    } else {
        fields.remove("primary");
    }
}

/// A browser, profile or private window in the user's list.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Shown {
    pub target: Target,
    /// Whether the picker and the menu list it.
    #[serde(default = "yes")]
    pub shown: bool,
    /// The key that chooses it in the picker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub letter: Option<char>,
    /// Arguments that the browser gets with every link, also without a rule.
    #[serde(default, skip_serializing_if = "Launch::is_empty")]
    pub launch: Launch,
    #[serde(flatten)]
    pub extra: Extra,
}

fn yes() -> bool {
    true
}

/// The size of the icons in the picker.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IconSize {
    Small,
    #[default]
    Medium,
    Large,
}

/// How the entries of the picker stand.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layout {
    /// Icons side by side.
    #[default]
    Row,
    /// Names below each other.
    List,
}

/// How the picker looks and when it appears.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Picker {
    pub layout: Layout,
    pub icon_size: IconSize,
    /// Show the names below the icons. A list has them in any case.
    pub names: bool,
    /// Show the link itself.
    pub link: bool,
    /// Show the profile's picture or initials on the browser's icon.
    pub badges: bool,
    /// List only browsers that run.
    pub running_only: bool,
    /// Open the link without asking while the screen is locked.
    pub skip_when_locked: bool,
    /// Ask for every link that the browser extension sends.
    pub for_extension: bool,
    /// Remember what the user chose for each site, and start there the next
    /// time.
    pub last_choice: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Picker {
    fn default() -> Picker {
        Picker {
            layout: Layout::default(),
            icon_size: IconSize::default(),
            names: true,
            link: true,
            badges: true,
            running_only: false,
            skip_when_locked: true,
            for_extension: false,
            last_choice: false,
            extra: Extra::new(),
        }
    }
}

/// What happens to a link before it opens.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Links {
    /// Take the destination out of redirect wrappers.
    pub unwrap: bool,
    /// Use the unwrapped link for the rules only, and open the link as it
    /// arrived.
    pub open_protected: bool,
    /// Follow shortened links over the network.
    pub expand: bool,
    /// More hosts of shortened links. `*.example.com` includes subdomains.
    pub expand_hosts: Vec<String>,
    /// Remove tracking parameters.
    pub clean: bool,
    /// Upgrade http links that no rule handled.
    pub https: bool,
    /// Let the browser extension ask about links that are clicked on pages.
    pub extension: bool,
    /// Run `script` for every link.
    pub run_script: bool,
    pub script: String,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Links {
    fn default() -> Links {
        Links {
            unwrap: true,
            open_protected: false,
            expand: true,
            expand_hosts: Vec::new(),
            clean: true,
            https: false,
            extension: false,
            run_script: false,
            script: String::new(),
            extra: Extra::new(),
        }
    }
}

/// The icon in the menu bar or the tray.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrayIcon {
    /// Viareto's sign as an outline.
    #[default]
    Outline,
    /// Viareto's sign on a filled shape.
    Filled,
    /// The icon of the primary browser.
    PrimaryBrowser,
}

/// The item in the menu bar or the tray.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Tray {
    pub icon: TrayIcon,
    /// No icon. Starting Viareto again opens the settings.
    pub hidden: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// What Viareto does when it is not the default browser any more.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct DefaultBrowser {
    /// Show a notice once, and mark the icon until the links come back.
    pub warn: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for DefaultBrowser {
    fn default() -> DefaultBrowser {
        DefaultBrowser {
            warn: true,
            extra: Extra::new(),
        }
    }
}

/// When a notice says where a link went, see [`crate::went`]. Each level
/// includes the one before it.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Level {
    Never,
    /// Something failed, so the link opened somewhere else or not at all.
    #[default]
    Failures,
    /// A rule opened it without asking.
    Rules,
    Every,
}

/// The notices about links.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Notices {
    pub links: Level,
    /// Say the whole address of a link, and not only its host.
    pub full_address: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// The list of links that opened, see [`crate::history`].
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct History {
    /// Keep the links that open from now on.
    pub keep: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// What happens to a link when the user copies it. All of it is off at first.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Clipboard {
    /// Remove tracking parameters.
    pub clean: bool,
    /// Turn a `mailto:` link into the address.
    pub mail: bool,
    /// Turn the link of a song into one for every service.
    pub music: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Clipboard {
    /// Whether there is anything to do when something is copied.
    pub const fn is_used(&self) -> bool {
        self.clean || self.mail || self.music
    }
}

/// The keys that work in every app. None is set until the user chooses it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(default)]
pub struct Shortcuts {
    pub menu: Option<Shortcut>,
    pub open_copied: Option<Shortcut>,
    pub open_copied_alternative: Option<Shortcut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_mode: Option<Shortcut>,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Shortcuts {
    pub const fn get(&self, command: Command) -> Option<Shortcut> {
        match command {
            Command::OpenMenu => self.menu,
            Command::OpenCopied => self.open_copied,
            Command::OpenCopiedAlternative => self.open_copied_alternative,
            Command::NextMode => self.next_mode,
        }
    }

    pub const fn set(&mut self, command: Command, shortcut: Option<Shortcut>) {
        match command {
            Command::OpenMenu => self.menu = shortcut,
            Command::OpenCopied => self.open_copied = shortcut,
            Command::OpenCopiedAlternative => self.open_copied_alternative = shortcut,
            Command::NextMode => self.next_mode = shortcut,
        }
    }

    /// The command that has these keys.
    pub fn command_of(&self, shortcut: Shortcut) -> Option<Command> {
        let mut commands = Command::ALL.into_iter();
        commands.find(|command| self.get(*command) == Some(shortcut))
    }
}

/// What happens to the links of a service that has a desktop app.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Use {
    /// They open in the service's app when it is installed.
    #[default]
    App,
    /// They are links like any other.
    Off,
    /// They open where the user chose.
    Target(Target),
}

const USE_APP: &str = "app";
const USE_OFF: &str = "off";

impl Serialize for Use {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Use::App => serializer.serialize_str(USE_APP),
            Use::Off => serializer.serialize_str(USE_OFF),
            Use::Target(target) => target.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Use {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Use, D::Error> {
        let value = Value::deserialize(deserializer)?;
        match value.as_str() {
            Some(USE_APP) => Ok(Use::App),
            Some(USE_OFF) => Ok(Use::Off),
            Some(other) => Err(serde::de::Error::custom(say!(
                "settings-app-value",
                other = format!("{other:?}")
            ))),
            None => Target::deserialize(value)
                .map(Use::Target)
                .map_err(serde::de::Error::custom),
        }
    }
}

/// Everything the user can set.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Settings {
    /// An interface language chosen in General. Absence follows the system.
    /// Keep a tag this version cannot display so other computers can use it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    /// Where links go that no rule handles. Not set until the user or the
    /// first run chose one; the first shown browser stands in for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub primary: Option<Target>,
    /// Where links go while the key is held.
    pub alternative: Target,
    /// The modes of the user. The default one is not among them: it has the
    /// two browsers above.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<Mode>,
    /// There while the user has switched to a mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub switched: Option<Switched>,
    /// There while a focus of the system lends a browser or a mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<Focus>,
    /// There since the user has chosen a primary browser for a while.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub for_now: Option<ForNow>,
    /// The key for the alternative browser. Not set until the user chose one;
    /// the platform's default stands in for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub alternative_key: Option<Key>,
    pub browsers: Vec<Shown>,
    pub picker: Picker,
    pub tray: Tray,
    pub default_browser: DefaultBrowser,
    pub notices: Notices,
    pub links: Links,
    pub clipboard: Clipboard,
    pub shortcuts: Shortcuts,
    pub history: History,
    pub rules: Vec<Rule>,
    /// What happens to the links of a service, by its key in
    /// [`crate::services`]. One that is not here opens in its app when that
    /// is installed.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub apps: BTreeMap<String, Use>,
    /// The options for which the user has not taken what the organization
    /// recommends, although it is the same as Viareto's own default.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub chosen: BTreeSet<String>,
    /// What the organization has set. It is a part of these settings already,
    /// and never of a file of the user.
    #[serde(skip)]
    pub managed: Option<Arc<Managed>>,
    /// Sections of the file this version does not know.
    #[serde(flatten)]
    pub extra: Extra,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: None,
            primary: None,
            alternative: Target::Prompt,
            modes: Vec::new(),
            switched: None,
            focus: None,
            for_now: None,
            alternative_key: None,
            browsers: Vec::new(),
            picker: Picker::default(),
            tray: Tray::default(),
            default_browser: DefaultBrowser::default(),
            notices: Notices::default(),
            links: Links::default(),
            clipboard: Clipboard::default(),
            shortcuts: Shortcuts::default(),
            history: History::default(),
            rules: Vec::new(),
            apps: BTreeMap::new(),
            chosen: BTreeSet::new(),
            managed: None,
            extra: Extra::new(),
        }
    }
}

/// The key for the alternative browser until the user chooses another.
/// `docs/reference/platforms.md` has the reasons.
pub const fn default_alternative_key(platform: Platform) -> Key {
    match platform {
        Platform::Macos => Key::Fn,
        Platform::Windows | Platform::Linux => Key::Shift,
    }
}

impl Settings {
    /// The key for the alternative browser.
    pub fn held_key(&self, platform: Platform) -> Key {
        self.alternative_key
            .unwrap_or(default_alternative_key(platform))
    }

    /// Every destination that the user has chosen somewhere.
    pub fn destinations(&self) -> impl Iterator<Item = &Target> {
        let of_services = self.apps.values().filter_map(|chosen| match chosen {
            Use::Target(target) => Some(target),
            Use::App | Use::Off => None,
        });
        let of_modes = self
            .modes
            .iter()
            .flat_map(|mode| mode.primary.iter().chain(&mode.alternative));
        self.primary
            .iter()
            .chain([&self.alternative])
            .chain(of_modes)
            .chain(self.lent())
            .chain(self.for_now.iter().map(|for_now| &for_now.target))
            .chain(self.browsers.iter().map(|shown| &shown.target))
            .chain(self.rules.iter().map(|rule| &rule.target))
            .chain(of_services)
            .flat_map(Target::with_parts)
    }

    /// Marks everything that runs something as not confirmed, because the
    /// settings come from somewhere else. Returns how much there is.
    pub fn distrust(&mut self) -> usize {
        let mut count = 0;
        for rule in &mut self.rules {
            count += usize::from(rule.distrust());
        }
        for shown in &mut self.browsers {
            shown.launch.confirmed = false;
            count += usize::from(shown.launch.waits_for_consent());
        }
        let targets = self
            .primary
            .iter_mut()
            .chain([&mut self.alternative])
            .chain(
                self.modes
                    .iter_mut()
                    .flat_map(|mode| mode.primary.iter_mut().chain(&mut mode.alternative)),
            )
            .chain(self.apps.values_mut().filter_map(|chosen| match chosen {
                Use::Target(target) => Some(target),
                Use::App | Use::Off => None,
            }));
        for target in targets {
            if let Target::Automation(automation) = target {
                automation.confirmed = false;
                count += 1;
            }
        }
        count
    }

    /// The arguments that the user has given a browser of the list.
    pub fn launch_of(&self, target: &Target) -> Option<&Launch> {
        let mut browsers = self.browsers.iter();
        let shown = browsers.find(|shown| shown.target.is_same(target))?;
        Some(&shown.launch)
    }

    /// Those that a place gets whenever it starts.
    pub fn arguments_of(&self, place: &Place) -> Vec<String> {
        let own = self.launch_of(&place.target());
        let is_allowed = self.allows(Permission::LaunchArguments) || self.is_locked("browsers");
        let own = own.filter(|_| is_allowed && place.takes().arguments);
        own.map_or_else(Vec::new, |own| own.allowed().to_vec())
    }

    /// The problems of the rules, with the rule each belongs to.
    pub fn rule_problems(&self) -> impl Iterator<Item = (&Rule, RuleProblem)> {
        self.rules.iter().flat_map(|rule| {
            rule.problems()
                .into_iter()
                .map(move |problem| (rule, problem))
        })
    }
}

/// What reading a file found.
#[derive(Clone, Debug, PartialEq)]
pub struct Loaded {
    pub settings: Settings,
    pub state: FileState,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum FileState {
    /// Nothing was stored yet.
    Missing,
    /// The version this program writes.
    Current,
    /// An older version, brought up to date in memory.
    Migrated { from: u32 },
    /// A version of a newer program. The file must not be written.
    Newer { version: u32 },
    /// Parts of the file, or all of it, could not be read. Defaults stand in
    /// for them.
    Damaged { problems: Vec<String> },
}

/// Reads the content of a settings file.
pub fn read(content: &[u8]) -> Loaded {
    read_with(content, SCHEMA_VERSION, MIGRATIONS)
}

fn read_with(content: &[u8], current: u32, migrations: &[fn(&mut Map<String, Value>)]) -> Loaded {
    let damaged = |problem: String| Loaded {
        settings: Settings::default(),
        state: FileState::Damaged {
            problems: vec![problem],
        },
    };
    let content = content.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(content);
    let mut fields = match serde_json::from_slice(content) {
        Ok(Value::Object(fields)) => fields,
        Ok(_) => return damaged(say!("settings-object")),
        Err(error) => return damaged(say!("settings-invalid", error = error.to_string())),
    };
    let version = match fields.remove("schema_version") {
        Some(Value::Number(number)) => match number.as_u64().map(u32::try_from) {
            Some(Ok(version)) if version > 0 => version,
            _ => return damaged(say!("settings-version-value", number = number.to_string())),
        },
        _ => return damaged(say!("settings-version-missing")),
    };
    // The platform of an exported file is a note for the import.
    fields.remove("platform");
    let oldest = migrations.len();
    for step in (version as usize..=oldest).filter_map(|from| migrations.get(from - 1)) {
        step(&mut fields);
    }
    let (settings, problems) = sections(fields);
    let state = if version > current {
        FileState::Newer { version }
    } else if !problems.is_empty() {
        FileState::Damaged { problems }
    } else if version < current {
        FileState::Migrated { from: version }
    } else {
        FileState::Current
    };
    Loaded { settings, state }
}

/// Reads each section on its own, so that a mistake in one keeps the others.
fn sections(mut fields: Map<String, Value>) -> (Settings, Vec<String>) {
    let mut problems = Vec::new();
    let mut settings = Settings {
        language: section(&mut fields, "language", &mut problems),
        ..Settings::default()
    };
    if let Some(primary) = section(&mut fields, "primary", &mut problems) {
        settings.primary = Some(primary);
    }
    if let Some(alternative) = section(&mut fields, "alternative", &mut problems) {
        settings.alternative = alternative;
    }
    settings.modes = list(&mut fields, "modes", &mut problems);
    modes::tell_apart(&mut settings.modes);
    settings.switched = section(&mut fields, "switched", &mut problems);
    settings.focus = section(&mut fields, "focus", &mut problems);
    settings.for_now = section(&mut fields, "for_now", &mut problems);
    if let Some(key) = section(&mut fields, "alternative_key", &mut problems) {
        settings.alternative_key = Some(key);
    }
    if let Some(picker) = section(&mut fields, "picker", &mut problems) {
        settings.picker = picker;
    }
    if let Some(tray) = section(&mut fields, "tray", &mut problems) {
        settings.tray = tray;
    }
    if let Some(options) = section(&mut fields, "default_browser", &mut problems) {
        settings.default_browser = options;
    }
    if let Some(options) = section(&mut fields, "notices", &mut problems) {
        settings.notices = options;
    }
    if let Some(links) = section(&mut fields, "links", &mut problems) {
        settings.links = links;
    }
    if let Some(clipboard) = section(&mut fields, "clipboard", &mut problems) {
        settings.clipboard = clipboard;
    }
    if let Some(shortcuts) = section(&mut fields, "shortcuts", &mut problems) {
        settings.shortcuts = shortcuts;
    }
    if let Some(history) = section(&mut fields, "history", &mut problems) {
        settings.history = history;
    }
    let apps: Map<String, Value> = section(&mut fields, "apps", &mut problems).unwrap_or_default();
    for (service, chosen) in apps {
        match serde_json::from_value(chosen) {
            Ok(chosen) => {
                settings.apps.insert(service, chosen);
            }
            Err(error) => problems.push(say!(
                "settings-app-error",
                service = service,
                error = error.to_string()
            )),
        }
    }
    settings.browsers = list(&mut fields, "browsers", &mut problems);
    settings.rules = list(&mut fields, "rules", &mut problems);
    tell_apart(&mut settings.rules);
    for rule in &mut settings.rules {
        // Only the organization can say so, and not in this file.
        rule.managed = false;
    }
    settings.chosen = section(&mut fields, "chosen", &mut problems).unwrap_or_default();
    settings.extra = fields;
    (settings, problems)
}

/// Gives a rule another identity when one before it has the same, as it
/// happens when a file is edited by hand.
fn tell_apart(rules: &mut [Rule]) {
    for index in 0..rules.len() {
        let id = &rules[index].id;
        if id.is_empty() || rules[..index].iter().any(|rule| rule.id == *id) {
            rules[index].id = fresh_id(rules);
        }
    }
}

fn section<T: DeserializeOwned>(
    fields: &mut Map<String, Value>,
    name: &str,
    problems: &mut Vec<String>,
) -> Option<T> {
    match serde_json::from_value(fields.remove(name)?) {
        Ok(value) => Some(value),
        Err(error) => {
            problems.push(say!(
                "settings-section",
                name = name,
                error = error.to_string()
            ));
            None
        }
    }
}

/// Reads a list entry by entry: one bad rule does not lose the others.
fn list<T: DeserializeOwned>(
    fields: &mut Map<String, Value>,
    name: &str,
    problems: &mut Vec<String>,
) -> Vec<T> {
    let entries: Vec<Value> = section(fields, name, problems).unwrap_or_default();
    let mut list = Vec::with_capacity(entries.len());
    for (index, entry) in entries.into_iter().enumerate() {
        match serde_json::from_value(entry) {
            Ok(entry) => list.push(entry),
            Err(error) => problems.push(say!(
                "settings-entry",
                name = name,
                number = index + 1,
                error = error.to_string()
            )),
        }
    }
    list
}

/// The content of a settings file.
pub fn write(settings: &Settings) -> Vec<u8> {
    write_for(settings, None)
}

/// The content of an exported file. It names the platform it comes from,
/// because the identities of browsers and apps differ between platforms. What
/// belongs to this moment stays out: the mode that is in force and what a focus
/// or the user has chosen for a while.
pub fn export(settings: &Settings, platform: Option<Platform>) -> Vec<u8> {
    let mut settings = settings.clone();
    settings.switched = None;
    settings.focus = None;
    settings.for_now = None;
    write_for(&settings, platform)
}

fn write_for(settings: &Settings, platform: Option<Platform>) -> Vec<u8> {
    #[derive(Serialize)]
    struct File<'a> {
        schema_version: u32,
        #[serde(skip_serializing_if = "Option::is_none")]
        platform: Option<&'static str>,
        #[serde(flatten)]
        settings: &'a Settings,
    }
    let file = File {
        schema_version: SCHEMA_VERSION,
        platform: platform.map(Platform::key),
        settings,
    };
    let mut content =
        serde_json::to_vec_pretty(&file).expect("settings are strings, numbers and lists");
    content.push(b'\n');
    content
}

/// The platform an exported file names.
pub fn exported_from(content: &[u8]) -> Option<Platform> {
    let value: Value = serde_json::from_slice(content).ok()?;
    let key = value.get("platform")?.as_str()?;
    Platform::ALL
        .into_iter()
        .find(|platform| platform.key() == key)
}

/// An empty file of the current version, as documentation and tests need it.
pub fn empty() -> Value {
    json!({ "schema_version": SCHEMA_VERSION })
}

/// Why the settings were not changed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum UpdateError {
    /// The file belongs to a newer version of Viareto.
    Newer {
        version: u32,
    },
    /// The organization has set it.
    Managed(Refused),
    Store(PortError),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UpdateError::Newer { version } => {
                formatter.write_str(&say!("settings-new-version", version = *version))
            }
            UpdateError::Managed(refused) => refused.fmt(formatter),
            UpdateError::Store(error) => {
                formatter.write_str(&say!("settings-save-failed", error = error.to_string()))
            }
        }
    }
}

impl std::error::Error for UpdateError {}

/// The settings of a running program, tied to their file.
pub struct SettingsFile<S> {
    store: S,
    /// The settings of the user.
    own: Settings,
    /// Those that count, with what the organization has set.
    settings: Settings,
    stamp: Seen,
    newer: Option<u32>,
    /// What could not be read the last time, so that nobody is told twice.
    unread: Vec<String>,
    /// The folder, when the settings are in one.
    folder: Option<Folder>,
    /// The folder has not heard of a change yet.
    is_ahead: bool,
    /// See [`SettingsFile::take_renamed`].
    renamed: Vec<Renamed>,
}

/// The files that the settings can be in: the one of this computer, and what
/// it knows of the ones in a folder. The last one is of the organization.
type Seen = [Option<Stamp>; 3];

fn stamps(store: &impl Store) -> Seen {
    [Record::Settings, Record::Shared, Record::Managed].map(|record| store.stamp(record))
}

impl<S: Store> SettingsFile<S> {
    /// Reads the settings. The message, if any, is for the user. It says what
    /// was wrong with the file and where its content went, and it does not
    /// come again at the next start.
    pub fn open(store: S) -> (SettingsFile<S>, Option<String>) {
        let mut file = SettingsFile {
            store,
            own: Settings::default(),
            settings: Settings::default(),
            stamp: Seen::default(),
            newer: None,
            unread: Vec::new(),
            folder: None,
            is_ahead: false,
            renamed: Vec::new(),
        };
        let message = file.load();
        (file, message)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The settings of the user alone, without what the organization has set.
    pub fn own(&self) -> &Settings {
        &self.own
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    /// The version of a file that is too new to be changed.
    pub fn newer_version(&self) -> Option<u32> {
        self.newer
    }

    /// The folder with the settings, when several computers share them.
    pub fn folder(&self) -> Option<&Folder> {
        self.folder.as_ref()
    }

    /// Whether [`SettingsFile::update`] has changed something that the folder
    /// has to get. It says so once.
    pub fn take_ahead(&mut self) -> bool {
        std::mem::take(&mut self.is_ahead)
    }

    /// The rules and modes that got another identity when they were added,
    /// because several computers share the settings. It says so once.
    pub fn take_renamed(&mut self) -> Vec<Renamed> {
        std::mem::take(&mut self.renamed)
    }

    /// Reads the file again if another program changed it. Returns whether
    /// it did, with a message for the user.
    pub fn refresh(&mut self) -> (bool, Option<String>) {
        if stamps(&self.store) == self.stamp {
            return (false, None);
        }
        let before = (self.settings.clone(), self.folder.clone());
        let message = self.load();
        let is_same = self.settings == before.0 && self.folder == before.1;
        (!is_same, message)
    }

    /// Changes the settings and saves them. The change is applied to what the
    /// file holds now, so a change by another program is not lost.
    pub fn update(&mut self, change: impl FnOnce(&mut Settings)) -> Result<(), UpdateError> {
        let mut change = Some(change);
        let mut refused = None;
        // `exclusive` needs the store while the work changes the rest.
        let SettingsFile {
            store,
            own,
            settings,
            stamp,
            newer,
            folder,
            is_ahead,
            renamed,
            ..
        } = self;
        let mut work = || {
            if stamps(store) != *stamp {
                let loaded = load_from(store)?;
                *settings = loaded.settings;
                *own = loaded.own;
                *newer = loaded.newer;
                *stamp = loaded.stamp;
                *folder = loaded.folder;
            }
            if let Some(version) = *newer {
                refused = Some(UpdateError::Newer { version });
                return Ok(());
            }
            let Some(change) = change.take() else {
                return Ok(());
            };
            let mut changed = settings.clone();
            change(&mut changed);
            let managed = settings.managed.clone();
            if let Some(managed) = &managed {
                changed = match managed.under(own, settings, &changed) {
                    Ok(changed) => changed,
                    Err(why) => {
                        refused = Some(UpdateError::Managed(why));
                        return Ok(());
                    }
                };
            }
            match sync::local(store)? {
                Some(mut local) => {
                    *renamed = local.change(own, &changed, SystemTime::now());
                    store.replace(Record::Shared, &local.write())?;
                    // Another computer can have given the rule something that
                    // this one does not show.
                    changed = local.settings().settings;
                    *is_ahead = true;
                }
                None => store.replace(Record::Settings, &write(&changed))?,
            }
            *settings = match &managed {
                Some(managed) => managed.over(&changed),
                None => changed.clone(),
            };
            *own = changed;
            *stamp = stamps(store);
            Ok(())
        };
        store.exclusive(&mut work).map_err(UpdateError::Store)?;
        match refused {
            Some(refused) => Err(refused),
            None => Ok(()),
        }
    }

    /// Deletes every file Viareto created and goes on with the defaults.
    /// Returns what was deleted.
    pub fn reset(&mut self) -> Result<Vec<String>, PortError> {
        let removed = self.store.remove_all()?;
        self.own = Settings::default();
        self.settings = managed::over(&self.store, Settings::default());
        self.newer = None;
        self.unread.clear();
        self.folder = None;
        self.stamp = stamps(&self.store);
        Ok(removed)
    }

    fn load(&mut self) -> Option<String> {
        match load_from(&self.store) {
            Ok(loaded) => {
                self.settings = loaded.settings;
                self.own = loaded.own;
                self.stamp = loaded.stamp;
                self.newer = loaded.newer;
                self.folder = loaded.folder;
                let is_new = loaded.unread.is_empty() || loaded.unread != self.unread;
                self.unread = loaded.unread;
                loaded.message.filter(|_| is_new)
            }
            Err(error) => Some(say!("settings-keep-last", error = error.to_string())),
        }
    }
}

struct FromStore {
    own: Settings,
    settings: Settings,
    stamp: Seen,
    newer: Option<u32>,
    message: Option<String>,
    /// The parts of shared settings that this computer cannot read.
    unread: Vec<String>,
    folder: Option<Folder>,
}

/// What a program that only looks finds: the settings that count, and the
/// folder that they are from, if there is one. Nothing is written.
pub fn load(store: &(impl Store + ?Sized)) -> Result<(Loaded, Option<Folder>), PortError> {
    let (mut loaded, folder) = load_own(store)?;
    loaded.settings = managed::over(store, loaded.settings);
    Ok((loaded, folder))
}

/// The same without what the organization has set.
pub fn load_own(store: &(impl Store + ?Sized)) -> Result<(Loaded, Option<Folder>), PortError> {
    if let Some(local) = sync::local(store)? {
        return Ok((local.settings(), Some(local.folder)));
    }
    let loaded = match store.read(Record::Settings)? {
        Some(content) => read(&content),
        None => Loaded {
            settings: Settings::default(),
            state: FileState::Missing,
        },
    };
    Ok((loaded, None))
}

fn load_from(store: &impl Store) -> Result<FromStore, PortError> {
    // The stamp is taken first: a change after it is noticed by the next
    // refresh.
    let mut stamp = stamps(store);
    let mut forgotten = None;
    if let Some(why) = sync::damage(store)? {
        // The folder has everything but the last changes of this computer.
        let place = store.set_aside(Record::Shared, Aside::Damaged)?;
        stamp = stamps(store);
        forgotten = Some(say!("settings-forgot-folder", why = why, place = place));
    }
    let (loaded, folder) = load_own(store)?;
    let mut unread = Vec::new();
    let mut newer = None;
    let message = match loaded.state {
        FileState::Missing | FileState::Current | FileState::Migrated { .. } => None,
        FileState::Newer { version } => {
            newer = Some(version);
            Some(UpdateError::Newer { version }.to_string())
        }
        // The others can read it, or have a newer version. So it stays.
        FileState::Damaged { problems } if folder.is_some() => {
            unread = problems;
            Some(say!(
                "settings-partial-shared",
                problems = unread.join(word!("list-semicolon"))
            ))
        }
        FileState::Damaged { problems } => {
            let problems = problems.join(word!("list-semicolon"));
            match store.set_aside(Record::Settings, Aside::Damaged) {
                Ok(place) => {
                    // What could be read is written back, so the next start
                    // finds a good file.
                    let saved = store.replace(Record::Settings, &write(&loaded.settings));
                    stamp = stamps(store);
                    Some(say!(
                        "settings-repaired",
                        problems = problems,
                        place = place,
                        failed = saved.is_err(),
                        error = saved
                            .err()
                            .map(|error| error.to_string())
                            .unwrap_or_default()
                    ))
                }
                Err(error) => Some(say!(
                    "settings-backup-failed",
                    problems = problems,
                    error = error.to_string()
                )),
            }
        }
    };
    let mut messages: Vec<String> = forgotten.into_iter().chain(message).collect();
    let own = loaded.settings;
    let settings = match managed::read(store) {
        Ok(Some(managed)) => managed.over(&own),
        Ok(None) => own.clone(),
        Err(why) => {
            messages.push(say!("settings-managed-unreadable", why = why));
            own.clone()
        }
    };
    Ok(FromStore {
        own,
        settings,
        stamp,
        newer,
        message: (!messages.is_empty()).then(|| messages.join(" ")),
        unread,
        folder,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeStore;
    use crate::rules::{Matcher, MatcherKind};

    fn sample() -> Settings {
        let mut settings = Settings {
            primary: Some(Target::browser("firefox")),
            alternative_key: Some(Key::Alt),
            ..Settings::default()
        };
        let mut rule = Rule::new("r1", "Work", Target::profile("chrome", "Profile 1"));
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["x.com"])];
        settings.rules.push(rule);
        settings.browsers.push(Shown {
            target: Target::private("firefox"),
            shown: false,
            letter: Some('p'),
            launch: Launch::default(),
            extra: Extra::new(),
        });
        settings.links.expand_hosts.push("s.example".to_owned());
        settings.apps = BTreeMap::from([
            ("zoom".to_owned(), Use::App),
            ("slack".to_owned(), Use::Off),
            ("figma".to_owned(), Use::Target(Target::browser("chrome"))),
        ]);
        settings
    }

    #[test]
    fn a_reset_deletes_the_files_and_goes_on_with_the_defaults() {
        let store =
            FakeStore::with_settings(r#"{"schema_version": 99, "primary": {"type": "prompt"}}"#);
        store.replace(Record::History, b"[]").unwrap();
        let (mut file, _) = SettingsFile::open(store);
        assert_eq!(file.newer_version(), Some(99));
        assert_eq!(file.reset().unwrap().len(), 2);
        assert_eq!(file.settings(), &Settings::default());
        assert_eq!(file.refresh(), (false, None));
        // The file of the newer version is gone, so this one can write again.
        file.update(|settings| settings.links.clean = false)
            .unwrap();
        assert!(!file.settings().links.clean);
    }

    #[test]
    fn settings_survive_a_round_trip() {
        for settings in [Settings::default(), sample()] {
            let loaded = read(&write(&settings));
            assert_eq!(loaded.state, FileState::Current);
            assert_eq!(loaded.settings, settings);
        }
    }

    #[test]
    fn the_language_is_optional_and_an_unknown_tag_survives_an_export() {
        let old = read(br#"{"schema_version":2}"#);
        assert_eq!(old.state, FileState::Current);
        assert!(old.settings.language.is_none());
        let encoded: Value = serde_json::from_slice(&write(&old.settings)).unwrap();
        assert!(encoded.get("language").is_none());

        for tag in ["ru", "en", "another-language"] {
            let settings = Settings {
                language: Some(tag.into()),
                ..Settings::default()
            };
            let loaded = read(&export(&settings, None));
            assert_eq!(loaded.state, FileState::Current);
            assert_eq!(loaded.settings.language.as_deref(), Some(tag));
        }
    }

    #[test]
    fn an_empty_file_of_this_version_has_the_defaults() {
        let loaded = read(empty().to_string().as_bytes());
        assert_eq!(loaded.settings, Settings::default());
        assert_eq!(loaded.state, FileState::Current);
    }

    #[test]
    fn unknown_fields_are_kept_at_every_level() {
        let content = r#"{
            "schema_version": 2,
            "future": { "a": 1 },
            "picker": { "names": false, "shape": "round" },
            "links": { "strip_color": true },
            "clipboard": { "mail": true, "sound": "ping" },
            "shortcuts": { "menu": { "modifiers": ["control", "alt"], "key": "KeyM" }, "quit": 1 },
            "history": { "keep": true, "days": 7 },
            "browsers": [{ "target": { "type": "prompt", "x": 1 }, "pinned": true }],
            "rules": [{
                "id": "1", "name": "R", "note": "mine",
                "matchers": [{ "type": "domain", "values": ["x.com"], "weight": 3 }],
                "sources": [{ "app": "mail", "since": 2026 }],
                "target": { "type": "browser", "browser": "firefox", "zoom": 2 }
            }]
        }"#;
        let loaded = read(content.as_bytes());
        assert_eq!(loaded.state, FileState::Current);
        let written: Value = serde_json::from_slice(&write(&loaded.settings)).unwrap();
        assert_eq!(written["future"]["a"], 1);
        assert_eq!(written["picker"]["shape"], "round");
        assert_eq!(written["picker"]["names"], false);
        assert_eq!(written["links"]["strip_color"], true);
        assert!(loaded.settings.clipboard.mail && !loaded.settings.clipboard.clean);
        assert_eq!(written["clipboard"]["sound"], "ping");
        assert_eq!(written["shortcuts"]["menu"]["key"], "KeyM");
        assert_eq!(written["shortcuts"]["quit"], 1);
        assert!(loaded.settings.history.keep);
        assert_eq!(written["history"]["days"], 7);
        assert_eq!(written["browsers"][0]["pinned"], true);
        let rule = &written["rules"][0];
        assert_eq!(rule["note"], "mine");
        assert_eq!(rule["matchers"][0]["weight"], 3);
        assert_eq!(rule["sources"][0]["since"], 2026);
        assert_eq!(rule["target"]["zoom"], 2);
    }

    #[test]
    fn a_step_exists_for_every_released_version() {
        assert_eq!(MIGRATIONS.len() + 1, SCHEMA_VERSION as usize);
    }

    #[test]
    fn migrations_run_in_order_from_the_files_version() {
        let steps: &[fn(&mut Map<String, Value>)] = &[
            |fields| {
                fields.insert("path".to_owned(), json!("2"));
            },
            |fields| {
                let path = fields["path"].as_str().unwrap_or("").to_owned();
                fields.insert("path".to_owned(), json!(path + ">3"));
            },
        ];
        let read = |content: &str| read_with(content.as_bytes(), 3, steps);
        let first = read(r#"{ "schema_version": 1 }"#);
        assert_eq!(first.state, FileState::Migrated { from: 1 });
        assert_eq!(first.settings.extra["path"], "2>3");
        let second = read(r#"{ "schema_version": 2, "path": "2" }"#);
        assert_eq!(second.settings.extra["path"], "2>3");
        let third = read(r#"{ "schema_version": 3 }"#);
        assert_eq!(third.state, FileState::Current);
        assert!(third.settings.extra.is_empty());
    }

    #[test]
    fn a_newer_file_is_read_and_never_written() {
        let content = r#"{ "schema_version": 9, "primary": { "type": "browser", "browser": "safari" }, "links": "later" }"#;
        let (mut file, message) = SettingsFile::open(FakeStore::with_settings(content));
        assert!(message.unwrap().contains("version 9"));
        assert!(
            file.settings()
                .primary
                .as_ref()
                .unwrap()
                .is_same(&Target::browser("safari"))
        );
        assert_eq!(file.settings().links, Links::default());
        assert_eq!(
            file.update(|settings| settings.links.https = true),
            Err(UpdateError::Newer { version: 9 })
        );
        assert!(!file.settings().links.https);
        assert_eq!(file.store().content(Record::Settings).unwrap(), content);
        assert_eq!(file.store().writes.get(), 0);
    }

    #[test]
    fn a_file_that_does_not_parse_is_kept_and_reported_once() {
        for content in [
            "{ \"schema_version\": 1,",
            "[]",
            "",
            "{}",
            r#"{ "schema_version": "x" }"#,
        ] {
            let (file, message) = SettingsFile::open(FakeStore::with_settings(content));
            assert!(
                message.unwrap().contains("settings.json.damaged"),
                "{content}"
            );
            assert_eq!(*file.settings(), Settings::default());
            let kept = file.store().files.borrow()["settings.json.damaged"].clone();
            assert_eq!(kept, content.as_bytes());

            let (_, again) = SettingsFile::open(file.store);
            assert_eq!(again, None, "{content}");
        }
    }

    #[test]
    fn a_mistake_in_one_part_keeps_the_others() {
        let content = r#"{
            "schema_version": 2,
            "alternative_key": "hyper",
            "links": { "https": true },
            "rules": [
                { "name": "no id" },
                { "id": "2", "name": "Good", "target": { "type": "prompt" } }
            ]
        }"#;
        let loaded = read(content.as_bytes());
        let FileState::Damaged { problems } = loaded.state else {
            panic!("the file has mistakes");
        };
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(problems[0].starts_with("alternative_key:"));
        assert!(problems[1].starts_with("rules, entry 1:"));
        assert!(loaded.settings.links.https);
        assert_eq!(loaded.settings.rules.len(), 1);
    }

    #[test]
    fn every_rule_has_an_identity_of_its_own() {
        let rule = |id: &str| json!({ "id": id, "name": "n", "target": { "type": "prompt" } });
        let mut file = empty();
        file["rules"] = json!([rule("a"), rule(""), rule("a"), rule("rule-1")]);
        let loaded = read(file.to_string().as_bytes());
        assert_eq!(loaded.state, FileState::Current);
        let ids: Vec<&str> = loaded
            .settings
            .rules
            .iter()
            .map(|rule| rule.id.as_str())
            .collect();
        assert_eq!(ids, ["a", "rule-2", "rule-3", "rule-1"]);
    }

    #[test]
    fn a_change_is_applied_to_what_the_file_holds_now() {
        let store = FakeStore::default();
        let (mut app, message) = SettingsFile::open(&store);
        assert_eq!(message, None);
        let (mut cli, _) = SettingsFile::open(&store);
        cli.update(|settings| settings.links.https = true).unwrap();
        app.update(|settings| settings.picker.names = false)
            .unwrap();
        let (mut file, _) = SettingsFile::open(&store);
        assert!(file.settings().links.https && !file.settings().picker.names);
        assert_eq!(file.refresh(), (false, None));

        assert_eq!(cli.refresh(), (true, None));
        assert!(!cli.settings().picker.names);
    }

    #[test]
    fn a_failed_write_changes_nothing() {
        let store = FakeStore::default();
        let (mut file, _) = SettingsFile::open(&store);
        *store.refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
        let error = file
            .update(|settings| settings.links.https = true)
            .unwrap_err();
        assert!(error.to_string().contains("the disk is full"));
        assert!(!file.settings().links.https);
    }

    #[test]
    fn a_focus_of_version_1_gives_the_primary_browser_back() {
        let [firefox, work] = ["firefox", "work"].map(Target::browser);
        let read = |fields: Value| {
            let mut file = json!({ "schema_version": 1 });
            file.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let loaded = read(file.to_string().as_bytes());
            assert_eq!(loaded.state, FileState::Migrated { from: 1 });
            let lent = loaded.settings.lent().cloned();
            (loaded.settings.primary, lent)
        };
        let during = json!({ "primary": work, "focus": { "primary": work, "before": firefox } });
        assert_eq!(read(during), (Some(firefox.clone()), Some(work.clone())));
        let first = json!({ "primary": work, "focus": { "primary": work } });
        assert_eq!(read(first), (None, Some(work.clone())));
        let chosen = json!({ "primary": firefox, "focus": { "primary": work, "before": work } });
        assert_eq!(read(chosen), (Some(firefox.clone()), None));
        assert_eq!(read(json!({ "primary": firefox })), (Some(firefox), None));
    }

    #[test]
    fn an_export_names_its_platform_and_reads_like_a_file() {
        let content = export(&sample(), Some(Platform::Windows));
        assert_eq!(exported_from(&content), Some(Platform::Windows));
        let loaded = read(&content);
        assert_eq!(loaded.settings, sample());
        assert_eq!(exported_from(&write(&sample())), None);
    }

    #[test]
    fn a_bad_choice_for_one_service_does_not_lose_the_others() {
        let mut file = empty();
        file["apps"] = json!({ "zoom": "off", "slack": "never", "a-new-one": "app" });
        let loaded = read(file.to_string().as_bytes());
        let FileState::Damaged { problems } = &loaded.state else {
            panic!("{:?}", loaded.state);
        };
        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("apps, slack"), "{problems:?}");
        assert_eq!(loaded.settings.apps.get("zoom"), Some(&Use::Off));
        // A service that this version does not know stays in the file.
        assert!(loaded.settings.apps.contains_key("a-new-one"));
    }

    #[test]
    fn automations_and_arguments_from_elsewhere_are_not_trusted() {
        let mut settings = sample();
        let target = json!({ "type": "automation", "run": "x", "confirmed": true });
        settings
            .rules
            .push(Rule::new("a", "A", serde_json::from_value(target).unwrap()));
        let target = settings.rules[1].target.clone();
        settings.apps.insert("zoom".to_owned(), Use::Target(target));
        let launch = Launch {
            arguments: vec!["--kiosk".to_owned()],
            confirmed: true,
            extra: Extra::new(),
        };
        settings.rules[0].launch = launch.clone();
        settings.browsers[0].launch = launch;
        assert_eq!(settings.distrust(), 4);
        assert!(settings.rules[0].launch.waits_for_consent());
        assert!(settings.browsers[0].launch.waits_for_consent());
        assert!(matches!(
            &settings.rules[1].target,
            Target::Automation(automation) if !automation.confirmed
        ));
    }

    #[test]
    fn the_example_in_the_documentation_is_a_settings_file() {
        let page = include_str!("../../../docs/settings.md");
        let example = page
            .split_once("```json\n")
            .and_then(|(_, rest)| rest.split_once("```"))
            .map(|(example, _)| example)
            .expect("the page has an example");
        let loaded = read(example.as_bytes());
        assert_eq!(loaded.state, FileState::Current);
        let problems: Vec<_> = loaded.settings.rule_problems().collect();
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(loaded.settings.rules[0].matchers.len(), 2);
        assert!(
            loaded
                .settings
                .browsers
                .iter()
                .all(|shown| shown.target.app_id().is_some())
        );
        assert_eq!(
            loaded.settings.primary,
            Some(Target::browser("org.mozilla.firefox"))
        );
        assert_eq!(loaded.settings.browsers.len(), 2);
        assert!(loaded.settings.extra.is_empty() && loaded.settings.rules[0].extra.is_empty());
        assert!(loaded.settings.picker.extra.is_empty() && loaded.settings.links.extra.is_empty());
    }
}

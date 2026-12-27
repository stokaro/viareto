//! The page with the rules, and the preview of a file with rules.

use viareto_core::feature::Platform;
use viareto_core::import::{Primary, Tool, take_list};
use viareto_core::ports::TitleAccess;
use viareto_core::request::{Channel, Keys};
use viareto_core::rules::file::{self, EXTENSION, Import};
use viareto_core::rules::review::{Check, Finding, Never, review};
use viareto_core::rules::{About, Join, MatcherKind, Rule};
use viareto_core::settings::Settings;
use viareto_core::target::{AppId, Target};
use viareto_ui_model::{
    Button, ButtonRole, Command, Control, FileDialog, FileKind, FileUse, Icon, Item, Items, Key,
    Reorder, Row, Section, Sheet, Symbol, Tone,
};

use super::conditions::{Here, keys_name};
use super::managed;
use super::modes;
use super::options::Wish;
use super::place::{self, short};
use crate::work::Seen;

pub const RULES: &str = "rules";
pub const LIST: &str = "rule-list";
pub const ADD: &str = "rule-add";
pub const EDIT: &str = "rule-edit";
pub const DUPLICATE: &str = "rule-duplicate";
pub const IMPORT: &str = "rule-import";
pub const EXPORT: &str = "rule-export";
pub const REMOVE_ALL: &str = "rule-remove-all";
pub const IMPORT_FILE: &str = "import-file";
pub const EXPORT_FILE: &str = "export-file";
pub const IMPORT_ADD: &str = "import-add";
pub const TAKE_PRIMARY: &str = "import-primary";
pub const TAKE_LIST: &str = "import-list";

/// The endings of the files of other routers.
const OTHERS: [&str; 3] = ["js", "ts", "json"];

/// The controls in the line of a rule and in its context menu.
pub const ON: &str = "on";
pub const EDIT_ONE: &str = "edit";
pub const DUPLICATE_ONE: &str = "duplicate";

/// A list in the preview shows this many rules, and then says how many more
/// there are. A file from somebody else can have a thousand.
const MOST_SHOWN: usize = 100;

/// The key of a rule's line. A file that was edited by hand can have any text
/// as the identity, and `/` stands between a line and its controls.
pub fn key(id: &str) -> Key {
    let id = id.replace('%', "%25").replace('/', "%2F");
    Key::new(format!("rule:{id}"))
}

/// The rule of a line, or of a control with this name in it.
pub fn find<'a>(settings: &'a Settings, wanted: &Key, part: Option<&str>) -> Option<&'a Rule> {
    settings.rules.iter().find(|rule| match part {
        Some(part) => key(&rule.id).part(part) == *wanted,
        None => key(&rule.id) == *wanted,
    })
}

/// The apps that the rules name, beside browsers.
pub fn apps(rules: &[Rule]) -> impl Iterator<Item = &AppId> {
    rules.iter().flat_map(|rule| {
        let sources = rule.sources.iter().chain(&rule.except.sources);
        let sources = sources.map(|source| &source.app);
        apps_of(&rule.target).chain(sources)
    })
}

/// The apps of a destination, beside browsers.
pub fn apps_of(target: &Target) -> impl Iterator<Item = &AppId> {
    target.with_parts().filter_map(|part| match part {
        Target::App(target) => Some(&target.app),
        _ => None,
    })
}

/// The name of an app: as it is on this computer, as the user saw it, or its
/// identity.
pub fn app_name(id: &AppId, label: Option<&str>, seen: &Seen) -> String {
    let browser = seen.browsers.iter().find(|browser| browser.id == *id);
    let app = seen.apps.iter().find(|(app, _)| app == id);
    let found = browser
        .map(|browser| browser.name.as_str())
        .or_else(|| Some(app?.1.as_ref()?.name.as_str()));
    short(found.or(label).unwrap_or(id.as_str()), 60)
}

pub fn describe(
    settings: &Settings,
    seen: &Seen,
    mut selected: Vec<Key>,
    platform: Platform,
) -> Vec<Section> {
    let rules = &settings.rules;
    selected.retain(|key| find(settings, key, None).is_some());
    let is_own = selected.first().is_some_and(|key| {
        let rule = find(settings, key, None);
        rule.is_some_and(|rule| !rule.managed)
    });
    let symbol = |symbol| Icon::Symbol(symbol);
    // The line itself knows whether the destination is there.
    let here = Here::new(settings, seen, platform);
    let findings = review(rules, here.local, |_| None);
    let mut findings = findings.iter().peekable();
    let list = Row::new(
        LIST,
        "Rules",
        Control::Items(Items {
            items: rules
                .iter()
                .map(|rule| {
                    // They have the order of the rules.
                    let mut own = Vec::new();
                    while let Some(one) = findings.next_if(|one| one.rule == rule.id) {
                        own.push(one);
                    }
                    line(rule, &own, here)
                })
                .collect(),
            empty: "Every link opens in the primary browser. Add a rule for links that belong \
                    elsewhere."
                .to_owned(),
            remove: Some("Delete".to_owned()),
            reorder: Some(Reorder {
                up: "Move Up".to_owned(),
                down: "Move Down".to_owned(),
            }),
            buttons: vec![
                Button::new(ADD, "Add…").icon(symbol(Symbol::Add)),
                Button::new(EDIT, "Edit…")
                    .icon(symbol(Symbol::Edit))
                    .enabled(selected.len() == 1 && is_own),
                Button::new(DUPLICATE, "Duplicate")
                    .icon(symbol(Symbol::Duplicate))
                    .enabled(selected.len() == 1),
            ],
            selected,
        }),
    )
    .words(&["condition", "match", "domain", "order"]);
    let has_own = rules.iter().any(|rule| !rule.managed);
    let all = Row::new(
        "all-rules",
        "All rules",
        Control::Buttons(vec![
            Button::new(IMPORT, "Import…"),
            Button::new(EXPORT, "Export…").enabled(has_own),
            Button::new(REMOVE_ALL, "Remove All…")
                .role(ButtonRole::Destructive)
                .enabled(has_own),
        ]),
    )
    .words(&["file", "backup", "share"]);
    let others = setups(seen);
    let key = match platform {
        Platform::Macos => "Option",
        Platform::Windows | Platform::Linux => "Alt",
    };
    let count = rules.iter().filter(|rule| rule.managed).count();
    let managed = settings.managed_by().map(|by| match count {
        0 => String::new(),
        1 => format!(" One rule is managed by {by} and comes before yours."),
        _ => format!(" {count} rules are managed by {by} and come before yours."),
    });
    let managed = managed.unwrap_or_default();
    vec![
        Section::new(vec![list]).note(format!(
            "The first rule that matches decides. Drag a rule to change the order, or press {key} \
             and an arrow key.{managed}"
        )),
        Section::new(vec![all].into_iter().chain(others).collect()),
    ]
}

fn line(rule: &Rule, findings: &[&Finding], here: Here<'_>) -> Item {
    let own = key(&rule.id);
    let stored = place::stored(&rule.target, here.seen);
    let mut item = Item::new(own.clone(), short(&rule.name, 80));
    item.detail = Some(summary(rule, &stored.name, here));
    item.icon = Some(stored.icon.unwrap_or(Icon::Symbol(Symbol::Warning)));
    item.badge = stored.badge;
    item.problem = problem(rule, findings, here).or(stored.problem);
    let mut switch = Row::new(
        own.part(ON),
        format!("Use the rule {}", short(&rule.name, 80)),
        Control::Switch(rule.enabled),
    );
    // Nobody has allowed it to run something yet, or it can never match.
    let is_ready = !rule.waits_for_consent() && !rule.is_of_another_version();
    switch.enabled = rule.enabled || is_ready;
    item.menu = vec![
        Command::new(own.part(EDIT_ONE), "Edit…").into(),
        Command::new(own.part(DUPLICATE_ONE), "Duplicate").into(),
    ];
    if let Some(by) = here.managed_by.filter(|_| rule.managed) {
        switch.enabled = false;
        switch.is_managed = true;
        switch.help = Some(managed::sentence(by));
        item.detail = item
            .detail
            .map(|detail| format!("{} {detail}", managed::sentence(by)));
        // A copy belongs to the user.
        item.menu.remove(0);
    }
    item.rows = vec![switch];
    item
}

/// Why the rule gets no link. A condition that takes too much is not here,
/// because the user has said yes to it in the editor.
fn problem(rule: &Rule, findings: &[&Finding], here: Here<'_>) -> Option<String> {
    let mut checks = findings.iter().map(|finding| &finding.check);
    let check = checks.find(|check| {
        matches!(
            check,
            Check::CannotMatch(_) | Check::Hidden { .. } | Check::Equal { .. }
        )
    });
    if let Some(check) = check {
        return Some(short(&check.to_string(), 240));
    }
    // Nobody looks closer at a rule that is off.
    let problems = rule.problems();
    let mut problems = problems.iter();
    if let Some(first) = problems.find(|problem| problem.keeps_from_matching()) {
        let why = Check::CannotMatch(Never::Problem(first.clone()));
        return Some(short(&why.to_string(), 240));
    }
    // One of several conditions can still be enough.
    if !rule.enabled || rule.join == Join::Any {
        return None;
    }
    let mut kinds = rule.matchers.iter().map(|matcher| &matcher.kind);
    let asks = matches!(here.seen.titles, TitleAccess::Asks(_));
    (asks && kinds.any(|kind| *kind == MatcherKind::WindowTitle)).then(|| {
        "No link matches yet: Viareto needs a permission to read the titles of windows. The \
         editor of the rule asks for it."
            .to_owned()
    })
}

/// What the rule does, in one line.
fn summary(rule: &Rule, destination: &str, here: Here<'_>) -> String {
    /// A line has no room for more.
    const MOST: usize = 3;
    let some = |words: &mut dyn Iterator<Item = String>| {
        let mut words: Vec<String> = words.collect();
        if words.len() > MOST {
            let more = words.len() - MOST;
            words.truncate(MOST);
            words.push(format!("{more} more"));
        }
        words.join(", ")
    };
    let values = |about: About| {
        let matchers = rule.matchers.iter();
        let mut lists = matchers
            .filter(|matcher| matcher.kind.about() == about)
            .map(|matcher| {
                matcher
                    .values
                    .iter()
                    .map(|value| text(&matcher.kind, value, here))
            });
        if rule.join == Join::All {
            let lists = lists.map(|mut values| some(&mut values));
            return lists.collect::<Vec<_>>().join(" and ");
        }
        some(&mut lists.by_ref().flatten())
    };
    let apps = rule.sources.iter();
    let mut apps = apps.map(|source| app_name(&source.app, source.label.as_deref(), here.seen));
    let parts = [
        ("", values(About::Link), ""),
        ("from ", some(&mut apps), ""),
        ("", values(About::Channel), ""),
        ("with ", values(About::Keys), " held"),
        ("in a window ", values(About::Title), ""),
    ];
    let parts = parts.into_iter().filter(|(_, words, _)| !words.is_empty());
    let parts: Vec<String> = parts
        .map(|(before, words, after)| format!("{before}{words}{after}"))
        .collect();
    let between = if rule.join == Join::Any { " or " } else { " " };
    let except = &rule.except;
    let except = if except.matchers.is_empty() && except.sources.is_empty() {
        ""
    } else {
        ", with exceptions"
    };
    let script = if rule.script.is_some() {
        ", with a script"
    } else {
        ""
    };
    let conditions = parts.join(between);
    let modes = modes::only_in(&rule.modes, here.local.modes);
    let modes = modes.map_or_else(String::new, |names| format!(", only in {names}"));
    let destination = short(destination, 60);
    format!("{conditions}{except} → {destination}{script}{modes}")
        .trim_start()
        .to_owned()
}

/// A value in the line of a rule.
fn text(kind: &MatcherKind, value: &str, here: Here<'_>) -> String {
    match kind {
        MatcherKind::Channel => match Channel::from_key(value) {
            Some(way) => arrival(way).to_owned(),
            None => short(value, 40),
        },
        MatcherKind::Keys => match Keys::parse(value) {
            Some(Keys::NONE) => "no key".to_owned(),
            Some(keys) => keys_name(keys, here.platform),
            None => short(value, 40),
        },
        MatcherKind::WindowTitle => format!("“{}”", short(value, 40)),
        _ => short(value, 40),
    }
}

/// The way a link has to arrive, after the words of a condition.
const fn arrival(channel: Channel) -> &'static str {
    match channel {
        Channel::Click => "from a click in an app",
        Channel::File => "from a file",
        Channel::Handoff => "from another device",
        Channel::Airdrop => "through AirDrop",
        Channel::Share => "from the share menu",
        Channel::Services => "from the Services menu",
        Channel::Clipboard => "from the clipboard",
        Channel::Extension => "from the browser extension",
        Channel::Page => "from a link on a page",
        Channel::UrlScheme => "from a viareto: link",
        Channel::Automation => "from an automation",
        Channel::CommandLine => "from the command line",
    }
}

/// The rows for the other link routers that are set up here.
pub fn setups(seen: &Seen) -> Vec<Row> {
    let rows = seen.setups.iter().map(|setup| {
        let name = setup.tool.name();
        let button = Button::new(setup_key(setup.tool), "Import…");
        Row::new(
            Key::from("setup").part(setup.tool.key()),
            format!("Rules of {name}"),
            Control::Buttons(vec![button]),
        )
        .help(format!(
            "{name} is set up on this computer. Viareto reads its settings when you press the \
             button, and changes nothing in them. You see the rules before they are added."
        ))
        .words(&["import", "other", "router"])
    });
    rows.collect()
}

fn setup_key(tool: Tool) -> Key {
    Key::from("import-from").part(tool.key())
}

/// What the button for another router does.
pub fn setup(key: &Key, seen: &Seen) -> Option<Wish> {
    let mut setups = seen.setups.iter();
    let setup = setups.find(|setup| setup_key(setup.tool) == *key)?;
    Some(Wish::ReadRules {
        files: setup.files.clone(),
        tool: Some(setup.tool),
    })
}

/// The panel that chooses the file to read.
pub fn import_panel() -> FileDialog {
    let mut kinds = kinds();
    kinds[0].extensions.extend(OTHERS.map(str::to_owned));
    "Rules of Viareto and other routers".clone_into(&mut kinds[0].label);
    FileDialog {
        key: IMPORT_FILE.into(),
        title: "Choose a file with rules, or the settings of Finicky, Browsers or Browser Picker. \
                You see the rules before they are added."
            .to_owned(),
        accept: "Open".to_owned(),
        purpose: FileUse::Open,
        kinds,
    }
}

/// The panel that names the file to write.
pub fn export_panel() -> FileDialog {
    FileDialog {
        key: EXPORT_FILE.into(),
        title: "The file gets all rules.".to_owned(),
        accept: "Export".to_owned(),
        purpose: FileUse::Save {
            name: format!("Rules.{EXTENSION}"),
        },
        kinds: kinds(),
    }
}

fn kinds() -> Vec<FileKind> {
    vec![FileKind {
        label: "Viareto rules".to_owned(),
        extensions: vec![EXTENSION.to_owned()],
    }]
}

/// The rules of a file with what the user wants of the rest.
#[derive(Clone, Debug)]
pub struct Taken {
    pub import: Import,
    /// Take the browser for the links without a rule too.
    pub primary: bool,
    /// Take the order of the browsers too.
    pub list: bool,
}

impl Taken {
    /// What the user has not chosen here yet comes from the other router.
    pub fn new(import: Import, settings: &Settings) -> Taken {
        Taken {
            primary: import.primary.is_some() && settings.primary.is_none(),
            list: !import.list.is_empty() && settings.browsers.is_empty(),
            import,
        }
    }

    pub fn add_to(mut self, settings: &mut Settings) {
        let new = self.import.settle(&settings.modes);
        settings.modes.extend(new);
        file::add(&mut settings.rules, self.import.rules);
        if let Some(primary) = self.import.primary.filter(|_| self.primary) {
            settings.primary = Some(primary.target);
        }
        if self.list {
            take_list(settings, &self.import.list);
        }
    }
}

/// The rules of a file that are not there yet, each with its place in it.
pub fn new_ones<'a>(
    import: &'a Import,
    settings: &'a Settings,
) -> impl Iterator<Item = (usize, &'a Rule)> {
    let rules = import.rules.iter().enumerate();
    rules.filter(|(_, rule)| !file::has(&settings.rules, rule))
}

/// What a file holds, before anything of it is added.
pub fn preview(
    taken: &Taken,
    settings: &Settings,
    seen: &Seen,
    platform: Platform,
    cancel: Button,
) -> Sheet {
    let list = |key: &str, label: &str, empty: &str, mut items: Vec<Item>, count: usize| {
        if count > items.len() {
            items.push(Item::new(
                Key::from(key).part("more"),
                format!("and {} more", count - items.len()),
            ));
        }
        Row::new(
            key,
            label,
            Control::Items(Items {
                items,
                empty: empty.to_owned(),
                ..Items::default()
            }),
        )
    };
    let mut import = taken.import.clone();
    let new_modes = import.settle(&settings.modes);
    let mut settings = settings.clone();
    settings.modes.extend_from_slice(&new_modes);
    let (import, settings) = (&import, &settings);
    let here = Here::new(settings, seen, platform);
    let count = new_ones(import, settings).count();
    let items = new_ones(import, settings)
        .take(MOST_SHOWN)
        .enumerate()
        .map(|(index, (at, rule))| {
            let mut item = line(rule, &[], here);
            item.key = Key::from("new").part(&index.to_string());
            item.rows.clear();
            item.menu.clear();
            let why = if rule.waits_for_consent() {
                Some(match rule.target {
                    Target::Automation(_) => "It runs something on this computer.",
                    _ => "It starts its browser with more arguments.",
                })
            } else if rule.is_of_another_version() {
                Some("This version does not know one of its conditions.")
            } else {
                None
            };
            if let Some(why) = why {
                item.problem = Some(format!("{why} The rule is added switched off."));
            } else if !rule.enabled
                && let Some(notes) = import.notes.get(&at)
            {
                item.problem = Some(notes.join(" "));
            }
            item
        })
        .collect();
    let mut sections = vec![
        Section::new(vec![list(
            "import-new",
            "New rules",
            "Every rule of the file is there already, or cannot be used.",
            items,
            count,
        )])
        .title("New Rules")
        .note("They go to the end of the list, so your own rules decide first."),
    ];
    if !import.refused.is_empty() {
        let items = import
            .refused
            .iter()
            .take(MOST_SHOWN)
            .enumerate()
            .map(|(index, refused)| {
                let mut item = Item::new(
                    Key::from("refused").part(&index.to_string()),
                    short(&refused.name, 80),
                );
                item.problem = Some(short(&sentence(&refused.why), 200));
                item
            })
            .collect();
        sections.push(
            Section::new(vec![list(
                "import-refused",
                "Rules that cannot be used",
                "",
                items,
                import.refused.len(),
            )])
            .title("Left Out"),
        );
    }
    sections.extend(differences(import, settings));
    let mut notes = also(taken, settings, seen);
    if !new_modes.is_empty() {
        let names: Vec<String> = new_modes.iter().map(|mode| short(&mode.name, 60)).collect();
        let control = Control::Value {
            text: names.join(", "),
            tone: Tone::Plain,
            code: false,
        };
        notes.push(
            Row::new("import-modes", "New modes", control)
                .help("Rules of the file are limited to them. They have the browsers of the default mode until you choose others."),
        );
    }
    let known = import.rules.len() - count;
    if known > 0 {
        notes.push(Row::new(
            "import-known",
            "Already there",
            Control::Value {
                text: rules(known),
                tone: Tone::Plain,
                code: false,
            },
        ));
    }
    if let Some(from) = import.platform.filter(|from| *from != platform) {
        notes.push(Row::new(
            "import-platform",
            format!("The file comes from {}", from.name()),
            Control::Note {
                tone: Tone::Warning,
                text: "Browsers and apps have other names there. Check where the new rules open \
                       links."
                    .to_owned(),
                buttons: Vec::new(),
            },
        ));
    }
    if !notes.is_empty() {
        sections.push(Section::new(notes));
    }
    let add = match count {
        0 => "Add".to_owned(),
        count => format!("Add {}", rules(count)),
    };
    let title = import.tool.map_or_else(
        || "Import Rules".to_owned(),
        |tool| format!("Import from {}", tool.name()),
    );
    Sheet {
        title,
        sections,
        buttons: vec![
            cancel,
            Button::new(IMPORT_ADD, add)
                .role(ButtonRole::Default)
                .enabled(count > 0 || taken.primary || taken.list),
        ],
    }
}

/// A reason as a sentence of its own.
fn sentence(text: &str) -> String {
    let mut rest = text.chars();
    let first = rest.next().map(char::to_uppercase);
    let mut text: String = first.into_iter().flatten().chain(rest).collect();
    if !text.ends_with(['.', '!', '?']) {
        text.push('.');
    }
    text
}

/// What works in another way than in the other router.
fn differences(import: &Import, settings: &Settings) -> Option<Section> {
    let noted = new_ones(import, settings).filter(|(_, rule)| rule.enabled);
    let noted = noted.filter_map(|(at, rule)| Some((rule.name.as_str(), import.notes.get(&at)?)));
    let noted = noted.map(|(name, notes)| (short(name, 80), notes.join(" ")));
    let remarks = import.remarks.iter();
    let remarks = remarks.map(|text| ("The whole file".to_owned(), text.clone()));
    let all: Vec<(String, String)> = remarks.chain(noted).collect();
    if all.is_empty() {
        return None;
    }
    let count = all.len();
    let mut items: Vec<Item> = all
        .into_iter()
        .take(MOST_SHOWN)
        .enumerate()
        .map(|(index, (name, text))| {
            let mut item = Item::new(Key::from("changed").part(&index.to_string()), name);
            item.detail = Some(short(&text, 300));
            item
        })
        .collect();
    if count > items.len() {
        let more = format!("and {} more", count - items.len());
        items.push(Item::new(Key::from("changed").part("more"), more));
    }
    let control = Control::Items(Items {
        items,
        ..Items::default()
    });
    let rows = vec![Row::new("import-changed", "Different in Viareto", control)];
    Some(Section::new(rows).title("Different in Viareto"))
}

/// The switches for what the other router has besides its rules.
fn also(taken: &Taken, settings: &Settings, seen: &Seen) -> Vec<Row> {
    let mut rows = Vec::new();
    let Some(tool) = taken.import.tool else {
        return rows;
    };
    let same = |primary: &Primary| {
        let now = settings.primary.as_ref();
        now.is_some_and(|now| now.is_same(&primary.target))
    };
    if let Some(primary) = taken.import.primary.as_ref().filter(|it| !same(it)) {
        let now = settings.primary.as_ref();
        let now = now.map(|target| place::stored(target, seen).name);
        rows.push(
            Row::new(
                TAKE_PRIMARY,
                match primary.target {
                    Target::Prompt => "Ask for all other links".to_owned(),
                    _ => format!("Open all other links in {}", short(&primary.name, 60)),
                },
                Control::Switch(taken.primary),
            )
            .help(now.map_or_else(
                || format!("{} does it that way.", tool.name()),
                |now| format!("Now they open in {}.", short(&now, 60)),
            )),
        );
    }
    if !taken.import.list.is_empty() {
        rows.push(
            Row::new(
                TAKE_LIST,
                "Take over the list of browsers",
                Control::Switch(taken.list),
            )
            .help("The order in the picker and the menu, and what is hidden there."),
        );
    }
    rows
}

fn rules(count: usize) -> String {
    match count {
        1 => "1 Rule".to_owned(),
        count => format!("{count} Rules"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viareto_core::ports::fake::{FakeSystem, app};
    use viareto_core::request::Key as HeldKey;
    use viareto_core::rules::review::Local;
    use viareto_core::rules::{Matcher, SourceMatch};
    use viareto_core::target::{AutomationTarget, Extra};

    fn here(seen: &Seen) -> Here<'_> {
        Here {
            platform: Platform::Macos,
            seen,
            local: Local {
                taken: HeldKey::Fn,
                no_keys: seen.keys_unknown.as_deref(),
                no_titles: None,
                modes: &[],
                cleans: false,
            },
            managed_by: None,
        }
    }

    fn seen() -> Seen {
        Seen {
            browsers: FakeSystem::with_browsers().browsers.borrow().clone(),
            apps: vec![
                ("chat".into(), Some(app("chat", "Chat"))),
                ("gone".into(), None),
            ],
            ..Seen::default()
        }
    }

    fn rule(target: Target) -> Rule {
        let mut rule = Rule::new("a", "A rule", target);
        rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["wiki.example"])];
        rule
    }

    fn from(app: &str, label: Option<&str>) -> SourceMatch {
        SourceMatch {
            app: app.into(),
            label: label.map(str::to_owned),
            extra: Extra::new(),
        }
    }

    #[test]
    fn a_line_says_what_the_rule_does() {
        let mut rule = rule(Target::profile("chrome", "Profile 1"));
        let seen = seen();
        let detail = |rule: &Rule| line(rule, &[], here(&seen)).detail.unwrap();
        assert_eq!(detail(&rule), "wiki.example → Chrome (Work)");
        rule.sources = vec![from("chat", None), from("gone", Some("Old Chat"))];
        rule.script = Some("url".to_owned());
        assert_eq!(
            detail(&rule),
            "wiki.example from Chat, Old Chat → Chrome (Work), with a script"
        );
        rule.matchers = vec![
            Matcher::new(MatcherKind::Domain, &["a.example", "b.example"]),
            Matcher::new(MatcherKind::Contains, &["/c", "/d"]),
        ];
        rule.sources = Vec::new();
        rule.script = None;
        rule.target = Target::Prompt;
        assert_eq!(
            detail(&rule),
            "a.example, b.example, /c, 1 more → Ask every time"
        );
        rule.matchers = vec![
            Matcher::new(MatcherKind::Channel, &["airdrop"]),
            Matcher::new(MatcherKind::Keys, &["none", "alt+shift"]),
            Matcher::new(MatcherKind::WindowTitle, &["Acme"]),
        ];
        assert_eq!(
            detail(&rule),
            "through AirDrop with no key, Shift + Option held in a window “Acme” → Ask every time"
        );
        rule.matchers = vec![
            Matcher::new(MatcherKind::Domain, &["a.example", "b.example"]),
            Matcher::new(MatcherKind::Contains, &["/c"]),
        ];
        rule.sources = vec![from("chat", None)];
        rule.join = Join::All;
        rule.except.matchers = vec![Matcher::new(MatcherKind::Contains, &["/d"])];
        assert_eq!(
            detail(&rule),
            "a.example, b.example and /c from Chat, with exceptions → Ask every time"
        );
        rule.join = Join::Any;
        assert_eq!(
            detail(&rule),
            "a.example, b.example, /c or from Chat, with exceptions → Ask every time"
        );
    }

    #[test]
    fn a_line_names_what_does_not_work() {
        let mut seen = seen();
        let problem = |rule: &Rule| line(rule, &[], here(&seen)).problem.unwrap_or_default();
        assert_eq!(problem(&rule(Target::app("chat"))), "");
        assert_eq!(
            problem(&rule(Target::app("gone"))),
            "gone cannot be used: it is not installed. The link opens in the primary browser."
        );
        // Nobody has looked for this one yet.
        assert_eq!(problem(&rule(Target::app("new"))), "");
        assert!(problem(&rule(Target::profile("chrome", "Profile 9"))).contains("does not exist"));
        let mut broken = rule(Target::browser("firefox"));
        broken.matchers = vec![Matcher::new(MatcherKind::Regex, &["("])];
        assert!(problem(&broken).starts_with("No link matches: matcher 1, value 1:"));

        let mut held = rule(Target::browser("firefox"));
        held.matchers = vec![
            Matcher::new(MatcherKind::Keys, &["shift"]),
            Matcher::new(MatcherKind::WindowTitle, &["Acme"]),
        ];
        assert_eq!(problem(&held), "");
        seen.titles = TitleAccess::Asks("Accessibility");
        let problem = |rule: &Rule| line(rule, &[], here(&seen)).problem.unwrap_or_default();
        assert!(problem(&held).contains("needs a permission"));
        held.join = Join::Any;
        assert_eq!(problem(&held), "", "the keys are enough");
        held.join = Join::Each;
        seen.keys_unknown = Some("the desktop does not tell it".to_owned());
        let here = here(&seen);
        let findings = review(std::slice::from_ref(&held), here.local, |_| None);
        let findings: Vec<&Finding> = findings.iter().collect();
        assert_eq!(
            line(&held, &findings, here).problem.as_deref(),
            Some("No link matches: the desktop does not tell it.")
        );
    }

    #[test]
    fn a_rule_that_runs_something_cannot_be_switched_on_unseen() {
        let mut rule = rule(Target::Automation(AutomationTarget {
            run: "Read Later".to_owned(),
            arguments: Vec::new(),
            confirmed: false,
            extra: Extra::new(),
        }));
        rule.enabled = false;
        let seen = seen();
        let item = line(&rule, &[], here(&seen));
        assert!(!item.rows[0].enabled);
        assert!(item.problem.unwrap().contains("until you allow it"));
    }

    #[test]
    fn a_line_has_a_key_of_its_own_whatever_the_identity_is() {
        let settings = Settings {
            rules: ["a", "a/on", "a%2Fon"]
                .map(|id| Rule::new(id, id, Target::Prompt))
                .to_vec(),
            ..Settings::default()
        };
        let switch = key("a").part(ON);
        assert_eq!(find(&settings, &switch, None), None);
        assert_eq!(find(&settings, &switch, Some(ON)).unwrap().id, "a");
        assert_eq!(find(&settings, &key("a/on"), None).unwrap().id, "a/on");
        assert_eq!(find(&settings, &key("a%2Fon"), None).unwrap().id, "a%2Fon");
    }
}

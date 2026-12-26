//! The page with the rules, and the preview of a file with rules.

use viareto_core::feature::Platform;
use viareto_core::request::Channel;
use viareto_core::rules::Rule;
use viareto_core::rules::file::{self, EXTENSION, Import};
use viareto_core::rules::review::{Check, Finding, Never, review};
use viareto_core::settings::Settings;
use viareto_core::target::{AppId, Target};
use viareto_ui_model::{
    Button, ButtonRole, Command, Control, FileDialog, FileKind, FileUse, Icon, Item, Items, Key,
    Reorder, Row, Section, Sheet, Symbol, Tone,
};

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
        let target = match &rule.target {
            Target::App(target) => Some(&target.app),
            _ => None,
        };
        let sources = rule.sources.iter().map(|source| &source.app);
        target.into_iter().chain(sources)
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
    let symbol = |symbol| Icon::Symbol(symbol);
    // The line itself knows whether the destination is there.
    let findings = review(rules, |_| None);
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
                    line(rule, &own, seen)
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
                    .enabled(selected.len() == 1),
                Button::new(DUPLICATE, "Duplicate")
                    .icon(symbol(Symbol::Duplicate))
                    .enabled(selected.len() == 1),
            ],
            selected,
        }),
    )
    .words(&["condition", "match", "domain", "order"]);
    let all = Row::new(
        "all-rules",
        "All rules",
        Control::Buttons(vec![
            Button::new(IMPORT, "Import…"),
            Button::new(EXPORT, "Export…").enabled(!rules.is_empty()),
            Button::new(REMOVE_ALL, "Remove All…")
                .role(ButtonRole::Destructive)
                .enabled(!rules.is_empty()),
        ]),
    )
    .words(&["file", "backup", "share"]);
    let key = match platform {
        Platform::Macos => "Option",
        Platform::Windows | Platform::Linux => "Alt",
    };
    vec![
        Section::new(vec![list]).note(format!(
            "The first rule that matches decides. Drag a rule to change the order, or press {key} \
             and an arrow key."
        )),
        Section::new(vec![all]),
    ]
}

fn line(rule: &Rule, findings: &[&Finding], seen: &Seen) -> Item {
    let own = key(&rule.id);
    let stored = place::stored(&rule.target, seen);
    let mut item = Item::new(own.clone(), short(&rule.name, 80));
    item.detail = Some(summary(rule, &stored.name, seen));
    item.icon = Some(stored.icon.unwrap_or(Icon::Symbol(Symbol::Warning)));
    item.badge = stored.badge;
    item.problem = problem(rule, findings).or(stored.problem);
    let mut switch = Row::new(
        own.part(ON),
        format!("Use the rule {}", short(&rule.name, 80)),
        Control::Switch(rule.enabled),
    );
    // Nobody has allowed it to run something yet.
    switch.enabled = rule.enabled || !rule.waits_for_consent();
    item.rows = vec![switch];
    item.menu = vec![
        Command::new(own.part(EDIT_ONE), "Edit…").into(),
        Command::new(own.part(DUPLICATE_ONE), "Duplicate").into(),
    ];
    item
}

/// Why the rule gets no link. A condition that takes too much is not here,
/// because the user has said yes to it in the editor.
fn problem(rule: &Rule, findings: &[&Finding]) -> Option<String> {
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
    let first = problems.find(|problem| problem.keeps_from_matching())?;
    let why = Check::CannotMatch(Never::Problem(first.clone()));
    Some(short(&why.to_string(), 240))
}

/// What the rule does, in one line.
fn summary(rule: &Rule, destination: &str, seen: &Seen) -> String {
    let some = |mut words: Vec<String>, more: usize| {
        if more > 0 {
            words.push(format!("{more} more"));
        }
        words.join(", ")
    };
    let values = rule.matchers.iter().flat_map(|matcher| &matcher.values);
    let shown: Vec<String> = values
        .clone()
        .take(3)
        .map(|value| short(value, 40))
        .collect();
    let more = values.count().saturating_sub(shown.len());
    let links = some(shown, more);
    let apps: Vec<String> = rule
        .sources
        .iter()
        .take(3)
        .map(|source| app_name(&source.app, source.label.as_deref(), seen))
        .collect();
    let more = rule.sources.len() - apps.len();
    let mut parts = Vec::new();
    if !links.is_empty() {
        parts.push(links);
    }
    if !apps.is_empty() {
        parts.push(format!("from {}", some(apps, more)));
    }
    if let Some(channel) = rule.channel {
        parts.push(arrival(channel).to_owned());
    }
    let script = if rule.script.is_some() {
        ", with a script"
    } else {
        ""
    };
    format!("{} → {}{script}", parts.join(" "), short(destination, 60))
        .trim_start()
        .to_owned()
}

/// The way a link has to arrive, after the words of a condition.
pub const fn arrival(channel: Channel) -> &'static str {
    match channel {
        Channel::Click => "from a click in an app",
        Channel::File => "from a file",
        Channel::Handoff => "from another device",
        Channel::Airdrop => "through AirDrop",
        Channel::Share => "from the share menu",
        Channel::Services => "from the Services menu",
        Channel::Clipboard => "from the clipboard",
        Channel::Extension => "from the browser extension",
        Channel::UrlScheme => "from a viareto: link",
        Channel::Automation => "from an automation",
        Channel::CommandLine => "from the command line",
    }
}

/// The panel that chooses the file to read.
pub fn import_panel() -> FileDialog {
    FileDialog {
        key: IMPORT_FILE.into(),
        title: "Choose a file with rules. You see its rules before they are added.".to_owned(),
        accept: "Open".to_owned(),
        purpose: FileUse::Open,
        kinds: kinds(),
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

/// The rules of a file that are not there yet.
pub fn new_ones<'a>(import: &'a Import, settings: &'a Settings) -> impl Iterator<Item = &'a Rule> {
    let rules = import.rules.iter();
    rules.filter(|rule| !file::has(&settings.rules, rule))
}

/// What a file holds, before anything of it is added.
pub fn preview(
    import: &Import,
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
    let count = new_ones(import, settings).count();
    let items = new_ones(import, settings)
        .take(MOST_SHOWN)
        .enumerate()
        .map(|(index, rule)| {
            let mut item = line(rule, &[], seen);
            item.key = Key::from("new").part(&index.to_string());
            item.rows.clear();
            item.menu.clear();
            if rule.waits_for_consent() {
                item.problem = Some(
                    "It runs something on this computer. The rule is added switched off."
                        .to_owned(),
                );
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
                item.problem = Some(short(&refused.why, 200));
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
    let mut notes = Vec::new();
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
    Sheet {
        title: "Import Rules".to_owned(),
        sections,
        buttons: vec![
            cancel,
            Button::new(IMPORT_ADD, add)
                .role(ButtonRole::Default)
                .enabled(count > 0),
        ],
    }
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
    use viareto_core::rules::{Matcher, MatcherKind, SourceMatch};
    use viareto_core::target::{AutomationTarget, Extra};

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
        let detail = |rule: &Rule| line(rule, &[], &seen()).detail.unwrap();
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
        rule.matchers = Vec::new();
        rule.channel = Some(Channel::Airdrop);
        assert_eq!(detail(&rule), "through AirDrop → Ask every time");
    }

    #[test]
    fn a_line_names_what_does_not_work() {
        let problem = |rule: &Rule| line(rule, &[], &seen()).problem.unwrap_or_default();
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
        let item = line(&rule, &[], &seen());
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

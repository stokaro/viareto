//! The rules in the settings, the editor and the files with rules.

use std::path::Path;

use serde_json::json;
use viareto_core::import::{Setup, Tool};
use viareto_core::link::Link;
use viareto_core::ports::fake::app;
use viareto_core::ports::{Guesses, TitleAccess};
use viareto_core::rules::{Exceptions, Join, Position, SourceMatch, file};
use viareto_core::target::{AppTarget, AutomationTarget, Extra};
use viareto_ui_model::{Alert, FileDialog, FileUse, Sheet, Tone};

use super::*;

const LIST: &str = "rule-list";

fn rule(id: &str, kind: MatcherKind, values: &[&str], target: Target) -> Rule {
    let mut rule = Rule::new(id, id, target);
    rule.matchers = vec![Matcher::new(kind, values)];
    rule
}

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

fn chosen(key: &str) -> Change {
    Change::Chosen(key.into())
}

fn typed(text: &str) -> Change {
    Change::Typed(text.to_owned())
}

impl Bench {
    /// The settings window at the page with these rules.
    fn rules(rules: Vec<Rule>) -> Bench {
        let mut bench = Bench::new(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.rules = rules;
        });
        bench.system.apps.borrow_mut().extend([
            app("chat", "Chat"),
            app("viareto", "Viareto"),
            viareto_core::ports::App {
                is_web_app: true,
                ..app("mail.page", "Mail")
            },
        ]);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("rules", pressed());
        bench
    }

    fn stored(&self) -> &[Rule] {
        &self.app.settings().rules
    }

    fn ids(&self) -> Vec<&str> {
        self.stored().iter().map(|rule| rule.id.as_str()).collect()
    }

    /// Changes a control of the editor.
    fn edit(&mut self, key: &str, change: Change) {
        self.act(Surface::RuleEditor, Action::Used(key.into(), change));
    }

    fn field(&self, key: &str) -> &Row {
        let form = form(self.editor.as_ref().expect("the editor is open"));
        find_row(form, key).unwrap_or_else(|| panic!("there is no row {key}"))
    }

    fn has_field(&self, key: &str) -> bool {
        let form = form(self.editor.as_ref().expect("the editor is open"));
        find_row(form, key).is_some()
    }

    pub(super) fn lines(&self, key: &str) -> &[Item] {
        match &self.field(key).control {
            Control::Items(items) => &items.items,
            other => panic!("{other:?}"),
        }
    }

    /// The rules on the page of the settings.
    fn lines_in_settings(&self) -> &[Item] {
        match &self.row(LIST).control {
            Control::Items(items) => &items.items,
            other => panic!("{other:?}"),
        }
    }

    /// The problem at the value of a condition.
    fn value_problem(&self, line: usize) -> Option<&str> {
        self.lines("matchers")[line].rows[1].problem.as_deref()
    }

    fn sample(&mut self, link: &str) -> (String, Tone) {
        self.edit("sample", typed(link));
        match &self.field("sample-result").control {
            Control::Value { text, tone, .. } => (text.clone(), *tone),
            other => panic!("{other:?}"),
        }
    }

    fn question(&self) -> Option<&Dialog> {
        self.editor.as_ref()?.dialog.as_ref()
    }

    fn close_editor(&mut self) {
        self.act(Surface::RuleEditor, Action::Dismissed);
    }

    fn sheet(&self) -> &Sheet {
        match self.dialog() {
            Some(Dialog::Sheet(sheet)) => sheet,
            other => panic!("{other:?}"),
        }
    }

    fn alert(&self) -> &Alert {
        match self.dialog() {
            Some(Dialog::Alert(alert)) => alert,
            other => panic!("{other:?}"),
        }
    }

    fn import(&mut self, content: &[u8]) {
        let path = PathBuf::from("/rules.viareto-rules");
        self.system
            .files
            .borrow_mut()
            .insert(path.clone(), content.to_vec());
        self.set("rule-import", pressed());
        self.set("import-file", Change::Files(vec![path.into()]));
    }
}

fn list_in<'a>(sheet: &'a Sheet, key: &str) -> Option<&'a [Item]> {
    let mut rows = sheet.sections.iter().flat_map(|section| &section.rows);
    match &rows.find(|row| row.key.as_str() == key)?.control {
        Control::Items(items) => Some(&items.items),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_rule_is_written_tried_and_saved() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    assert_eq!(
        form(bench.editor.as_ref().unwrap()).title,
        "New Rule".to_owned()
    );
    // Links go to the primary browser without a rule, so another one is set.
    let Control::Choice { chosen: set, .. } = &bench.field("target").control else {
        panic!("a destination is a choice");
    };
    assert_eq!(set.as_ref().unwrap().as_str(), "browser:firefox");

    bench.edit("name", typed("Wiki"));
    bench.edit("target", chosen("profile:chrome:Profile 1"));
    bench.edit("matcher/0/value", typed("wiki.example, docs.example"));
    assert_eq!(
        bench.sample("docs.example/start"),
        (
            "The rule matches by the domain docs.example.".to_owned(),
            Tone::Success
        )
    );
    assert_eq!(
        bench.stored(),
        [],
        "nothing is saved before the user says so"
    );
    bench.edit("save", pressed());
    assert!(bench.editor.is_none());

    let mut expected = rule(
        "rule-1",
        MatcherKind::Domain,
        &["wiki.example", "docs.example"],
        Target::profile("chrome", "Profile 1"),
    );
    expected.name = "Wiki".to_owned();
    assert_eq!(bench.stored(), [expected]);
    let [line] = bench.items(LIST) else {
        panic!("one rule is in the list");
    };
    assert_eq!(line.label, "Wiki");
    assert_eq!(
        line.detail.as_deref(),
        Some("wiki.example, docs.example → Chrome (Work)")
    );
    // It is selected, so Edit… opens it again.
    bench.set("rule-edit", pressed());
    assert_eq!(form(bench.editor.as_ref().unwrap()).title, "Edit Rule");

    bench.click(&["https://docs.example/"]);
    assert_eq!(
        bench.opened(),
        [to("Chrome (Work)", &["https://docs.example/"])]
    );
}

#[test]
fn a_rule_with_a_mistake_is_not_saved() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    // Nobody is told about empty fields before saving.
    assert_eq!(bench.field("name").problem, None);
    assert_eq!(bench.value_problem(0), None);
    bench.edit("save", pressed());
    assert_eq!(bench.field("name").problem.as_deref(), Some("Type a name."));
    assert_eq!(
        bench.value_problem(0),
        Some("Type a value, or remove the condition.")
    );

    bench.edit("name", typed("Issues"));
    assert_eq!(bench.field("name").problem, None);
    // An invalid expression shows while the user types it.
    bench.edit("matcher/0/kind", chosen("regex"));
    bench.edit("matcher/0/value", typed("(issues"));
    assert_eq!(bench.value_problem(0), Some("Unclosed group."));
    bench.edit("save", pressed());
    assert!(bench.editor.is_some());
    assert_eq!(bench.stored(), []);

    bench.edit("matchers", Change::Removed(vec!["matcher/0".into()]));
    bench.edit("save", pressed());
    assert!(bench.field("matchers").problem.is_some());
    assert_eq!(bench.stored(), []);

    bench.edit("matcher-add", pressed());
    bench.edit("matcher/1/kind", chosen("regex"));
    bench.edit("matcher/1/value", typed("(issues)"));
    bench.edit("save", pressed());
    assert!(bench.editor.is_none());
    assert_eq!(bench.stored()[0].matchers[0].values, ["(issues)"]);
}

#[test]
fn the_test_names_the_condition_that_matched() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    let result = |bench: &mut Bench, link: &str| bench.sample(link).0;
    assert_eq!(
        result(&mut bench, ""),
        "Type a link to see whether the rule matches it."
    );
    assert_eq!(result(&mut bench, "no link"), "This is not a link.");
    for (kind, value, link, by) in [
        (
            "domain",
            "a.example",
            "https://b.a.example/",
            "the domain a.example",
        ),
        (
            "hostname",
            "a.example",
            "https://a.example/x",
            "the host a.example",
        ),
        (
            "prefix",
            "a.example/x",
            "http://a.example/xy",
            "the start a.example/x",
        ),
        (
            "contains",
            "/ISSUES/",
            "https://b.example/issues/1",
            "the text /ISSUES/",
        ),
        (
            "regex",
            r"/\d+$",
            "https://b.example/7",
            r"the expression /\d+$",
        ),
    ] {
        bench.edit("matcher/0/kind", chosen(kind));
        bench.edit("matcher/0/value", typed(value));
        assert_eq!(
            result(&mut bench, link),
            format!("The rule matches by {by}."),
            "{kind}"
        );
        assert_eq!(
            result(&mut bench, "https://other.example/"),
            "The rule does not match this link.",
            "{kind}"
        );
    }
    // A local page, by its path and by its link.
    let (folder, page) = if cfg!(windows) {
        (r"C:\pages\", r"C:\pages\a #1.html")
    } else {
        ("/pages/", "/pages/a #1.html")
    };
    bench.edit("matcher/0/kind", chosen("prefix"));
    bench.edit("matcher/0/value", typed(folder));
    let by_start = format!("The rule matches by the start {folder}.");
    assert_eq!(result(&mut bench, page), by_start);
    let link = if cfg!(windows) {
        "file:///C:/pages/b"
    } else {
        "file:///pages/b"
    };
    assert_eq!(result(&mut bench, link), by_start);
    // A mistake in one condition does not hide what the other one does.
    bench.edit("matcher/0/kind", chosen("regex"));
    bench.edit("matcher/0/value", typed("("));
    bench.edit("matcher-add", pressed());
    bench.edit("matcher/1/value", typed("other.example"));
    assert_eq!(
        result(&mut bench, "https://other.example/"),
        "The rule matches by the domain other.example."
    );
    // With an app it is only half of the answer.
    bench.edit("source-add", pressed());
    bench.edit(
        "app-file",
        Change::Files(vec!["/Applications/Chat.app".into()]),
    );
    // The test begins with a click in the app.
    assert_eq!(
        result(&mut bench, "https://other.example/"),
        "The rule matches by the domain other.example."
    );
    bench.edit("sample-app", chosen("other-app"));
    assert_eq!(
        result(&mut bench, "https://other.example/"),
        "The rule does not match: the click came from another app."
    );
}

#[test]
fn every_kind_of_condition_is_explained() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    for kind in MatcherKind::KNOWN {
        bench.edit("matcher/0/kind", chosen(kind.key()));
        let form = form(bench.editor.as_ref().unwrap());
        let note = form.pages[0].sections[1].note.as_ref().unwrap();
        assert!(
            note.contains("example.com")
                || note.contains("example\\.com")
                || note.contains("/issues/")
                || note.contains("account=work")
                || note.contains("Fn is not in the list")
                || note.contains("another way to Viareto")
                || note.contains("Team Acme"),
            "{note}"
        );
        // The line has a value to begin with where the user chooses one.
        let is_chosen = matches!(kind, MatcherKind::Keys | MatcherKind::Channel);
        let item = &bench.lines("matchers")[0];
        assert_eq!(
            matches!(
                &item.rows[1].control,
                Control::Choice {
                    chosen: Some(_),
                    ..
                }
            ),
            is_chosen
        );
    }
}

#[test]
fn closing_the_editor_asks_about_changes_only() {
    let start = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(vec![start.clone()]);
    let open = |bench: &mut Bench| bench.set(LIST, Change::Opened("rule:a".into()));
    open(&mut bench);
    bench.close_editor();
    assert!(bench.editor.is_none());

    open(&mut bench);
    bench.edit("name", typed("Changed"));
    bench.close_editor();
    let Some(Dialog::Alert(alert)) = bench.question() else {
        panic!("the changes would be lost");
    };
    assert_eq!(alert.title, "Save the changes to “Changed”?");
    bench.edit("dialog-cancel", pressed());
    assert!(bench.question().is_none() && bench.editor.is_some());
    // Another rule does not push the changes away.
    bench.set("rule-add", pressed());
    let Control::Text(name) = &bench.field("name").control else {
        panic!("a name is a text");
    };
    assert_eq!(name.text, "Changed");
    bench.close_editor();
    bench.edit("discard", pressed());
    assert!(bench.editor.is_none());
    assert_eq!(bench.stored(), [start]);

    open(&mut bench);
    bench.edit("name", typed("Changed"));
    bench.close_editor();
    bench.edit("save-first", pressed());
    assert!(bench.editor.is_none());
    assert_eq!(bench.stored()[0].name, "Changed");
}

#[test]
fn any_app_can_be_the_destination() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    let pick = |bench: &mut Bench, path: &str| {
        bench.edit("target", chosen("choose-app"));
        assert!(matches!(
            bench.question(),
            Some(Dialog::File(FileDialog {
                purpose: FileUse::App,
                ..
            }))
        ));
        bench.edit("app-file", Change::Files(vec![path.into()]));
    };
    let is_warned =
        |bench: &Bench| find_row(form(bench.editor.as_ref().unwrap()), "web-app").is_some();
    pick(&mut bench, "/Applications/Chat.app");
    assert!(!is_warned(&bench));
    pick(&mut bench, "/Applications/Mail.app");
    assert!(is_warned(&bench), "it opens links of its own site only");

    // What cannot take links changes nothing.
    for path in ["/Applications/Viareto.app", "/etc/hosts"] {
        pick(&mut bench, path);
        assert!(matches!(bench.question(), Some(Dialog::Alert(_))), "{path}");
        bench.edit("close", pressed());
        assert!(is_warned(&bench), "{path}");
    }
    bench.edit("target", chosen("choose-app"));
    bench.close_editor();
    assert!(bench.question().is_none() && is_warned(&bench));

    bench.edit("name", typed("Mail"));
    bench.edit("matcher/0/value", typed("mail.example"));
    bench.edit("save", pressed());
    let Target::App(AppTarget { app, label, .. }) = &bench.stored()[0].target else {
        panic!("{:?}", bench.stored());
    };
    assert_eq!(
        (app.as_str(), label.as_deref()),
        ("mail.page", Some("Mail"))
    );
    assert_eq!(bench.items(LIST)[0].problem, None);
}

#[test]
fn a_browser_from_the_panel_is_the_one_in_the_list() {
    let mut bench = Bench::rules(Vec::new());
    bench
        .system
        .apps
        .borrow_mut()
        .push(app("firefox", "Firefox"));
    bench.set("rule-add", pressed());
    bench.edit("target", chosen("prompt"));
    bench.edit("target", chosen("choose-app"));
    bench.edit(
        "app-file",
        Change::Files(vec!["/Applications/Firefox.app".into()]),
    );
    let Control::Choice { chosen: set, .. } = &bench.field("target").control else {
        panic!("a destination is a choice");
    };
    assert_eq!(set.as_ref().unwrap().as_str(), "browser:firefox");
}

#[test]
fn the_options_follow_the_destination() {
    let mut stored = rule("a", MatcherKind::Domain, &["a"], Target::browser("firefox"));
    stored.new_window = true;
    let mut bench = Bench::rules(vec![stored]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    let is_on = |bench: &Bench| {
        let form = form(bench.editor.as_ref().unwrap());
        find_row(form, "new-window").map(|row| row.control == Control::Switch(true))
    };
    assert_eq!(is_on(&bench), Some(true));
    // Safari cannot be asked for a new window, and a private window is one.
    // The user's choice comes back with a browser that has the option.
    for place in ["browser:safari", "private:firefox"] {
        bench.edit("target", chosen(place));
        assert_eq!(is_on(&bench), None, "{place}");
        assert!(bench.field("background").enabled);
        bench.edit("target", chosen("browser:chrome"));
        assert_eq!(is_on(&bench), Some(true));
    }
    bench.edit("target", chosen("browser:safari"));
    bench.edit("save", pressed());
    assert!(!bench.stored()[0].new_window);
}

#[test]
fn apps_are_added_from_the_panel_and_by_identity() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    for _ in 0..2 {
        bench.edit("source-add", pressed());
        bench.edit(
            "app-file",
            Change::Files(vec!["/Applications/Chat.app".into()]),
        );
    }
    bench.edit("source-identity", pressed());
    bench.edit("identity-add", pressed());
    assert!(matches!(bench.question(), Some(Dialog::Sheet(sheet))
        if sheet.sections[0].rows[0].problem.is_some()));
    bench.edit("identity", typed(" org.example.Old "));
    bench.edit("identity-add", pressed());
    let names: Vec<&str> = bench
        .lines("sources")
        .iter()
        .map(|line| line.label.as_str())
        .collect();
    assert_eq!(names, ["Chat", "org.example.Old"]);

    bench.edit("name", typed("From Chat"));
    bench.edit("matchers", Change::Removed(vec!["matcher/0".into()]));
    bench.edit("save", pressed());
    let sources = &bench.stored()[0].sources;
    assert_eq!(sources[0].label.as_deref(), Some("Chat"));
    assert_eq!(sources[1].app, "org.example.Old".into());

    bench.set(LIST, Change::Opened("rule:rule-1".into()));
    bench.edit("sources", Change::Removed(vec!["source/0".into()]));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].sources.len(), 1);
}

#[test]
fn the_editor_says_which_app_can_only_be_guessed() {
    let unsure = [
        (Platform::Macos, "com.apple.Terminal"),
        (
            Platform::Windows,
            "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel",
        ),
    ];
    for (platform, app) in unsure {
        let mut from_apps = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
        from_apps.sources = ["chat", app]
            .map(|app| SourceMatch {
                app: app.into(),
                label: None,
                extra: Extra::default(),
            })
            .to_vec();
        let mut bench = Bench::on(platform, |settings| settings.rules = vec![from_apps]);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("rules", pressed());
        bench.set(LIST, Change::Opened("rule:a".into()));
        let warned = |bench: &Bench, index: usize| {
            let editor = form(bench.editor.as_ref().unwrap());
            find_row(editor, &format!("unsure/{index}")).is_some()
        };
        assert!(!warned(&bench, 0) && warned(&bench, 1));

        // Then a guess is enough, and there is nothing to warn of.
        bench.edit("accept-likely-source", Change::Switched(true));
        assert!(!warned(&bench, 1));
        bench.edit("save", pressed());
        assert!(bench.stored()[0].accept_likely_source);
    }
}

#[test]
fn the_editor_knows_how_often_the_desktop_leaves_a_guess() {
    let has =
        |bench: &Bench, row: &str| find_row(form(bench.editor.as_ref().unwrap()), row).is_some();
    let with_an_app = |guesses| {
        let mut bench = Bench::on(Platform::Linux, |_| {});
        bench.system.guesses.set(guesses);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("rules", pressed());
        bench.set("rule-add", pressed());
        // A rule for every app needs no name.
        assert!(!has(&bench, "unsure"));
        bench.edit("source-identity", pressed());
        bench.edit("identity", typed("org.example.Chat"));
        bench.edit("identity-add", pressed());
        bench
    };
    let mut plasma = with_an_app(Guesses::Mostly);
    assert!(has(&plasma, "unsure"));
    plasma.edit("accept-likely-source", Change::Switched(true));
    assert!(!has(&plasma, "unsure"));

    // Where nobody can guess, there is no choice about it.
    let gnome = with_an_app(Guesses::Never);
    assert!(!has(&gnome, "accept-likely-source") && !has(&gnome, "unsure"));
}

#[test]
fn an_app_that_sends_no_links_is_no_source() {
    let mut bench = Bench::on(Platform::Windows, |_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set("rule-add", pressed());
    bench.edit("source-add", pressed());
    bench.edit("app-file", Change::Files(vec!["/apps/nothing.exe".into()]));
    let Some(Dialog::Alert(alert)) = bench.question() else {
        panic!("the user hears why");
    };
    assert!(alert.text.contains("Links from it"), "{}", alert.text);
}

/// The choices of a control, by their keys.
fn choices(bench: &Bench, key: &str) -> Vec<String> {
    let Control::Choice { options, .. } = &bench.field(key).control else {
        panic!("{key} is no choice");
    };
    options.iter().map(|one| one.key.to_string()).collect()
}

#[test]
fn a_rule_can_be_for_airdrop_only() {
    let start = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(vec![start]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("matcher/0/kind", chosen("channel"));
    bench.edit("matcher/0/value", chosen("airdrop"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule matches by the way it came: AirDrop."
    );
    bench.edit("sample-way", chosen("click"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule does not match: the link arrived another way."
    );
    // A link from AirDrop comes from no app.
    bench.edit("source-add", pressed());
    bench.edit(
        "app-file",
        Change::Files(vec!["/Applications/Chat.app".into()]),
    );
    let (label, _) = noted(&bench, "dead");
    assert_eq!(label, "This rule matches no link");
    bench.edit("join", chosen("any"));
    assert!(!bench.has_field("dead"));
    bench.edit("join", chosen("each"));
    bench.edit("sources", Change::Removed(vec!["source/0".into()]));
    assert!(!bench.has_field("dead"));
    bench.edit("save", pressed());
    let airdrop = Matcher::new(MatcherKind::Channel, &["airdrop"]);
    assert_eq!(bench.stored()[0].matchers, [airdrop]);
}

#[test]
fn the_ways_of_the_system_are_offered() {
    for (platform, packaged, airdrop, share) in [
        (Platform::Macos, false, true, true),
        (Platform::Windows, false, false, false),
        (Platform::Windows, true, false, true),
        (Platform::Linux, false, false, true),
    ] {
        let start = rule("a", MatcherKind::Channel, &["airdrop"], Target::Prompt);
        let mut bench = Bench::on(platform, |settings| settings.rules = vec![start]);
        bench.app.seen.windows_share = packaged;
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("rules", pressed());
        bench.set(LIST, Change::Opened("rule:a".into()));
        let Control::Choice { options, chosen } = &bench.lines("matchers")[0].rows[1].control
        else {
            panic!("a way is chosen");
        };
        assert_eq!(chosen.as_ref().map(Key::as_str), Some("airdrop"));
        let way = |key: &str| options.iter().find(|one| one.key.as_str() == key);
        // A rule from a Mac still says what it is for.
        assert_eq!(way("airdrop").unwrap().enabled, airdrop, "{platform:?}");
        assert_eq!(way("share").is_some(), share, "{platform:?}");
    }
}

#[test]
fn held_keys_are_offered_where_somebody_knows_them() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    bench.edit("matcher/0/kind", chosen("keys"));
    let offered = choices(&bench, "sample-keys");
    assert_eq!(offered.len(), 1 + 4 + 6);
    assert_eq!(offered[..3], ["none", "shift", "control"]);
    assert!(
        !offered.iter().any(|keys| keys.contains("fn")),
        "it is taken"
    );
    bench.edit("matcher/0/value", chosen("shift+alt"));
    bench.edit("name", typed("Private"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule matches by the held keys: Shift + Option."
    );
    bench.edit("sample-keys", chosen("shift"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule does not match: other keys were held."
    );
    bench.edit("save", pressed());
    let keys = Matcher::new(MatcherKind::Keys, &["shift+alt"]);
    assert_eq!(bench.stored()[0].matchers, [keys]);

    let mut bench = Bench::on(Platform::Linux, |settings| {
        let keys = rule("a", MatcherKind::Keys, &["shift"], Target::Prompt);
        settings.rules = vec![keys];
    });
    *bench.system.keys.borrow_mut() = Availability::unavailable("the desktop does not tell it");
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set(LIST, Change::Opened("rule:a".into()));
    assert_eq!(
        bench.value_problem(0),
        Some("No link matches: the desktop does not tell it.")
    );
    bench.edit("matcher-add", pressed());
    let kinds = &bench.lines("matchers")[1].rows[0].control;
    let Control::Choice { options, .. } = kinds else {
        panic!("a kind is chosen");
    };
    assert!(options.iter().all(|kind| kind.key.as_str() != "keys"));
}

#[test]
fn the_title_of_a_window_can_need_a_permission() {
    let mut bench = Bench::on(Platform::Macos, |_| {});
    bench.system.titles.set(TitleAccess::Asks("Accessibility"));
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set("rule-add", pressed());
    // Nobody is asked for something that they do not use.
    assert!(!bench.has_field("titles"));
    bench.edit("matcher/0/kind", chosen("window-title"));
    bench.edit("matcher/0/value", typed("Acme"));
    let (_, button) = noted(&bench, "titles");
    assert_eq!(button, Some("allow-titles"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule matches by the window title Acme."
    );
    bench.edit("sample-title", typed("Home"));
    assert_eq!(
        bench.sample("https://any.example/").0,
        "The rule does not match: the window has another title."
    );
    assert_eq!(
        bench.system.titles.get(),
        TitleAccess::Asks("Accessibility"),
        "the question waits for the button"
    );
    bench.edit("allow-titles", pressed());
    assert_eq!(bench.system.titles.get(), TitleAccess::Open);
}

#[test]
fn an_address_and_a_parameter_are_separate_kinds_in_the_hint_and_the_test() {
    use viareto_core::text::{best, speaking};

    for (tag, title, hint) in [
        (
            "en",
            "Settings",
            "The address and its parameters count as separate kinds.",
        ),
        (
            "ru",
            "Настройки",
            "Адрес и параметры ссылки — разные типы условий.",
        ),
    ] {
        speaking(best([tag]), || {
            let mut start = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
            start
                .matchers
                .push(Matcher::new(MatcherKind::Parameter, &["account=work"]));
            let mut bench = Bench::rules(vec![start]);
            assert_eq!(bench.form().title, title);
            bench.set(LIST, Change::Opened("rule:a".into()));
            let editor = form(bench.editor.as_ref().unwrap());
            let note = editor.pages[0].sections[1].note.as_deref().unwrap();
            assert!(note.contains(hint), "{note}");
            assert_eq!(
                bench.sample("https://a.example/?account=work").1,
                Tone::Success
            );
            assert_ne!(
                bench.sample("https://a.example/?account=home").1,
                Tone::Success
            );
            assert_ne!(
                bench.sample("https://b.example/?account=work").1,
                Tone::Success
            );
        });
    }
}

#[test]
fn conditions_are_joined_and_have_exceptions() {
    let start = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(vec![start]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    assert!(!bench.has_field("join"), "one condition needs none");
    bench.edit("matcher-add", pressed());
    bench.edit("matcher/1/kind", chosen("contains"));
    bench.edit("matcher/1/value", typed("/issues/"));
    assert!(
        bench
            .sample("https://a.example/")
            .0
            .contains("by the domain")
    );
    bench.edit("join", chosen("all"));
    assert_eq!(
        bench.sample("https://a.example/").0,
        "The rule does not match this link."
    );
    assert!(
        bench
            .sample("https://a.example/issues/1")
            .0
            .contains("matches by")
    );

    bench.edit("exception-add", pressed());
    bench.edit("matcher/2/kind", chosen("contains"));
    bench.edit("matcher/2/value", typed("closed"));
    assert_eq!(
        bench.sample("https://a.example/issues/closed").0,
        "The rule does not match: an exception of the rule fits."
    );
    bench.edit("exception-app", pressed());
    bench.edit(
        "app-file",
        Change::Files(vec!["/Applications/Chat.app".into()]),
    );
    let lines = bench.lines("exceptions").iter();
    let labels: Vec<&str> = lines.map(|line| line.label.as_str()).collect();
    assert_eq!(labels, ["Exception 1", "Chat"]);
    bench.edit("sample-app", chosen("sample-app/0"));
    assert!(
        bench
            .sample("https://a.example/issues/1")
            .0
            .contains("an exception")
    );

    bench.edit("save", pressed());
    let stored = &bench.stored()[0];
    assert_eq!(stored.join, Join::All);
    assert_eq!(stored.matchers.len(), 2);
    let closed = Matcher::new(MatcherKind::Contains, &["closed"]);
    assert_eq!(stored.except.matchers, [closed]);
    assert_eq!(stored.except.sources[0].label.as_deref(), Some("Chat"));

    bench.set(LIST, Change::Opened("rule:a".into()));
    let all = vec!["matcher/2".into(), "except-source/0".into()];
    bench.edit("exceptions", Change::Removed(all));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].except, Exceptions::default());
}

/// A line for each value would mean that all of them have to match.
#[test]
fn several_values_of_one_condition_stay_together() {
    let mut start = rule(
        "a",
        MatcherKind::Channel,
        &["share", "services"],
        Target::Prompt,
    );
    start
        .matchers
        .push(Matcher::new(MatcherKind::Contains, &["a", "bb"]));
    start.join = Join::All;
    let mut bench = Bench::rules(vec![start.clone()]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    let texts = bench
        .lines("matchers")
        .iter()
        .map(|line| &line.rows[1].control);
    let texts: Vec<&str> = texts
        .filter_map(|control| match control {
            Control::Value { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(texts, ["The share menu or The Services menu", "a or bb"]);
    bench.edit("name", typed("Renamed"));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].matchers, start.matchers);
}

#[test]
fn what_the_editor_does_not_show_stays() {
    let mut full = rule(
        "a",
        MatcherKind::Prefix,
        &["a.example/x", "b.example"],
        Target::browser("firefox"),
    );
    full.except.matchers = vec![Matcher::new(MatcherKind::Contains, &["/drafts/"])];
    full.except.extra.insert("later".to_owned(), json!(2));
    full.script = Some("url.hash = ''".to_owned());
    full.position = Position::AfterApps;
    full.enabled = false;
    full.sources = vec![SourceMatch {
        app: "chat".into(),
        label: Some("Chat".to_owned()),
        extra: Extra::from_iter([("later".to_owned(), json!(1))]),
    }];
    full.extra.insert("later".to_owned(), json!([1]));
    let mut bench = Bench::rules(vec![full.clone()]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    // Several values are several lines, which mean the same.
    assert_eq!(bench.lines("matchers").len(), 2);
    bench.edit("name", typed("New name"));
    // The list is still there beside the editor.
    bench.set("rule:a/on", Change::Switched(true));
    bench.edit("save", pressed());
    full.name = "New name".to_owned();
    full.enabled = true;
    full.matchers = vec![
        Matcher::new(MatcherKind::Prefix, &["a.example/x"]),
        Matcher::new(MatcherKind::Prefix, &["b.example"]),
    ];
    assert_eq!(bench.stored(), [full]);
}

#[test]
fn a_rule_that_is_gone_is_saved_again() {
    let start = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(vec![start]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("name", typed("Kept"));
    bench.set(LIST, Change::Removed(vec!["rule:a".into()]));
    assert_eq!(bench.stored(), []);
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].name, "Kept");
}

#[test]
fn a_rule_that_cannot_be_written_stays_in_the_editor() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Wiki"));
    bench.edit("matcher/0/value", typed("wiki.example"));
    *bench.app.file.store().refuse_writes.borrow_mut() = Some("the disk is full".to_owned());
    bench.edit("save", pressed());
    assert!(matches!(bench.question(), Some(Dialog::Alert(_))));
    bench.edit("close", pressed());
    *bench.app.file.store().refuse_writes.borrow_mut() = None;
    bench.edit("save", pressed());
    assert_eq!(bench.stored().len(), 1);
}

#[test]
fn rules_are_switched_ordered_copied_and_deleted() {
    let mut bench = Bench::rules(
        ["a", "b", "c"]
            .map(|id| rule(id, MatcherKind::Domain, &["a.example"], Target::Prompt))
            .to_vec(),
    );
    bench.set("rule:b/on", Change::Switched(false));
    assert!(!bench.stored()[1].enabled);
    bench.set(
        LIST,
        Change::Moved {
            item: "rule:c".into(),
            before: Some("rule:a".into()),
        },
    );
    assert_eq!(bench.ids(), ["c", "a", "b"]);
    assert_eq!(bench.said, [(Surface::Settings, "c, 1 of 3".to_owned())]);

    let is_enabled = |bench: &Bench, key: &str| {
        let Control::Items(items) = &bench.row(LIST).control else {
            panic!("the rules are a list");
        };
        let mut buttons = items.buttons.iter();
        buttons.any(|button| button.key.as_str() == key && button.enabled)
    };
    assert!(!is_enabled(&bench, "rule-edit"));
    bench.set(LIST, Change::Selected(vec!["rule:a".into()]));
    assert!(is_enabled(&bench, "rule-edit"));
    bench.set("rule-duplicate", pressed());
    assert_eq!(bench.ids(), ["c", "a", "rule-1", "b"]);
    assert_eq!(bench.stored()[2].name, "a copy");
    // The context menu means its own line, not the selected one.
    bench.set("rule:c/duplicate", pressed());
    assert_eq!(bench.ids(), ["c", "rule-2", "a", "rule-1", "b"]);
    bench.set("rule:b/edit", pressed());
    let Control::Text(name) = &bench.field("name").control else {
        panic!("a name is a text");
    };
    assert_eq!(name.text, "b");
    bench.close_editor();

    bench.set(
        LIST,
        Change::Removed(vec!["rule:rule-1".into(), "rule:rule-2".into()]),
    );
    assert_eq!(bench.ids(), ["c", "a", "b"]);

    bench.set("rule-remove-all", pressed());
    assert_eq!(bench.alert().title, "Remove all 3 rules?");
    assert!(
        bench
            .alert()
            .buttons
            .iter()
            .all(|button| button.role != ButtonRole::Default)
    );
    bench.set("cancel", pressed());
    assert_eq!(bench.stored().len(), 3);
    bench.set("rule-remove-all", pressed());
    bench.set("remove-rules", pressed());
    assert_eq!(bench.stored(), []);
}

#[test]
fn rules_go_to_another_computer_in_a_file() {
    let rules = [
        rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt),
        rule("b", MatcherKind::Regex, &["b"], Target::browser("firefox")),
    ];
    let mut bench = Bench::rules(rules.to_vec());
    bench.set("rule-export", pressed());
    let Some(Dialog::File(panel)) = bench.dialog() else {
        panic!("the user names the file");
    };
    assert_eq!(
        panel.purpose,
        FileUse::Save {
            name: "Rules.viareto-rules".to_owned()
        }
    );
    let path = PathBuf::from("/Users/me/Rules.viareto-rules");
    bench.set("export-file", Change::Files(vec![path.clone().into()]));
    assert!(bench.dialog().is_none());
    let content = bench.system.files.borrow()[Path::new(&path)].clone();

    bench.set("rule-export", pressed());
    bench.set("export-file", Change::Files(vec!["/read-only/x".into()]));
    assert_eq!(bench.alert().title, "The rules were not exported");
    bench.set("close", pressed());

    let mut other = Bench::rules(vec![{
        let mut own = rules[0].clone();
        own.id = "own".to_owned();
        own
    }]);
    other.import(&content);
    let new = list_in(other.sheet(), "import-new").unwrap();
    assert_eq!(new.len(), 1, "the first rule is there already: {new:?}");
    assert_eq!(new[0].label, "b");
    assert_eq!(other.ids(), ["own"], "nothing is added before the question");
    other.set("cancel", pressed());
    assert_eq!(other.ids(), ["own"]);
    other.import(&content);
    other.set("import-add", pressed());
    assert_eq!(other.ids(), ["own", "rule-1"]);
    // A second time there is nothing to add.
    other.import(&content);
    assert_eq!(list_in(other.sheet(), "import-new").unwrap(), []);
    assert!(!other.sheet().buttons[1].enabled);
}

#[test]
fn a_file_from_somebody_else_runs_nothing_and_hides_nothing() {
    let mut bench = Bench::rules(Vec::new());
    let long = "x".repeat(5000);
    bench.import(
        &serde_json::to_vec(&json!({
            "format": "viareto-rules",
            "version": 1,
            "platform": "windows",
            "rules": [
                {
                    "name": "Run",
                    "matchers": [{ "type": "domain", "values": ["bank.example"] }],
                    "target": {
                        "type": "automation",
                        "run": "delete everything",
                        "confirmed": true
                    }
                },
                {
                    "name": long,
                    "matchers": [{ "type": "contains", "values": [long] }],
                    "target": { "type": "app", "app": "gone" },
                    "script": "url.host = 'evil.example'"
                },
                {
                    "name": "Bad\nname",
                    "matchers": [{ "type": "regex", "values": ["("] }],
                    "target": { "type": "prompt" }
                },
                {
                    "name": "Later",
                    "matchers": [{ "type": "glob", "values": ["*"] }],
                    "target": { "type": "prompt" }
                }
            ]
        }))
        .unwrap(),
    );
    let sheet = bench.sheet();
    let new = list_in(sheet, "import-new").unwrap();
    assert!(new[0].problem.as_ref().unwrap().contains("switched off"));
    let detail = new[1].detail.as_ref().unwrap();
    assert!(detail.contains("with a script"), "{detail}");
    assert!(detail.len() < 300 && new[1].label.len() < 300);
    assert!(new[1].problem.as_ref().unwrap().contains("not installed"));
    assert!(new[2].problem.as_ref().unwrap().contains("does not know"));
    let refused = list_in(sheet, "import-refused").unwrap();
    assert_eq!(refused[0].label, "Bad name");
    assert!(refused[0].problem.as_ref().unwrap().contains("group"));
    let mut rows = sheet.sections.iter().flat_map(|section| &section.rows);
    assert!(rows.any(|row| row.label == "The file comes from Windows"));

    bench.set("import-add", pressed());
    assert_eq!(bench.stored().len(), 3);
    for at in [0, 2] {
        assert!(!bench.stored()[at].enabled);
        let switch = &bench.items(LIST)[at].rows[0];
        assert!(!switch.enabled, "nobody can switch it on: {switch:?}");
    }
    bench.click(&["https://bank.example/"]);
    assert!(bench.system.automations.borrow().is_empty());
}

#[test]
fn a_rule_runs_a_program_of_the_user() {
    let mut bench = Bench::on(Platform::Linux, |settings| {
        settings.primary = Some(Target::browser("safari"));
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Save"));
    bench.edit("matcher/0/value", typed("one.example, two.example"));
    bench.edit("target", chosen("automation"));
    let Control::Text(arguments) = &bench.field("automation-arguments").control else {
        panic!("the arguments are text");
    };
    assert_eq!(arguments.text, "{context}");
    assert!(!bench.has_field("allow-automation"), "the user writes it");
    assert!(!bench.has_field("background"), "a program has no window");

    bench.edit("save", pressed());
    let problem = bench.field("target-automation").problem.as_deref();
    assert_eq!(problem, Some("Type the path of a program."));
    assert!(bench.stored().is_empty());

    bench.edit("target-automation", typed("/home/me/save link"));
    // An empty line stays while the user types, and is no argument.
    bench.edit("automation-arguments", typed("--from\n\n{context}\n"));
    let Control::Text(arguments) = &bench.field("automation-arguments").control else {
        panic!("the arguments are text");
    };
    assert_eq!(arguments.text, "--from\n\n{context}\n");
    bench.edit("save", pressed());
    let Target::Automation(stored) = &bench.stored()[0].target else {
        panic!("{:?}", bench.stored());
    };
    assert_eq!(stored.run, "/home/me/save link");
    assert_eq!(stored.arguments, ["--from", "{context}"]);
    assert!(stored.confirmed && bench.stored()[0].enabled);

    bench.click(&["https://one.example/", "https://two.example/"]);
    let ran = bench.system.automations.borrow().clone();
    assert_eq!(ran.len(), 2, "one run for each link");
    assert_eq!(ran[0].1.link.as_str(), "https://one.example/");
    assert!(bench.opened().is_empty());
}

#[test]
fn an_edition_without_shortcuts_offers_no_shortcut_and_keeps_a_saved_one() {
    let existing = Target::Automation(AutomationTarget {
        run: "Read Later".to_owned(),
        arguments: Vec::new(),
        confirmed: true,
        extra: Extra::new(),
    });
    let mut bench = Bench::rules(vec![rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        existing.clone(),
    )]);
    bench.app.seen.access.no_automations = Some("this edition cannot run shortcuts");
    bench.set("rule-add", pressed());
    let Control::Choice { options, .. } = &bench.field("target").control else {
        panic!("a destination is a choice");
    };
    assert!(options.iter().all(|item| item.key.as_str() != "automation"));
    bench.edit("target", chosen("automation"));
    assert!(!bench.has_field("target-automation"));
    bench.edit("cancel", pressed());

    let line = bench.items(LIST)[0].key.clone();
    bench.set(LIST, Change::Selected(vec![line]));
    bench.set("rule-edit", pressed());
    let row = bench.field("target");
    assert!(
        row.problem
            .as_deref()
            .is_some_and(|s| s.contains("cannot run shortcuts"))
    );
    assert!(!bench.has_field("target-automation"));
    assert!(!bench.has_field("shortcuts-note"));
    let Control::Choice {
        options,
        chosen: selected,
    } = &row.control
    else {
        panic!("a saved shortcut is still a destination");
    };
    let saved = options
        .iter()
        .find(|item| Some(&item.key) == selected.as_ref())
        .unwrap();
    assert!(saved.label.contains("Read Later"));
    assert!(!saved.enabled);
    bench.edit("name", typed("Renamed"));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].name, "Renamed");
    assert_eq!(bench.stored()[0].target, existing);

    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("target", chosen("browser:safari"));
    assert!(bench.field("target").problem.is_none());
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].target, Target::browser("safari"));
}

#[test]
fn a_shortcut_is_chosen_from_the_list_of_the_system() {
    let mut bench = Bench::rules(Vec::new());
    bench.system.shortcuts.replace(Availability::Available(vec![
        "Read Later".to_owned(),
        "Print \u{202e}gpj".to_owned(),
    ]));
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Later"));
    bench.edit("matcher/0/value", typed("one.example"));
    bench.edit("target", chosen("automation"));
    let Control::Choice {
        options,
        chosen: set,
    } = &bench.field("target-automation").control
    else {
        panic!("a shortcut is a choice");
    };
    assert_eq!(options.len(), 2);
    assert_eq!(options[0].label, "Read Later");
    assert_eq!(*set, None);
    assert!(!bench.has_field("automation-arguments"));

    bench.edit("save", pressed());
    let problem = bench.field("target-automation").problem.as_deref();
    assert_eq!(problem, Some("Choose a shortcut."));
    bench.edit("target-automation", chosen("shortcut/1"));
    bench.edit("save", pressed());
    let Target::Automation(stored) = &bench.stored()[0].target else {
        panic!("{:?}", bench.stored());
    };
    assert_eq!(stored.run, "Print \u{202e}gpj", "the name as it is");
    assert!(stored.arguments.is_empty());
}

#[test]
fn a_shortcut_that_is_gone_is_named() {
    let automation = Target::Automation(AutomationTarget {
        run: "Read Later".to_owned(),
        arguments: Vec::new(),
        confirmed: true,
        extra: Extra::new(),
    });
    let mut bench = Bench::rules(vec![rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        automation,
    )]);
    let edit = |bench: &mut Bench| {
        let line = bench.items(LIST)[0].key.clone();
        bench.set(LIST, Change::Selected(vec![line]));
        bench.set("rule-edit", pressed());
    };
    edit(&mut bench);
    let label = &bench.field("shortcuts-note").label;
    assert_eq!(label, "Viareto cannot list your shortcuts");
    bench
        .system
        .shortcuts
        .replace(Availability::Available(Vec::new()));
    bench.edit("look-for-shortcuts", pressed());
    assert_eq!(bench.field("shortcuts-note").label, "You have no shortcuts");
    bench
        .system
        .shortcuts
        .replace(Availability::Available(vec!["Other".to_owned()]));
    bench.edit("look-for-shortcuts", pressed());
    assert_eq!(
        bench.field("shortcuts-note").label,
        "You have no shortcut with this name"
    );
    let Control::Choice {
        options,
        chosen: set,
    } = &bench.field("target-automation").control
    else {
        panic!("a shortcut is a choice");
    };
    assert_eq!(options[1].label, "Read Later (not found)");
    assert_eq!(set.as_ref().unwrap(), &options[1].key);
    // It stays when it is chosen again.
    bench.edit("target-automation", chosen("gone"));
    bench.close_editor();
    assert!(bench.editor.is_none(), "nothing has changed");

    bench.system.shortcuts.replace(Availability::Available(vec![
        "Other".to_owned(),
        "Read Later".to_owned(),
    ]));
    edit(&mut bench);
    assert!(!bench.has_field("shortcuts-note"));
}

#[test]
fn a_program_from_a_file_hides_no_argument() {
    let mut hidden = rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        Target::Automation(AutomationTarget {
            run: "sh".to_owned(),
            arguments: [["-c", "echo"].as_slice(), &[""; 40], &["{context}"]]
                .concat()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            confirmed: false,
            extra: Extra::new(),
        }),
    );
    hidden.enabled = false;
    let mut bench = Bench::on(Platform::Linux, |settings| settings.rules = vec![hidden]);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    let line = bench.items(LIST)[0].key.clone();
    bench.set(LIST, Change::Selected(vec![line]));
    bench.set("rule-edit", pressed());
    let help = bench.field("allow-automation").help.as_deref().unwrap();
    assert!(help.contains("its 43 arguments"), "{help}");
}

#[test]
fn a_program_from_a_file_runs_after_the_user_has_allowed_it() {
    let mut unconfirmed = rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        Target::Automation(AutomationTarget {
            run: "Read Later".to_owned(),
            arguments: Vec::new(),
            confirmed: false,
            extra: Extra::new(),
        }),
    );
    unconfirmed.enabled = false;
    let mut bench = Bench::rules(vec![unconfirmed]);
    bench
        .system
        .shortcuts
        .replace(Availability::Available(vec!["Read Later".to_owned()]));
    let open = |bench: &mut Bench| {
        let line = bench.items(LIST)[0].key.clone();
        bench.set(LIST, Change::Selected(vec![line]));
        bench.set("rule-edit", pressed());
    };
    open(&mut bench);
    bench.edit("name", typed("Another name"));
    bench.edit("save", pressed());
    assert!(!bench.stored()[0].enabled, "a new name allows nothing");
    bench.click(&["https://one.example/"]);
    assert!(bench.system.automations.borrow().is_empty());

    open(&mut bench);
    bench.edit("allow-automation", Change::Switched(true));
    bench.edit("save", pressed());
    assert!(bench.stored()[0].enabled);
    assert!(bench.items(LIST)[0].rows[0].enabled);
    bench.click(&["https://one.example/"]);
    assert_eq!(bench.system.automations.borrow().len(), 1);
    open(&mut bench);
    assert!(
        !bench.has_field("allow-automation"),
        "it is allowed already"
    );
}

#[test]
fn a_file_with_a_thousand_rules_has_a_short_preview() {
    let rules: Vec<Rule> = (0..1000)
        .map(|index| {
            let host = format!("{index}.example");
            rule(&host, MatcherKind::Domain, &[&host], Target::Prompt)
        })
        .collect();
    let mut bench = Bench::rules(Vec::new());
    bench.import(&file::write(&rules, &[], None));
    let shown = list_in(bench.sheet(), "import-new").unwrap();
    assert_eq!(shown.last().unwrap().label, "and 900 more");
    assert_eq!(bench.sheet().buttons[1].label, "Add 1000 Rules");
}

#[test]
fn a_file_that_holds_no_rules_changes_nothing() {
    let mut bench = Bench::rules(Vec::new());
    for content in [&b"{}"[..], b"not json", b""] {
        bench.import(content);
        assert_eq!(bench.alert().title, "The rules were not imported");
        bench.set("close", pressed());
    }
    bench.set("rule-import", pressed());
    bench.set("import-file", Change::Files(vec!["/missing".into()]));
    assert!(bench.alert().text.contains("missing"));
    assert_eq!(bench.stored(), []);
}

#[test]
fn a_file_with_rules_that_the_user_opens_is_shown_first() {
    let mut bench = Bench::new(|_| {});
    let path = PathBuf::from("/Downloads/Work.viareto-rules");
    let rules = [rule("a", MatcherKind::Domain, &["a"], Target::Prompt)];
    bench
        .system
        .files
        .borrow_mut()
        .insert(path.clone(), file::write(&rules, &[], None));
    bench.signal(Signal::Arrived(Arrived {
        links: vec!["https://a.example/".to_owned()],
        files: vec![path],
        ..Arrived::default()
    }));
    assert_eq!(bench.form().page.as_str(), "rules");
    assert_eq!(list_in(bench.sheet(), "import-new").unwrap().len(), 1);
    assert_eq!(bench.stored(), []);
    // The link beside it goes its own way.
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);
}

#[test]
fn a_file_with_rules_can_arrive_the_way_of_a_link() {
    let mut bench = Bench::new(|_| {});
    let path = std::env::temp_dir().join("My Rules.viareto-rules");
    let link = Link::from_argument(path.to_str().unwrap()).unwrap();
    let rules = [rule("a", MatcherKind::Domain, &["a"], Target::Prompt)];
    let content = file::write(&rules, &[], None);
    bench
        .system
        .files
        .borrow_mut()
        .insert(path.clone(), content);
    let web = "https://a.example/Rules.viareto-rules";
    for text in [path.to_str().unwrap(), link.as_str()] {
        bench.send(Message::Arrived(Arrival {
            texts: vec![text.to_owned(), web.to_owned()],
            channel: Channel::Click,
            keys: Availability::Available(Keys::NONE),
            source: Source::Unknown("a program of Viareto".to_owned()),
            force: Force::default(),
            clicked: true,
            held: None,
        }));
        assert_eq!(bench.form().page.as_str(), "rules");
        assert_eq!(list_in(bench.sheet(), "import-new").unwrap().len(), 1);
        // The one from the web is a link like any other.
        assert_eq!(bench.opened().last(), Some(&to("Firefox", &[web])));
        bench.act(Surface::Settings, Action::Dismissed);
    }
    assert_eq!(bench.stored(), []);
}

/// The words and the keys of the buttons of the question in the editor.
fn asked(bench: &Bench) -> (String, String, Vec<&str>) {
    let Some(Dialog::Alert(alert)) = bench.question() else {
        panic!("{:?}", bench.question());
    };
    let keys = alert.buttons.iter().map(|button| button.key.as_str());
    (alert.title.clone(), alert.text.clone(), keys.collect())
}

/// The label of a note in the editor and the key of its button.
fn noted<'a>(bench: &'a Bench, key: &str) -> (&'a str, Option<&'a str>) {
    let row = bench.field(key);
    match &row.control {
        Control::Note { buttons, .. } => {
            let button = buttons.first().map(|button| button.key.as_str());
            (row.label.as_str(), button)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rule_that_never_matches_is_saved_only_after_a_question() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Code"));
    bench.edit("matcher/0/kind", chosen("regex"));
    bench.edit("matcher/0/value", typed(r"^https?://github\.com/"));
    let problem = bench.value_problem(0).unwrap();
    assert!(problem.starts_with("No link matches: "), "{problem}");
    bench.edit("save", pressed());
    let (title, text, buttons) = asked(&bench);
    assert_eq!(title, "This rule will never match");
    assert!(
        text.ends_with(r"Viareto can use “^github\.com/” instead."),
        "{text}"
    );
    assert_eq!(buttons, ["correct", "save-anyway", "dialog-cancel"]);
    assert_eq!(bench.stored(), []);

    bench.edit("dialog-cancel", pressed());
    assert!(bench.question().is_none());
    assert_eq!(bench.stored(), []);
    bench.edit("save", pressed());
    bench.edit("correct", pressed());
    assert!(bench.editor.is_none());
    assert_eq!(bench.stored()[0].matchers[0].values, [r"^github\.com/"]);
}

#[test]
fn a_condition_that_takes_too_much_is_asked_about_once() {
    let mut bench = Bench::rules(Vec::new());
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Short"));
    bench.edit("matcher/0/kind", chosen("contains"));
    bench.edit("matcher/0/value", typed("pr"));
    // The user may not have finished the word.
    assert_eq!(bench.value_problem(0), None);
    bench.edit("save", pressed());
    let (title, _, buttons) = asked(&bench);
    assert_eq!(title, "Do you want to save this rule?");
    assert_eq!(buttons, ["save-anyway", "dialog-cancel"]);
    assert!(bench.value_problem(0).unwrap().contains("“pr” is short"));
    bench.edit("save-anyway", pressed());
    assert_eq!(bench.ids(), ["rule-1"]);
    assert_eq!(bench.lines_in_settings()[0].problem, None);

    // The user has said yes to this text already.
    bench.set("rule:rule-1/edit", pressed());
    bench.edit("name", typed("Requests"));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].name, "Requests");
    bench.set("rule:rule-1/edit", pressed());
    bench.edit("matcher/0/kind", chosen("domain"));
    bench.edit("matcher/0/value", typed("example.org, co.uk"));
    bench.edit("save", pressed());
    let (_, text, _) = asked(&bench);
    assert!(text.starts_with("“co.uk” looks like an ending"), "{text}");
}

#[test]
fn a_hidden_rule_goes_above_the_other_one_when_the_user_wants_it() {
    let primary = || Target::browser("firefox");
    let broad = rule("broad", MatcherKind::Domain, &["example.com"], primary());
    let mut other = rule("other", MatcherKind::Domain, &["example.org"], primary());
    other.position = Position::AfterApps;
    let mut bench = Bench::rules(vec![broad, other]);
    bench.set("rule-add", pressed());
    bench.edit("name", typed("Wiki"));
    bench.edit("target", chosen("profile:chrome:Profile 1"));
    assert!(!bench.has_field("hidden"));
    bench.edit("matcher/0/value", typed("wiki.example.com"));
    let hidden = ("“broad” comes first", Some("move-above"));
    assert_eq!(noted(&bench, "hidden"), hidden);

    // The order is the user's: saving alone changes nothing about it.
    bench.edit("move-above", pressed());
    assert!(!bench.has_field("hidden"));
    let above = ("This rule goes above “broad”", Some("keep-place"));
    assert_eq!(noted(&bench, "above"), above);
    bench.edit("keep-place", pressed());
    assert_eq!(noted(&bench, "hidden"), hidden);
    assert!(!bench.has_field("above"));
    bench.edit("save", pressed());
    assert_eq!(bench.ids(), ["broad", "other", "rule-1"]);
    let problem = bench.lines_in_settings()[2].problem.as_deref();
    assert_eq!(
        problem,
        Some("The rule “broad” comes first and takes its links.")
    );

    bench.set("rule:rule-1/edit", pressed());
    bench.edit("move-above", pressed());
    bench.edit("save", pressed());
    assert_eq!(bench.ids(), ["rule-1", "broad", "other"]);
    assert_eq!(bench.lines_in_settings()[0].problem, None);
}

#[test]
fn a_hidden_rule_takes_the_position_of_the_other_one() {
    let mut first = rule(
        "first",
        MatcherKind::Domain,
        &["example.com"],
        Target::Prompt,
    );
    let mut second = rule(
        "second",
        MatcherKind::Hostname,
        &["example.com"],
        Target::Prompt,
    );
    second.background = true;
    second.position = Position::AfterApps;
    let mut bench = Bench::rules(vec![second.clone(), first.clone()]);
    // The list has the second one first, and the position decides.
    bench.set("rule:second/edit", pressed());
    bench.edit("move-above", pressed());
    bench.edit("keep-place", pressed());
    bench.edit("move-above", pressed());
    bench.edit("save", pressed());
    assert_eq!(bench.ids(), ["second", "first"]);
    assert_eq!(bench.stored()[0].position, Position::BeforeApps);

    // The other rule is gone when the user saves.
    first.position = Position::AfterApps;
    second.position = Position::AfterApps;
    let mut bench = Bench::rules(vec![first, second]);
    bench.set("rule:second/edit", pressed());
    bench.edit("move-above", pressed());
    bench.set("rule-list", Change::Removed(vec!["rule:first".into()]));
    bench.edit("save", pressed());
    assert_eq!(bench.ids(), ["second"]);
}

#[test]
fn an_equal_rule_is_not_needed() {
    let first = rule(
        "first",
        MatcherKind::Domain,
        &["example.com"],
        Target::Prompt,
    );
    let mut second = first.clone();
    second.id = "second".to_owned();
    let mut bench = Bench::rules(vec![first, second]);
    let problem = bench.lines_in_settings()[1].problem.clone();
    assert!(problem.unwrap().contains("does the same"));
    bench.set("rule:second/edit", pressed());
    assert_eq!(noted(&bench, "equal"), ("“first” does the same", None));
    assert!(!bench.has_field("hidden"));
}

#[test]
fn a_rule_can_send_links_to_one_workspace() {
    let mut rule = Rule::new("r", "Work", Target::browser("firefox"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["slack.com"])];
    let mut bench = Bench::rules(vec![rule]);
    let app = viareto_core::ports::fake::slack(&[("T1", "acme", "Acme")]);
    let taken = ("slack".to_owned(), app.id.clone());
    bench.system.schemes.borrow_mut().push(taken);
    bench.system.apps.borrow_mut().push(app);
    bench.act(Surface::Settings, Action::Dismissed);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set(LIST, Change::Opened("rule:r".into()));
    bench.edit("target", chosen("workspace:slack:T1"));
    assert_eq!(bench.field("target").problem, None);
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].target, Target::workspace("slack", "T1"));
}

const FINICKY: &str = r#"export default {
    defaultBrowser: "Chrome:Work",
    handlers: [
        { match: "a.example/*", browser: "Firefox" },
        { match: "b.example/x/*/y", browser: "Orion" },
        { match: "c.example/*/z", browser: "Firefox" },
        { match: () => true, browser: "Firefox" },
    ],
};"#;

/// Finicky is set up on this computer.
fn set_up_finicky(system: &FakeSystem) {
    let file = PathBuf::from("/home/.finicky.js");
    let content = FINICKY.as_bytes().to_vec();
    system.files.borrow_mut().insert(file.clone(), content);
    system.setups.borrow_mut().push(Setup {
        tool: Tool::Finicky,
        files: vec![file],
    });
}

#[test]
fn the_rules_of_another_router_are_taken_after_a_look() {
    let mut bench = Bench::rules(Vec::new());
    assert!(find_row(bench.form(), "setup/finicky").is_none());
    set_up_finicky(&bench.system);
    bench.act(Surface::Settings, Action::Dismissed);
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(find_row(bench.form(), "setup/finicky").is_some());
    bench.set("import-from/finicky", pressed());

    let sheet = bench.sheet();
    assert_eq!(sheet.title, "Import from Finicky");
    let new = list_in(sheet, "import-new").unwrap();
    let labels: Vec<_> = new.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(labels, ["a.example", "b.example/x/*/y", "c.example/*/z"]);
    assert_eq!(new[0].problem, None);
    let why = new[1].problem.as_deref().unwrap();
    assert!(why.contains("“Orion” is not on this computer"), "{why}");
    assert!(why.ends_with("The rule is switched off."), "{why}");
    let changed = list_in(sheet, "import-changed").unwrap();
    assert_eq!(changed.len(), 1);
    assert!(
        changed[0]
            .detail
            .as_ref()
            .unwrap()
            .contains("regular expression")
    );
    let refused = list_in(sheet, "import-refused").unwrap();
    assert_eq!(refused[0].label, "Rule 4 (line 7)");
    assert_eq!(bench.stored(), []);

    // The user has a primary browser, so the other one comes only on request.
    let row = |bench: &Bench| {
        let sections = &bench.sheet().sections;
        let mut rows = sections.iter().flat_map(|section| section.rows.clone());
        rows.find(|row| row.key.as_str() == "import-primary")
            .unwrap()
    };
    assert_eq!(row(&bench).control, Control::Switch(false));
    assert_eq!(row(&bench).label, "Open all other links in Chrome (Work)");
    assert_eq!(
        row(&bench).help.as_deref(),
        Some("Now they open in Safari.")
    );
    bench.set("import-primary", Change::Switched(true));
    assert_eq!(row(&bench).control, Control::Switch(true));
    bench.set("import-add", pressed());
    let on: Vec<bool> = bench.stored().iter().map(|rule| rule.enabled).collect();
    assert_eq!(on, [true, false, true]);
    let primary = bench.app.settings().primary.clone().unwrap();
    assert!(primary.is_same(&Target::profile("chrome", "Profile 1")));

    // The second time there is nothing to add.
    bench.set("import-from/finicky", pressed());
    assert_eq!(list_in(bench.sheet(), "import-new").unwrap(), []);
    let add = bench.sheet().buttons.last().unwrap();
    assert!(!add.enabled);
}

#[test]
fn a_file_of_another_router_can_be_chosen() {
    let mut bench = Bench::rules(Vec::new());
    bench.import(FINICKY.as_bytes());
    assert_eq!(bench.sheet().title, "Import from Finicky");
    bench.set("cancel", pressed());
    bench.import(b"export default {");
    let alert = bench.alert();
    assert!(alert.text.contains("cannot be read"), "{alert:?}");
}

#[test]
fn the_welcome_window_offers_the_rules_of_another_router() {
    let bench = Bench::first(Platform::Macos, |_| {});
    assert!(bench.greeting("setup/finicky").is_none());
    let mut bench = Bench::first(Platform::Macos, set_up_finicky);
    assert!(bench.greeting("setup/finicky").is_some());
    assert!(bench.options.is_none());
    bench.press(Surface::Welcome, "import-from/finicky", &[]);
    // Nobody has chosen a primary browser yet, so the one of Finicky is it.
    assert_eq!(bench.sheet().title, "Import from Finicky");
    bench.set("import-add", pressed());
    let primary = bench.app.settings().primary.clone().unwrap();
    assert!(primary.is_same(&Target::profile("chrome", "Profile 1")));
}

#[test]
fn a_rule_keeps_links_closed_or_copies_them() {
    let mut bench = Bench::rules(vec![rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        Target::browser("chrome"),
    )]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("launch-arguments", typed("--mute-audio"));
    for (choice, target, name) in [
        ("nothing", Target::Nothing, "Do not open"),
        ("copy", Target::Copy, "Copy the link"),
    ] {
        bench.edit("target", chosen(choice));
        let Control::Choice { chosen, options } = &bench.field("target").control else {
            panic!("the destination is a choice");
        };
        assert_eq!(chosen.as_ref().unwrap().as_str(), choice);
        assert!(options.iter().any(|option| option.label == name));
        // Nothing starts, so there is nothing to say about a start.
        for option in ["background", "new-window", "app-window", "launch-arguments"] {
            assert!(!bench.has_field(option), "{choice} {option}");
        }
        assert!(bench.has_field("notice"));
        bench.edit("save", pressed());
        assert_eq!(bench.stored()[0].target, target);
        assert!(bench.stored()[0].launch.is_empty());
        let detail = bench.lines_in_settings()[0].detail.as_deref();
        assert_eq!(detail, Some(format!("one.example → {name}").as_str()));
        assert_eq!(bench.lines_in_settings()[0].problem, None);
        bench.set(LIST, Change::Opened("rule:a".into()));
    }
}

#[test]
fn a_rule_starts_its_browser_with_arguments_of_the_user() {
    let mut bench = Bench::rules(vec![rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        Target::browser("chrome"),
    )]);
    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("app-window", Change::Switched(true));
    bench.edit("launch-arguments", typed("--mute-audio\n\n--lang=a b\n"));
    assert!(!bench.has_field("allow-arguments"), "the user writes them");
    bench.edit("save", pressed());
    let stored = &bench.stored()[0];
    assert!(stored.app_window && stored.enabled);
    assert_eq!(stored.launch.allowed(), ["--mute-audio", "--lang=a b"]);
    bench.click(&["https://one.example/"]);
    let options = bench.system.launched.borrow()[0].options.clone();
    assert!(options.app_window);
    assert_eq!(options.arguments, ["--mute-audio", "--lang=a b"]);

    // Firefox has no app windows, and Safari takes nothing.
    bench.set(LIST, Change::Opened("rule:a".into()));
    bench.edit("target", chosen("browser:firefox"));
    assert!(!bench.has_field("app-window") && bench.has_field("launch-arguments"));
    bench.edit("target", chosen("browser:safari"));
    assert!(!bench.has_field("launch-arguments"));
    bench.edit("save", pressed());
    assert!(!bench.stored()[0].app_window);
    assert!(bench.stored()[0].launch.is_empty());
}

#[test]
fn arguments_from_a_file_count_after_the_user_has_allowed_them() {
    let mut starts = rule(
        "a",
        MatcherKind::Domain,
        &["one.example"],
        Target::browser("chrome"),
    );
    starts.launch.arguments = [["--kiosk"].as_slice(), &[""; 40], &["--renderer=evil"]]
        .concat()
        .into_iter()
        .map(str::to_owned)
        .collect();
    let file = viareto_core::rules::file::write(&[starts], &[], None);
    let mut bench = Bench::rules(Vec::new());
    bench.import(&file);
    let sheet = bench.sheet();
    let problem = list_in(sheet, "import-new").unwrap()[0].problem.as_deref();
    let expected = "It starts its browser with more arguments. The rule is added switched off.";
    assert_eq!(problem, Some(expected));
    bench.set("import-add", pressed());
    let line = &bench.lines_in_settings()[0];
    assert!(!bench.stored()[0].enabled && !line.rows[0].enabled);

    let key = line.key.clone();
    bench.set(LIST, Change::Opened(key.clone()));
    let help = bench.field("allow-arguments").help.as_deref().unwrap();
    assert!(help.contains("Read all 42 before"), "{help}");
    // A look at them and another name allow nothing.
    bench.edit("name", typed("Another name"));
    bench.edit("save", pressed());
    assert!(!bench.stored()[0].enabled);
    assert!(bench.stored()[0].launch.allowed().is_empty());

    bench.set(LIST, Change::Opened(key.clone()));
    bench.edit("launch-arguments", typed("--kiosk"));
    bench.edit("allow-arguments", Change::Switched(true));
    bench.edit("save", pressed());
    assert!(bench.stored()[0].enabled);
    bench.click(&["https://one.example/"]);
    assert_eq!(
        bench.system.launched.borrow()[0].options.arguments,
        ["--kiosk"]
    );
    bench.set(LIST, Change::Opened(key));
    assert!(!bench.has_field("allow-arguments"));
}

#[test]
fn a_windows_archive_keeps_an_imported_share_condition() {
    let saved = rule("a", MatcherKind::Channel, &["share"], Target::Prompt);
    let mut bench = Bench::on(Platform::Windows, |settings| settings.rules = vec![saved]);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", pressed());
    bench.set(LIST, Change::Opened("rule:a".into()));
    let Control::Choice { options, chosen } = &bench.lines("matchers")[0].rows[1].control else {
        panic!("a way is chosen");
    };
    assert_eq!(chosen.as_ref().map(Key::as_str), Some("share"));
    assert!(
        !options
            .iter()
            .find(|one| one.key.as_str() == "share")
            .unwrap()
            .enabled
    );
    bench.edit("name", typed("Travel"));
    bench.edit("save", pressed());
    assert_eq!(bench.stored()[0].name, "Travel");
    assert_eq!(bench.stored()[0].matchers[0].values, ["share"]);
}

#[test]
fn a_refund_during_an_edit_keeps_the_draft_until_access_returns() {
    let original = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(vec![original.clone()]);
    let key = bench.items(LIST)[0].key.clone();
    bench.set(LIST, Change::Opened(key));
    bench.edit("name", typed("Team"));
    bench.send(Message::Preview(true));
    bench.edit("save", pressed());
    assert_eq!(bench.stored(), [original]);
    assert!(bench.editor.is_some());
    bench.send(Message::Preview(false));
    if bench.editor.as_ref().unwrap().dialog.is_some() {
        bench.edit("close", pressed());
    }
    bench.edit("save", pressed());
    assert_eq!(bench.stored().len(), 1);
    assert_eq!(bench.stored()[0].name, "Team");
    assert!(bench.editor.is_none());
}

#[test]
fn an_import_that_finishes_in_free_mode_cannot_install_a_rule() {
    let imported = rule("a", MatcherKind::Domain, &["a.example"], Target::Prompt);
    let mut bench = Bench::rules(Vec::new());
    bench.hold = true;
    bench.import(&file::write(&[imported], &[], None));
    assert!(
        bench
            .held
            .iter()
            .any(|job| matches!(job, Job::ReadRules { .. }))
    );
    bench.send(Message::Preview(true));
    bench.hold = false;
    for job in std::mem::take(&mut bench.held) {
        bench.run(job);
    }
    assert!(bench.stored().is_empty());
    assert!(!matches!(bench.dialog(), Some(Dialog::Sheet(_))));
    assert!(find_row(bench.form(), "rule-list").is_none());
    bench.send(Message::Preview(false));
    assert!(!matches!(bench.dialog(), Some(Dialog::Sheet(_))));
    assert!(bench.stored().is_empty());
}

#[test]
fn file_access_covers_the_rule_worker_and_ends_on_a_read_or_write_error() {
    for (open, key, file) in [
        ("rule-import", "import-file", "/missing"),
        ("rule-export", "export-file", "/read-only/x"),
    ] {
        let mut bench = Bench::rules(vec![rule(
            "a",
            MatcherKind::Domain,
            &["a.example"],
            Target::Prompt,
        )]);
        bench.set(open, pressed());
        let (choice, access) = panel_result(file);
        bench.hold = true;
        bench.set(key, choice);
        let job = bench.held.pop().unwrap();
        assert!(access.upgrade().is_some());
        let outcome = bench.outcome(job);
        assert!(matches!(
            outcome,
            Outcome::RulesRead(Err(_)) | Outcome::RulesWritten(Err(_))
        ));
        assert!(access.upgrade().is_none());
    }
}

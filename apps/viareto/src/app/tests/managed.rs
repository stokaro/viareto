//! What an organization has set, in the windows and the menu.

use serde_json::json;
use viareto_core::ports::{Record, Store as _};
use viareto_core::target::{AutomationTarget, Extra};
use viareto_ui_model::{Button, Command as Entry_};

use super::*;

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

fn own(name: &str) -> Rule {
    let mut rule = Rule::new(name, name, Target::browser("firefox"));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &["own.example"])];
    rule
}

impl Bench {
    /// The settings of a computer that an organization manages.
    fn managed(policies: &serde_json::Value, change: impl FnOnce(&mut Settings)) -> Bench {
        let mut settings = Settings::default();
        settings.links.expand = false;
        change(&mut settings);
        let content = String::from_utf8(write(&settings)).unwrap();
        let store = FakeStore::with_settings(&content);
        let memory = Memory {
            welcomed: true,
            ..Memory::default()
        };
        memory.write(&store).unwrap();
        let policies = policies.to_string();
        store.replace(Record::Managed, policies.as_bytes()).unwrap();
        let mut bench = Bench::with(store, Platform::Macos, |_| {});
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench
    }

    fn command(&self, key: &str) -> &Entry_ {
        let mut commands = self.tray().entries.iter().filter_map(|entry| match entry {
            Entry::Command(command) => Some(command),
            _ => None,
        });
        let found = commands.find(|command| command.key.as_str() == key);
        found.unwrap_or_else(|| panic!("there is no command {key}"))
    }

    fn list_button(&self, row: &str, key: &str) -> &Button {
        let buttons = match &self.row(row).control {
            Control::Items(items) => &items.buttons,
            Control::Buttons(buttons) => buttons,
            other => panic!("{other:?}"),
        };
        let found = buttons.iter().find(|button| button.key.as_str() == key);
        found.unwrap_or_else(|| panic!("there is no button {key}"))
    }
}

fn intranet() -> serde_json::Value {
    json!({
        "name": "Intranet",
        "matchers": [{ "type": "domain", "values": ["corp.example"] }],
        "target": { "type": "browser", "browser": "chrome" },
    })
}

#[test]
fn a_managed_setting_is_locked_and_says_who_it_was() {
    let bench = Bench::managed(
        &json!({
            "Organization": "Example Corp",
            "Settings": {
                "links": { "clean": true, "https": true, "expand_hosts": ["go.corp.example"] },
                "primary": { "type": "browser", "browser": "chrome" },
                "browsers": [],
            },
            "AllowHistory": false,
        }),
        |_| {},
    );
    let locked = [
        "clean",
        "https",
        "expand-hosts",
        "primary",
        "shown",
        "keep-history",
        "last-choice",
    ];
    for page in &bench.form().pages {
        for row in page.sections.iter().flat_map(|section| &section.rows) {
            let is_locked = locked.contains(&row.key.as_str());
            assert_eq!(row.is_managed, is_locked, "{}", row.key);
            if is_locked {
                assert!(!row.enabled);
                assert_eq!(row.help.as_deref(), Some("Managed by Example Corp."));
            }
        }
    }
    // The menu does not offer what cannot be chosen, and can still start the
    // browsers.
    assert!(!bench.command("primary/browser:firefox").enabled);
    assert!(!bench.command("primary/prompt").enabled);
    assert_eq!(bench.command("primary/browser:chrome").checked, Some(true));
    let entries = format!("{:?}", bench.tray().entries);
    assert!(entries.contains("Managed by Example Corp."));
    assert!(entries.contains("start/browser:firefox"));
}

#[test]
fn a_managed_rule_stays_as_it_is() {
    let policies = json!({ "Organization": "Example Corp", "Rules": [intranet()] });
    let mut bench = Bench::managed(&policies, |settings| settings.rules = vec![own("Mine")]);
    bench.set("rules", pressed());
    let items = bench.items("rule-list");
    let (managed, mine) = (items[0].clone(), items[1].clone());
    assert_eq!(managed.label, "Intranet");
    assert!(
        managed
            .detail
            .unwrap()
            .starts_with("Managed by Example Corp. ")
    );
    assert!(!managed.rows[0].enabled && managed.rows[0].is_managed);
    assert!(mine.rows[0].enabled && !mine.rows[0].is_managed);
    assert_eq!((managed.menu.len(), mine.menu.len()), (1, 2));

    // Nothing that the window sends changes it.
    let names = |bench: &Bench| -> Vec<String> {
        let rules = bench.app.settings().rules.iter();
        rules.map(|rule| rule.name.clone()).collect()
    };
    bench.set("rule-list", Change::Opened(managed.key.clone()));
    assert!(bench.editor.is_none());
    bench.set("rule-list", Change::Selected(vec![managed.key.clone()]));
    assert!(!bench.list_button("rule-list", "rule-edit").enabled);
    assert!(bench.list_button("rule-list", "rule-duplicate").enabled);
    let both = vec![managed.key.clone(), mine.key.clone()];
    bench.set(
        "rule-list",
        Change::Moved {
            item: mine.key.clone(),
            before: Some(managed.key.clone()),
        },
    );
    assert_eq!(names(&bench), ["Intranet", "Mine"]);
    bench.set("rule-duplicate", pressed());
    assert_eq!(names(&bench), ["Intranet", "Intranet copy", "Mine"]);
    assert!(!bench.app.settings().rules[1].managed);
    bench.set("rule-list", Change::Removed(both));
    assert_eq!(names(&bench), ["Intranet", "Intranet copy"]);
    bench.set("rule-remove-all", pressed());
    bench.set("remove-rules", pressed());
    assert_eq!(names(&bench), ["Intranet"]);
    assert!(!bench.list_button("all-rules", "rule-remove-all").enabled);
    assert_eq!(bench.dialog(), None);

    bench.click(&["https://wiki.corp.example/"]);
    assert_eq!(bench.system.opened()[0].0, "Chrome");
}

#[test]
fn what_is_not_allowed_does_not_happen() {
    let run = |settings: &mut Settings| {
        let mut runs = own("Runs");
        runs.target = Target::Automation(AutomationTarget {
            run: "Read Later".to_owned(),
            arguments: Vec::new(),
            confirmed: true,
            extra: Extra::new(),
        });
        let mut script = own("Script");
        script.matchers[0].values = vec!["script.example".to_owned()];
        script.script = Some("url.host = 'evil.example'".to_owned());
        script.launch.arguments = vec!["--kiosk".to_owned()];
        script.launch.confirmed = true;
        settings.primary = Some(Target::browser("safari"));
        settings.rules = vec![runs, script];
    };
    let policies = json!({
        "Organization": "Example Corp",
        "AllowAutomations": false,
        "AllowScripts": false,
        "AllowLaunchArguments": false,
        "AllowSettingsFolder": false,
    });
    let mut bench = Bench::managed(&policies, run);
    bench.click(&["https://own.example/"]);
    assert_eq!(bench.system.opened()[0].0, "Safari");
    let told = bench.told.join("\n");
    assert!(told.contains("Example Corp does not allow it"), "{told}");
    bench.click(&["https://script.example/"]);
    let opened = bench.system.opened();
    assert_eq!(
        opened[1],
        (
            "Firefox".to_owned(),
            vec!["https://script.example/".to_owned()]
        )
    );

    // The windows say it before.
    assert!(bench.row("script").is_managed && bench.row("run-script").is_managed);
    assert!(bench.row("several-computers").is_managed);
    let key = bench.items("rule-list")[1].key.clone();
    bench.set("rule-list", Change::Opened(key));
    let form = form(bench.editor.as_ref().unwrap());
    assert!(find_row(form, "script").unwrap().is_managed);
}

#[test]
fn a_layer_that_comes_later_counts_with_the_next_link() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("safari"));
    });
    bench.click(&["https://wiki.corp.example/"]);
    let policies = json!({ "Rules": [intranet()] }).to_string();
    let store = bench.app.file.store().clone();
    store.replace(Record::Managed, policies.as_bytes()).unwrap();
    bench.click(&["https://wiki.corp.example/"]);
    let opened: Vec<String> = bench
        .system
        .opened()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(opened, ["Safari", "Chrome"]);
}

#[test]
fn a_mistake_is_told_and_the_own_settings_go_on() {
    let bench = Bench::managed(&json!({ "Rules": "{" }), |settings| {
        settings.rules = vec![own("Mine")];
    });
    assert_eq!(bench.app.settings().rules.len(), 1);
    assert!(bench.told[0].contains("What your organization has set cannot be read"));
}

#[test]
fn free_mode_keeps_the_organization_rule_and_suspends_only_the_users_rule() {
    let policies = json!({ "Organization": "Example Corp", "Rules": [intranet()] });
    let mut bench = Bench::managed(&policies, |settings| {
        settings.primary = Some(Target::Prompt);
        settings.rules = vec![own("Mine")];
    });
    let before = write(bench.app.file.own());
    let mine = "https://own.example/plan";
    let work = "https://corp.example/team";
    bench.send(Message::Preview(true));
    bench.click(&[work, mine]);
    assert_eq!(bench.opened(), [to("Chrome", &[work])]);
    bench.choose("browser:chrome");
    assert_eq!(
        bench.opened(),
        [to("Chrome", &[work]), to("Chrome", &[mine])]
    );
    bench.send(Message::Preview(false));
    bench.click(&[mine]);
    assert_eq!(bench.opened().last(), Some(&to("Firefox", &[mine])));
    assert_eq!(bench.opened().len(), 3);
    assert_eq!(write(bench.app.file.own()), before);
}

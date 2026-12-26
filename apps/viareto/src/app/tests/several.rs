//! Destinations that name several browsers: in the settings, in the editor
//! for rules, in the menu, and what the user reads about them.

use viareto_core::ports::Record;
use viareto_core::settings::Level;
use viareto_core::target::{AppId, Several, Way};

use super::*;

fn chosen(key: &str) -> Change {
    Change::Chosen(key.into())
}

/// The keys of the choices of a row, and the chosen one.
fn choices(row: &Row) -> (Vec<String>, String) {
    let Control::Choice { options, chosen } = &row.control else {
        panic!("{} is no choice", row.key);
    };
    let keys = options.iter().map(|one| one.key.to_string()).collect();
    (keys, chosen.as_ref().unwrap().to_string())
}

fn names(items: &[Item]) -> Vec<&str> {
    items.iter().map(|item| item.label.as_str()).collect()
}

fn runs(bench: &Bench, apps: &[&str]) {
    let apps = apps.iter().map(|app| AppId::new(*app)).collect();
    *bench.system.running.borrow_mut() = Availability::Available(apps);
}

fn several(among: &[&str], otherwise: Option<&str>) -> Several {
    Several {
        among: among.iter().map(|id| Target::browser(*id)).collect(),
        otherwise: otherwise.map(|id| Box::new(Target::browser(id))),
        ..Several::default()
    }
}

#[test]
fn the_primary_browser_can_be_the_running_one() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("safari")));
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(find_row(bench.form(), "primary/among").is_none());
    bench.set("primary", chosen("running"));

    // The browser from before stands in, and the list begins with all.
    let primary = |bench: &Bench| bench.app.settings().primary.clone().unwrap();
    assert_eq!(
        primary(&bench),
        Way::Running.target(several(&[], Some("safari")))
    );
    assert_eq!(choices(bench.row("primary")).1, "running");
    assert_eq!(choices(bench.row("primary/otherwise")).1, "browser:safari");
    assert!(bench.items("primary/among").is_empty());
    let (keys, checked) = bench.commands();
    assert_eq!(checked, ["primary/several"]);
    assert!(keys.contains(&"primary/browser:safari".to_owned()));

    // The user names the browsers.
    for browser in ["browser:firefox", "profile:chrome:Profile 1"] {
        bench.set("primary/add", chosen(browser));
    }
    let left = choices(bench.row("primary/add")).0;
    assert!(!left.contains(&"browser:firefox".to_owned()));
    assert!(left.contains(&"browser:chrome".to_owned()));
    let work = "primary/among/profile:chrome:Profile 1";
    bench.set(
        "primary/among",
        Change::Moved {
            item: work.into(),
            before: Some("primary/among/browser:firefox".into()),
        },
    );
    assert_eq!(names(bench.items("primary/among"))[1], "Firefox");
    // The line keeps the keyboard, so a screen reader hears it from here.
    assert!(bench.said[0].1.ends_with(", 1 of 2"), "{:?}", bench.said);

    // It counts for the next link.
    runs(&bench, &["firefox", "safari"]);
    bench.click(&["https://a.example/"]);
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);

    // Another way to choose has the same browsers.
    bench.set("primary", chosen("last-used"));
    assert_eq!(primary(&bench).several().unwrap().1.among.len(), 2);
    bench.set(
        "primary/among",
        Change::Removed(vec!["primary/among/browser:firefox".into(), work.into()]),
    );
    assert!(bench.items("primary/among").is_empty());
    bench.set("primary/otherwise", chosen("default"));
    assert_eq!(primary(&bench), Way::LastUsed.target(Several::default()));

    // A single browser has no rows below it.
    bench.set("primary", chosen("browser:chrome"));
    assert!(find_row(bench.form(), "primary/among").is_none());
    assert_eq!(bench.commands().1, ["primary/browser:chrome"]);
}

#[test]
fn a_short_list_begins_with_the_shown_browsers() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("alternative", chosen("shortlist"));
    // Private windows are hidden until the user shows them.
    assert_eq!(
        names(bench.items("alternative/among")),
        [
            "Firefox",
            "Chrome",
            "Chrome (Home)",
            "Chrome (Work)",
            "Safari"
        ]
    );
    let all: Vec<Key> = bench
        .items("alternative/among")
        .iter()
        .map(|item| item.key.clone())
        .collect();
    bench.set("alternative/among", Change::Removed(all));
    // Nothing is left to ask about.
    assert!(bench.row("alternative/among").problem.is_some());
    assert!(bench.row("alternative").problem.is_some());
    bench.set("alternative/add", chosen("browser:safari"));
    assert_eq!(bench.row("alternative").problem, None);
    assert_eq!(names(bench.items("alternative/among")), ["Safari"]);
}

#[test]
fn nobody_can_choose_what_the_desktop_does_not_tell() {
    let mut bench = Bench::first(Platform::Linux, |system| {
        *system.last_used.borrow_mut() = Availability::unavailable("the desktop does not tell it");
    });
    bench.edit_file(|_| {});
    bench.signal(Signal::Reopened);
    bench.press(Surface::TrayMenu, "settings", &[]);
    let offered = choices(bench.row("primary")).0;
    assert!(offered.contains(&"running".to_owned()));
    assert!(!offered.contains(&"last-used".to_owned()));

    // Settings from another computer keep it, with the reason.
    bench.edit_file(|settings| settings.primary = Some(Target::LastUsed(Several::default())));
    bench.press(Surface::TrayMenu, "settings", &[]);
    let row = bench.row("primary");
    assert_eq!(choices(row).1, "last-used");
    assert_eq!(
        row.problem.as_deref(),
        Some("Nobody can tell which browser was used last, because the desktop does not tell it.")
    );
}

#[test]
fn a_rule_can_have_several_browsers() {
    let mut bench = Bench::new(|_| {});
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("rules", Change::Pressed(Vec::new()));
    bench.set("rule-add", Change::Pressed(Vec::new()));
    let edit = |bench: &mut Bench, key: &str, change: Change| {
        bench.act(Surface::RuleEditor, Action::Used(key.into(), change));
    };
    let row =
        |bench: &Bench, key: &str| find_row(form(bench.editor.as_ref().unwrap()), key).cloned();
    edit(&mut bench, "name", Change::Typed("Work".to_owned()));
    edit(
        &mut bench,
        "matcher/0/value",
        Change::Typed("work.example".to_owned()),
    );
    edit(&mut bench, "target", chosen("running"));
    // The primary browser stands in, whatever the rule had before.
    assert_eq!(
        choices(&row(&bench, "target/otherwise").unwrap()).1,
        "default"
    );
    edit(&mut bench, "target/add", chosen("browser:chrome"));
    edit(&mut bench, "target/add", chosen("browser:safari"));
    edit(&mut bench, "target/otherwise", chosen("browser:firefox"));
    // Which options it has depends on the link.
    assert!(row(&bench, "new-window").is_some());
    edit(&mut bench, "save", Change::Pressed(Vec::new()));
    let rule = &bench.app.settings().rules[0];
    let wanted = several(&["chrome", "safari"], Some("firefox"));
    assert_eq!(rule.target, Target::Running(wanted));
    let line = &bench.items("rule-list")[0];
    assert!(
        line.detail
            .as_deref()
            .unwrap()
            .contains("The running browser"),
        "{line:?}"
    );

    // A browser that is gone from all of them is a problem of the rule.
    bench
        .system
        .browsers
        .borrow_mut()
        .retain(|browser| browser.id.as_str() == "firefox");
    bench.press(Surface::TrayMenu, "settings", &[]);
    let line = &bench.items("rule-list")[0];
    assert!(line.problem.is_some(), "{line:?}");
}

#[test]
fn the_user_reads_why_it_was_this_browser() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Running(several(
            &["chrome", "safari"],
            Some("firefox"),
        )));
        settings.notices.links = Level::Every;
    });
    let told = |bench: &mut Bench| {
        bench.click(&["https://a.example/"]);
        bench.send(Message::Gathered);
        let notice = bench.notices.remove(0);
        format!("{}: {}", notice.title, notice.text)
    };
    // The log records only while its window is open.
    bench.press(Surface::TrayMenu, "log", &[]);
    runs(&bench, &["safari"]);
    let text = told(&mut bench);
    assert!(
        text.starts_with("Opened in Safari: a.example, because it was running."),
        "{text}"
    );
    runs(&bench, &[]);
    bench.calendar.pass(Duration::from_secs(60));
    let text = told(&mut bench);
    assert!(
        text.starts_with("Opened in Firefox: a.example, because none of its browsers was running."),
        "{text}"
    );
    let lines = bench.cells(Surface::Log);
    let why = "The running browser: Safari, because it was running";
    assert!(lines.iter().flatten().any(|cell| cell == why), "{lines:#?}");
}

#[test]
fn a_short_list_asks_with_its_browsers_only() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::Shortlist(several(&["safari", "firefox"], None)));
    });
    bench.click(&["https://a.example/"]);
    let entries: Vec<String> = bench
        .picker()
        .entries
        .iter()
        .map(|entry| entry.key.to_string())
        .collect();
    assert_eq!(entries, ["browser:safari", "browser:firefox"]);
    bench.choose("browser:firefox");
    assert_eq!(bench.opened(), [to("Firefox", &["https://a.example/"])]);
    let settings = bench.app.file.store().content(Record::Settings);
    assert!(settings.is_none_or(|text| text.contains("shortlist")));
}

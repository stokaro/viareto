//! The notice about a link that has gone somewhere, and the last links in the
//! menu.

use viareto_core::ports::Record;
use viareto_core::rules::{Matcher, MatcherKind, Rule};
use viareto_core::settings::Level;

use super::*;

/// Links to work.example open in Chrome.
fn with_rule(level: Level) -> Bench {
    Bench::new(|settings| {
        settings.primary = Some(Target::browser("safari"));
        settings.notices.links = level;
        settings.rules = vec![rule("work", "work.example", "chrome")];
    })
}

fn rule(id: &str, host: &str, browser: &str) -> Rule {
    let mut rule = Rule::new(id, id, Target::browser(browser));
    rule.matchers = vec![Matcher::new(MatcherKind::Domain, &[host])];
    rule
}

fn notice(bench: &Bench) -> &Notice {
    assert_eq!(bench.notices.len(), 1, "{:?}", bench.notices);
    &bench.notices[0]
}

fn labels(notice: &Notice) -> Vec<&str> {
    let buttons = notice.buttons.iter();
    buttons.map(|button| button.label.as_str()).collect()
}

fn pressed(bench: &mut Bench, button: Option<&str>) {
    let notice = bench.notices.remove(0).key;
    bench.signal(Signal::Noticed {
        notice,
        button: button.map(Into::into),
    });
}

/// The label of each of the last links in the menu, with its commands.
fn recent(bench: &Bench) -> Vec<(String, Vec<String>)> {
    let entries = &bench.tray().entries;
    let recent = entries.iter().find_map(|entry| match entry {
        Entry::Submenu(submenu) if submenu.label == "Recent Links" => Some(&submenu.entries),
        _ => None,
    });
    let links = recent.into_iter().flatten().map(|entry| {
        let Entry::Submenu(link) = entry else {
            panic!("{entry:?}");
        };
        let lines = link.entries.iter().map(|entry| match entry {
            Entry::Heading(text) => text.clone(),
            Entry::Command(command) => command.key.as_str().to_owned(),
            _ => panic!("{entry:?}"),
        });
        (link.label.clone(), lines.collect())
    });
    links.collect()
}

#[test]
fn a_rule_has_a_notice_that_names_it() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/a?secret=1"]);
    // The browser has started, and nothing has waited for the notice.
    assert_eq!(
        bench.opened(),
        [to("Chrome", &["https://work.example/a?secret=1"])]
    );
    assert!(bench.notices.is_empty());
    assert_eq!(bench.gathers, 1);

    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "Opened in Chrome");
    assert_eq!(
        notice.text,
        "work.example, by the rule “work”. The link stays open there if you open it elsewhere too."
    );
    assert_eq!(labels(notice), ["Open Elsewhere…", "Edit Rule…"]);

    // No rule matches this one.
    bench.notices.clear();
    bench.click(&["https://b.example/"]);
    assert_eq!(bench.gathers, 1);
}

#[test]
fn a_russian_notice_keeps_the_rule_name_and_hides_the_address() {
    use viareto_core::text::{best, speaking};

    speaking(best(["ru"]), || {
        let mut bench = with_rule(Level::Rules);
        bench.click(&["https://work.example/a?secret=1"]);
        bench.send(Message::Gathered);
        let notice = notice(&bench);
        assert_eq!(notice.title, "Открыто в Chrome");
        assert!(notice.text.starts_with("work.example — по правилу «work»."));
        assert!(!notice.text.contains("secret"));
        assert_eq!(
            labels(notice),
            ["Открыть в другом месте…", "Изменить правило…"]
        );
    });
}

#[test]
fn by_default_only_a_failure_has_a_notice() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("safari"));
        settings.rules = vec![rule("work", "work.example", "gone")];
    });
    bench.click(&["https://b.example/"]);
    assert_eq!(bench.gathers, 0);

    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "Opened in Safari instead");
    assert!(
        notice.text.starts_with(
            "work.example, by the rule “work”. gone cannot be used: it is not installed. The link"
        ),
        "{}",
        notice.text
    );
    assert_eq!(labels(notice), ["Open Elsewhere…", "Edit Rule…"]);
}

#[test]
fn a_link_that_did_not_open_can_be_asked_about() {
    let mut bench = Bench::new(|settings| settings.primary = Some(Target::browser("safari")));
    let broken = ["safari", "firefox"].map(Into::into);
    bench.system.broken.borrow_mut().extend(broken);
    bench.click(&["https://a.example/"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "A link did not open");
    assert!(!notice.text.contains("stays open"), "{}", notice.text);
    assert_eq!(labels(notice), ["Open Elsewhere…"]);

    pressed(&mut bench, Some("elsewhere"));
    // It is not open anywhere, so Escape alone does not say that all is well.
    assert_eq!(bench.picker().note, None);
    bench.choose("browser:chrome");
    assert_eq!(bench.opened(), [to("Chrome", &["https://a.example/"])]);
}

#[test]
fn the_same_link_opens_elsewhere_too() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    pressed(&mut bench, Some("elsewhere"));
    let note = bench.picker().note.clone().unwrap();
    assert_eq!(note.1, "It also stays open in Chrome");
    bench.choose("browser:firefox");
    let both = [
        to("Chrome", &["https://work.example/"]),
        to("Firefox", &["https://work.example/"]),
    ];
    assert_eq!(bench.opened(), both);
    // The user has chosen it, so there is no other notice.
    assert_eq!(bench.gathers, 1);
}

#[test]
fn links_for_one_browser_are_counted() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/a", "https://work.example/b"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "2 links opened in Chrome");
    assert_eq!(
        notice.text,
        "The links stay open there if you open them elsewhere too."
    );
    assert_eq!(labels(notice), ["Open Elsewhere…", "Edit Rule…"]);
}

#[test]
fn a_failure_is_in_the_notice_of_its_moment() {
    let mut bench = with_rule(Level::Rules);
    bench.edit_file(|settings| settings.rules.push(rule("old", "old.example", "gone")));
    bench.click(&["https://work.example/a", "https://work.example/b"]);
    bench.send(Message::Gathered);
    assert_eq!(notice(&bench).title, "2 links opened in Chrome");
    // One more comes at once, so the new notice stands for both.
    bench.click(&["https://old.example/"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "1 of 3 links did not go where it should");
    assert_eq!(
        notice.text,
        "gone cannot be used: it is not installed. Opened: 2 in Chrome, 1 in Safari. The links \
         stay open there if you open them elsewhere too."
    );
    assert_eq!(labels(notice), ["Open Elsewhere…", "Show Rules…"]);
}

#[test]
fn an_alert_keeps_its_links_when_others_come() {
    let mut bench = with_rule(Level::Rules);
    bench.edit_file(|settings| settings.rules.push(rule("old", "old.example", "gone")));
    bench.click(&["https://work.example/a"]);
    bench.send(Message::Gathered);
    pressed(&mut bench, None);
    let dialog = |bench: &Bench| bench.tray.as_ref().unwrap().dialog.clone();
    let before = dialog(&bench);
    bench.click(&["https://old.example/"]);
    bench.send(Message::Gathered);
    assert_eq!(dialog(&bench), before);
    assert_eq!(notice(&bench).title, "Opened in Safari instead");
    bench.press(Surface::TrayMenu, "elsewhere", &[]);
    let link = bench.picker().link.clone();
    assert_eq!(link.as_deref(), Some("https://work.example/a"));
}

#[test]
fn escape_leaves_the_link_where_it_is() {
    let mut bench = with_rule(Level::Every);
    bench.click(&["https://work.example/", "https://b.example/"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert_eq!(notice.title, "2 links opened");
    assert_eq!(
        notice.text,
        "Opened: 1 in Chrome, 1 in Safari. The links stay open there if you open them elsewhere too."
    );
    pressed(&mut bench, Some("elsewhere"));
    let waiting = bench.picker().waiting.clone().unwrap();
    assert_eq!(waiting.all.label, "2 links");
    assert!(waiting.links[0].detail.ends_with("open in Chrome"));

    bench.act(Surface::Picker, Action::Dismissed);
    assert!(bench.picker.is_none());
    let menu = bench.commands().0;
    assert!(!menu.contains(&"waiting".to_owned()), "{menu:?}");
    assert_eq!(bench.opened().len(), 2);
}

#[test]
fn without_a_picker_a_link_does_not_open_twice() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    bench.system.browsers.borrow_mut().clear();
    bench.signal(Signal::Opening(Surface::TrayMenu));
    pressed(&mut bench, Some("elsewhere"));
    assert!(bench.picker.is_none());
    bench.signal(Signal::Ending);
    assert_eq!(bench.opened().len(), 1);
}

#[test]
fn the_rule_opens_in_its_editor() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    pressed(&mut bench, Some("origin"));
    let editor = form(bench.editor.as_ref().unwrap());
    let name = &find_row(editor, "name").unwrap().control;
    assert!(
        matches!(name, Control::Text(field) if field.text == "work"),
        "{name:?}"
    );

    // Somebody has removed the rule, so there is nothing to edit.
    bench.act(Surface::RuleEditor, Action::Dismissed);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    bench.edit_file(|settings| settings.rules.clear());
    pressed(&mut bench, Some("origin"));
    assert!(bench.editor.is_none());
    assert_eq!(bench.form().page.as_str(), "rules");
}

#[test]
fn a_press_on_the_notice_shows_both_commands() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    pressed(&mut bench, None);
    let dialog = bench.tray.as_ref().unwrap().dialog.clone();
    let Some(Dialog::Alert(alert)) = dialog else {
        panic!("{dialog:?}");
    };
    let keys: Vec<&str> = alert.buttons.iter().map(|one| one.key.as_str()).collect();
    assert_eq!(keys, ["elsewhere", "origin", "close"]);
    bench.press(Surface::TrayMenu, "elsewhere", &[]);
    assert_eq!(bench.tray.as_ref().unwrap().dialog, None);
    assert!(bench.picker.is_some());
}

#[test]
fn the_menu_has_the_last_links_without_any_notice() {
    let mut bench = with_rule(Level::Never);
    assert_eq!(recent(&bench), []);
    bench.click(&["https://work.example/", "https://b.example/"]);
    assert_eq!(bench.gathers, 0);
    let links = recent(&bench);
    assert_eq!(
        links,
        [
            (
                "b.example in Safari".to_owned(),
                vec!["recent/2/elsewhere".to_owned()]
            ),
            (
                "work.example in Chrome".to_owned(),
                vec![
                    "Opened by the rule “work”".to_owned(),
                    "recent/1/elsewhere".to_owned(),
                    "recent/1/origin".to_owned(),
                ]
            ),
        ]
    );
    bench.press(Surface::TrayMenu, "recent/1/origin", &[]);
    assert!(bench.editor.is_some());
    bench.press(Surface::TrayMenu, "recent/2/elsewhere", &[]);
    assert_eq!(bench.picker().link.as_deref(), Some("https://b.example/"));
    // Nothing about links was written.
    assert_eq!(bench.app.file.store().content(Record::History), None);
    assert_eq!(bench.app.file.store().content(Record::Waiting), None);
}

#[test]
fn the_whole_address_shows_only_when_the_user_wants_it() {
    let mut bench = with_rule(Level::Rules);
    bench.edit_file(|settings| settings.notices.full_address = true);
    bench.click(&["https://work.example/a?b=1"]);
    bench.send(Message::Gathered);
    let notice = notice(&bench);
    assert!(notice.text.starts_with("https://work.example/a?b=1, by"));
    assert_eq!(recent(&bench)[0].0, "https://work.example/a?b=1 in Chrome");
}

#[test]
fn the_settings_take_effect_at_once() {
    let mut bench = with_rule(Level::Failures);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("link-notices", Change::Chosen("rules".into()));
    // This is the moment when the system may ask the user.
    assert_eq!(bench.asked_for_notices, 1);
    bench.signal(Signal::Notices(Err(ShellProblem::System(
        "They are turned off.".to_owned(),
    ))));
    let row = bench.row("link-notices");
    assert_eq!(row.problem.as_deref(), Some("They are turned off."));
    bench.click(&["https://work.example/"]);
    assert_eq!(bench.gathers, 1);
    bench.send(Message::Gathered);

    bench.set("link-notices", Change::Chosen("never".into()));
    assert_eq!(bench.asked_for_notices, 1);
    assert_eq!(bench.row("link-notices").problem, None);
    bench.click(&["https://work.example/"]);
    assert_eq!(bench.gathers, 1);
}

#[test]
fn a_rule_can_be_left_out() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.press(Surface::TrayMenu, "recent/1/origin", &[]);
    bench.act(
        Surface::RuleEditor,
        Action::Used("notice".into(), Change::Switched(false)),
    );
    bench.press(Surface::RuleEditor, "save", &[]);
    assert!(bench.app.settings().rules[0].quiet);
    bench.send(Message::Gathered);
    bench.click(&["https://work.example/"]);
    assert_eq!(bench.gathers, 1);
}

#[test]
fn the_notice_goes_with_the_program_and_an_old_one_opens_the_history() {
    let mut bench = with_rule(Level::Rules);
    bench.click(&["https://work.example/"]);
    bench.send(Message::Gathered);
    let key = notice(&bench).key.clone();
    bench.signal(Signal::Ending);
    assert!(bench.notices.is_empty());

    let mut bench = with_rule(Level::Rules);
    bench.signal(Signal::Noticed {
        notice: key,
        button: Some("elsewhere".into()),
    });
    assert!(bench.history.is_some());
    assert!(bench.picker.is_none());
}

#[test]
fn a_link_that_a_rule_keeps_closed_is_told_and_can_be_opened() {
    // Without a word it would look as if Viareto had lost the link.
    for level in [Level::Failures, Level::Rules] {
        let mut bench = Bench::new(|settings| {
            settings.primary = Some(Target::browser("safari"));
            settings.notices.links = level;
            settings.rules = vec![rule("no ads", "ads.example", "x")];
            settings.rules[0].target = Target::Nothing;
        });
        bench.click(&["https://ads.example/a"]);
        assert!(bench.opened().is_empty() && bench.told.is_empty());
        bench.send(Message::Gathered);
        let shown = notice(&bench);
        assert_eq!(shown.title, "A rule kept a link closed");
        assert_eq!(shown.text, "ads.example, by the rule “no ads”.");
        assert_eq!(labels(shown), ["Open Elsewhere…", "Edit Rule…"]);
        assert_eq!(
            recent(&bench)[0],
            (
                "ads.example, kept closed".to_owned(),
                [
                    "Kept closed by the rule “no ads”",
                    "recent/1/elsewhere",
                    "recent/1/origin"
                ]
                .map(str::to_owned)
                .to_vec()
            )
        );

        // The user wants it all the same, and from now on.
        pressed(&mut bench, Some("elsewhere"));
        assert_eq!(bench.picker().note, None, "it is open nowhere");
        let always = Action::Used("always".into(), Change::Switched(true));
        bench.act(Surface::Picker, always);
        bench.choose("browser:chrome");
        bench.click(&["https://ads.example/b"]);
        let chrome = |link| to("Chrome", &[link]);
        assert_eq!(
            bench.opened(),
            [
                chrome("https://ads.example/a"),
                chrome("https://ads.example/b")
            ]
        );
    }
}

#[test]
fn a_rule_that_says_nothing_keeps_links_closed_in_silence() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("safari"));
        settings.rules = vec![rule("no ads", "ads.example", "x")];
        settings.rules[0].target = Target::Nothing;
        settings.rules[0].quiet = true;
    });
    bench.click(&["https://ads.example/a"]);
    assert_eq!(bench.gathers, 0);
    assert_eq!(recent(&bench).len(), 1, "the menu knows it");
}

#[test]
fn links_that_opened_and_links_that_did_not_are_counted_apart() {
    let mut bench = Bench::new(|settings| {
        settings.primary = Some(Target::browser("safari"));
        settings.notices.links = Level::Every;
        settings.rules = vec![
            rule("no ads", "ads.example", "x"),
            rule("calls", "call.example", "x"),
        ];
        settings.rules[0].target = Target::Nothing;
        settings.rules[1].target = Target::Copy;
    });
    let calls = ["https://call.example/1", "https://call.example/2"];
    bench.click(&calls);
    bench.send(Message::Gathered);
    assert_eq!(notice(&bench).title, "Your rules copied 2 links");
    assert_eq!(
        bench.system.clipboard.borrow().as_deref(),
        Some(calls.join("\n").as_str())
    );

    bench.notices.clear();
    bench.calendar.pass(Duration::from_secs(60));
    bench.click(&[
        "https://a.example/",
        "https://ads.example/",
        "https://call.example/3",
        "https://b.example/",
    ]);
    bench.send(Message::Gathered);
    let shown = notice(&bench);
    assert_eq!(shown.title, "2 of 4 links opened");
    assert!(
        shown
            .text
            .starts_with("Copied: 1. Kept closed by a rule: 1. Opened: 2 in Safari."),
        "{}",
        shown.text
    );
}

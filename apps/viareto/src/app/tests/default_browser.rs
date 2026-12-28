//! Another app takes the links, and the user gives them back.

use super::*;

/// Viareto was the default browser when it ran last.
fn holding() -> Bench {
    let mut bench = Bench::new(|_| {});
    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    bench
}

fn lose(bench: &mut Bench, to: &str) {
    bench.default_browser(false, Some(to));
    bench.send(Message::RoleChanged);
}

fn buttons(bench: &Bench) -> Vec<&str> {
    let notice = bench.notices.first().expect("a notice");
    let buttons = notice.buttons.iter();
    buttons.map(|button| button.key.as_str()).collect()
}

fn pressed(bench: &mut Bench, button: Option<&str>) {
    let notice = bench.notices.remove(0).key;
    bench.signal(Signal::Noticed {
        notice,
        button: button.map(Into::into),
    });
}

fn memory(bench: &Bench) -> Memory {
    Memory::read(bench.app.file.store())
}

#[test]
fn a_loss_has_one_notice_and_a_mark() {
    let mut bench = holding();
    assert!(bench.notices.is_empty());
    assert!(!bench.tray().is_marked);

    lose(&mut bench, "safari");
    let notice = &bench.notices[0];
    assert_eq!(notice.title, "Viareto is no longer the default browser");
    assert!(notice.text.starts_with("Safari is the"), "{}", notice.text);
    assert_eq!(buttons(&bench), ["become-default", "do-not-warn"]);
    assert!(bench.tray().is_marked);
    assert_eq!(bench.tray().label, "Viareto, not the default browser");

    // The user has seen it, and it stays one notice whatever happens then.
    bench.notices.clear();
    bench.send(Message::RoleChanged);
    lose(&mut bench, "chrome");
    bench.signal(Signal::Opening(Surface::TrayMenu));
    assert!(bench.notices.is_empty());
    assert!(bench.tray().is_marked);
    // Nothing brings the links back but the user.
    assert_eq!(bench.claims, 0);
    assert!(bench.given.is_empty());

    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    assert!(!bench.tray().is_marked);
    assert_eq!(bench.tray().label, "Viareto");
    lose(&mut bench, "safari");
    assert_eq!(bench.notices.len(), 1);
    // The reason is gone, and so is the notice.
    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    assert!(bench.notices.is_empty());
}

#[test]
fn a_loss_while_viareto_did_not_run_is_told_at_the_start() {
    let mut bench = holding();
    let store = FakeStore::default();
    memory(&bench).write(&store).unwrap();
    bench = Bench::with(store, Platform::Linux, |system| {
        *system.default_browser.borrow_mut() = stands(false, Some("firefox"));
    });
    assert_eq!(bench.notices.len(), 1);
    assert!(bench.tray().is_marked);
    // The next start is quiet.
    let store = FakeStore::default();
    memory(&bench).write(&store).unwrap();
    bench = Bench::with(store, Platform::Linux, |system| {
        *system.default_browser.borrow_mut() = stands(false, Some("firefox"));
    });
    assert!(bench.notices.is_empty());
    assert!(bench.tray().is_marked);
}

#[test]
fn a_part_of_the_links_can_be_lost() {
    let mut bench = holding();
    *bench.system.default_browser.borrow_mut() = Availability::Available(DefaultBrowser {
        http: Some("viareto".into()),
        https: Some("chrome".into()),
    });
    bench.send(Message::RoleChanged);
    let notice = &bench.notices[0];
    assert_eq!(notice.title, "Some links do not come to Viareto any more");
    assert!(
        notice.text.contains("Chrome those with https"),
        "{notice:?}"
    );
}

#[test]
fn a_notice_does_what_its_buttons_say() {
    let mut bench = holding();
    lose(&mut bench, "safari");
    pressed(&mut bench, Some("become-default"));
    assert_eq!(bench.claims, 1);
    bench.default_browser(true, None);
    bench.signal(Signal::Claimed(Ok(())));
    assert!(!bench.tray().is_marked);

    lose(&mut bench, "safari");
    pressed(&mut bench, None);
    assert_eq!(bench.form().page.as_str(), "general");
    assert_eq!(bench.claims, 1);
    bench.act(Surface::Settings, Action::Dismissed);

    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    lose(&mut bench, "safari");
    pressed(&mut bench, Some("do-not-warn"));
    assert!(!bench.app.settings().default_browser.warn);
    assert!(!bench.tray().is_marked);
    assert_eq!(bench.told, Vec::<String>::new());

    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    lose(&mut bench, "safari");
    assert!(bench.notices.is_empty());
    assert!(!bench.tray().is_marked);
}

#[test]
fn a_hidden_icon_comes_back_with_its_mark() {
    let mut bench = Bench::new(|settings| settings.tray.hidden = true);
    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    assert!(!bench.tray().visible);
    lose(&mut bench, "safari");
    assert!(bench.tray().visible);
    bench.default_browser(true, None);
    bench.send(Message::RoleChanged);
    assert!(!bench.tray().visible);
}

#[test]
fn the_system_is_asked_for_notices_when_the_user_does_something() {
    let mut bench = Bench::new(|_| {});
    assert_eq!(bench.asked_for_notices, 0);
    bench.signal(Signal::Opening(Surface::TrayMenu));
    bench.press(Surface::TrayMenu, "become-default", &[]);
    bench.default_browser(true, None);
    // macOS says this although it has done both.
    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "for https".to_owned(),
    ))));
    assert_eq!(bench.asked_for_notices, 1);
    bench.send(Message::RoleChanged);
    assert_eq!(bench.asked_for_notices, 1);

    bench.signal(Signal::Notices(Err(ShellProblem::System(
        "They are turned off.".to_owned(),
    ))));
    bench.press(Surface::TrayMenu, "settings", &[]);
    let problem = |bench: &Bench| bench.row("warn-default").problem.clone();
    assert_eq!(problem(&bench).as_deref(), Some("They are turned off."));
    bench.set("warn-default", Change::Switched(false));
    assert_eq!(problem(&bench), None);
    assert_eq!(bench.asked_for_notices, 1);
    bench.set("warn-default", Change::Switched(true));
    assert_eq!(bench.asked_for_notices, 2);
    bench.signal(Signal::Notices(Ok(())));
    assert_eq!(problem(&bench), None);
}

/// Opens the settings and presses the button for the way back.
fn asks_to_give_back(bench: &mut Bench) -> String {
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("give-back", Change::Pressed(Vec::new()));
    match bench.dialog() {
        Some(Dialog::Alert(alert)) => alert.text.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_links_go_back_to_the_browser_from_before() {
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        let mut bench = Bench::on(platform, |_| {});
        *bench.system.at_login.borrow_mut() = Availability::Available(AtLogin::On);
        bench.default_browser(false, Some("safari"));
        bench.send(Message::RoleChanged);
        bench.default_browser(true, None);
        bench.send(Message::RoleChanged);

        let text = asks_to_give_back(&mut bench);
        assert!(text.contains("Safari"), "{platform:?}: {text}");
        bench.set("cancel", Change::Pressed(Vec::new()));
        assert!(bench.given.is_empty() && bench.dialog().is_none());

        asks_to_give_back(&mut bench);
        bench.set("give", Change::Pressed(Vec::new()));
        if platform == Platform::Macos {
            let (path, successors) = bench.given.pop().expect("the shell is asked");
            assert!(path.is_some_and(|path| path.ends_with("Safari.app")));
            // The system can say it before the shell does.
            *bench.system.default_browser.borrow_mut() = Availability::Available(successors);
            bench.send(Message::RoleChanged);
            bench.signal(Signal::Claimed(Ok(())));
        }
        let now = bench.app.seen.standing.default.clone().unwrap();
        assert_eq!(now.http, Some("safari".into()), "{platform:?}");
        assert_eq!(now.https, Some("safari".into()), "{platform:?}");
        assert_eq!(bench.app.seen.at_login, Some(AtLogin::Off));
        assert!(bench.notices.is_empty(), "{platform:?}");
        assert!(!bench.tray().is_marked, "{platform:?}");
        assert!(!memory(&bench).roles.are_lost(), "{platform:?}");
        assert_eq!(bench.asked_for_notices, 0);
    }
}

#[test]
fn a_refused_way_back_changes_nothing() {
    let mut bench = holding();
    asks_to_give_back(&mut bench);
    bench.set("give", Change::Pressed(Vec::new()));
    // This is how the user's own refusal comes.
    bench.signal(Signal::Claimed(Ok(())));
    assert!(bench.dialog().is_none());
    assert!(!bench.tray().is_marked);

    asks_to_give_back(&mut bench);
    bench.set("give", Change::Pressed(Vec::new()));
    bench.signal(Signal::Claimed(Err(ShellProblem::System(
        "Nobody answers.".to_owned(),
    ))));
    let Some(Dialog::Alert(alert)) = bench.dialog() else {
        panic!("{:?}", bench.dialog());
    };
    assert_eq!(alert.title, "The links were not given back");
    assert_eq!(alert.text, "Nobody answers.");
    assert!(!bench.tray().is_marked);
    // It is a loss as before when another app takes them later.
    lose(&mut bench, "chrome");
    assert_eq!(bench.notices.len(), 1);
}

#[test]
fn links_given_away_on_the_command_line_are_no_loss() {
    let mut bench = holding();
    let mut saved = memory(&bench);
    saved.roles.give_up();
    saved.write(bench.app.file.store()).unwrap();
    lose(&mut bench, "firefox");
    assert!(bench.notices.is_empty());
    assert!(!bench.tray().is_marked);
}

//! The edition that no store updates: what the user sees of a new version, and
//! that nothing but the user opens the window of the updater.

use super::*;
use crate::updates::{News, Wish};
use viareto_core::ports::Calendar as _;

const TEST: &str = "https://docs.example/plan";

fn direct() -> Bench {
    let mut bench = Bench::on(Platform::Macos, |settings| {
        settings.primary = Some(Target::Prompt);
    });
    bench.app.update_itself();
    bench.app.draw_tray();
    bench.updater(News::Checks {
        automatic: false,
        last: None,
    });
    bench
}

fn found(version: &str) -> News {
    News::Available(version.into())
}

fn button(bench: &Bench) -> (String, String, bool) {
    let Control::Note { text, buttons, .. } = &bench.row("version").control else {
        panic!("the version is a text with a button")
    };
    let [button] = &buttons[..] else {
        panic!("{buttons:?}")
    };
    assert_eq!(button.key.as_str(), "check-for-updates");
    (text.clone(), button.label.clone(), button.enabled)
}

impl Bench {
    fn updater(&mut self, news: News) {
        self.send(Message::Updater(news));
    }

    fn menu_label(&self, key: &str) -> Option<(usize, String)> {
        let entries = self.tray().entries.iter().enumerate();
        entries
            .filter_map(|(at, entry)| match entry {
                Entry::Command(command) if command.key.as_str() == key => {
                    Some((at, command.label.clone()))
                }
                _ => None,
            })
            .next()
    }
}

#[test]
fn an_edition_of_a_store_or_a_package_shows_nothing_of_it() {
    for platform in Platform::ALL {
        let mut bench = Bench::on(platform, |_| {});
        bench.updater(found("1.0.1"));
        bench.press(Surface::TrayMenu, "settings", &[]);
        for key in ["updates", "version"] {
            assert!(find_row(bench.form(), key).is_none(), "{key}");
        }
        assert!(bench.menu_label("updates").is_none());
        assert!(bench.notices.is_empty());
        assert!(bench.asked_updater.is_empty());
    }
}

#[test]
fn the_switch_shows_what_the_updater_does() {
    let mut bench = direct();
    bench.press(Surface::TrayMenu, "settings", &[]);
    let is_on = |bench: &Bench| matches!(bench.row("updates").control, Control::Switch(true));
    assert!(!is_on(&bench));
    bench.set("updates", Change::Switched(true));
    assert_eq!(bench.asked_updater, [Wish::Automatic(true)]);
    // The updater keeps the choice, so the switch waits for its word.
    assert!(!is_on(&bench));
    let last = bench.calendar.now();
    bench.updater(News::Checks {
        automatic: true,
        last: Some(last),
    });
    assert!(is_on(&bench));
    let (text, _, _) = button(&bench);
    assert!(text.contains(&bench.calendar.day(last)), "{text}");
    bench.set("updates", Change::Switched(false));
    assert_eq!(bench.asked_updater.last(), Some(&Wish::Automatic(false)));
}

#[test]
fn only_the_user_opens_the_window_of_the_updater() {
    let mut bench = direct();
    bench.click(&[TEST]);
    bench.updater(found("1.0.1"));
    // The question about the link stays alone.
    assert!(bench.picker.is_some());
    assert!(bench.asked_updater.is_empty());
    assert_eq!(bench.notices.len(), 1);
    assert!(bench.notices[0].title.contains("1.0.1"));
    bench.choose("browser:firefox");
    bench.press(Surface::TrayMenu, "updates", &[]);
    bench.signal(Signal::Noticed {
        notice: "updates".into(),
        button: None,
    });
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("check-for-updates", Change::Pressed(Vec::new()));
    assert_eq!(bench.asked_updater, [Wish::Check; 3]);
}

#[test]
fn a_new_version_stands_above_everything_until_it_is_settled() {
    let mut bench = direct();
    let (usual, label) = bench.menu_label("updates").unwrap();
    assert!(usual > 0 && !label.contains("1.0"));
    bench.updater(found("1.0.1"));
    let (at, label) = bench.menu_label("updates").unwrap();
    assert!(at < usual && label.contains("1.0.1"), "{at} {label}");
    bench.press(Surface::TrayMenu, "settings", &[]);
    assert!(button(&bench).0.contains("1.0.1"));
    // The same word again is no second notice.
    bench.notices.clear();
    bench.updater(found("1.0.1"));
    assert!(bench.notices.is_empty());
    bench.updater(found("1.0.2"));
    assert!(bench.notices[0].title.contains("1.0.2"));
    bench.updater(News::Settled);
    assert!(bench.notices.is_empty());
    assert_eq!(bench.menu_label("updates").unwrap().0, usual);
    assert!(!button(&bench).0.contains("1.0."));
}

#[test]
fn an_updater_that_does_not_start_says_why_and_offers_nothing() {
    let mut bench = direct();
    bench.updater(News::Failed("no key".into()));
    bench.press(Surface::TrayMenu, "settings", &[]);
    let problem = bench.row("updates").problem.clone().unwrap();
    assert!(problem.contains("no key"), "{problem}");
    assert!(!button(&bench).2);
    assert!(bench.menu_label("updates").is_none());
    assert!(bench.told.iter().any(|told| told.contains("no key")));
}

#[test]
fn a_look_at_the_browsers_keeps_what_the_updater_said() {
    let mut bench = direct();
    bench.updater(found("1.0.1"));
    bench.signal(Signal::Opening(Surface::TrayMenu));
    assert!(bench.menu_label("updates").unwrap().1.contains("1.0.1"));
}

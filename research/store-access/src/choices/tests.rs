use super::super::{
    DESKTOPS, Desktop, FakeSystem, Owned, Restore, Revoked, Store, Target, Verified,
};
use std::sync::Arc;
use viareto_core::choice;
use viareto_core::link::Link;
use viareto_core::managed::Managed;
use viareto_core::modes::Focus;
use viareto_core::ports::{Availability, fake};
use viareto_core::request::{Channel, Request};
use viareto_core::route::Question;
use viareto_core::settings;
use viareto_core::target::Several;

const LINK: &str = "https://team.example/link";

fn click(url: &str) -> Request {
    Request::new(Channel::Click, vec![Link::parse(url).unwrap()])
}

fn ask(desktop: &Desktop, system: &FakeSystem) -> Question {
    let mut request = click(LINK);
    request.force.prompt = true;
    let report = desktop.deliver(system, request);
    assert!(report.lost.is_empty() && report.opened.is_empty());
    report.question.unwrap()
}

fn targets(question: &Question) -> Vec<Target> {
    question
        .choices
        .iter()
        .map(|item| item.place.target())
        .collect()
}

fn select(desktop: &mut Desktop, system: &FakeSystem, first: &Target, second: &Target) {
    let browsers = system.browsers.borrow();
    for target in [second, first] {
        let start = choice::all(&desktop.settings, &browsers)[0].place.target();
        choice::move_before(&mut desktop.settings, &browsers, target, Some(&start));
    }
}

#[test]
fn two_profiles_or_browsers_share_one_limit_before_search() {
    let work = Target::profile("chrome", "Profile 1");
    let home = Target::profile("chrome", "Default");
    let firefox = Target::browser("firefox");
    for platform in DESKTOPS {
        for (one, two) in [(&work, &home), (&firefox, &work), (&firefox, &home)] {
            let system = FakeSystem::with_browsers();
            let mut app = Desktop::start(platform);
            select(&mut app, &system, one, two);
            let before = settings::write(&app.settings);
            let question = ask(&app, &system);
            assert_eq!(targets(&question), [one.clone(), two.clone()]);
            assert!(choice::matching(&question.choices, "Safari").is_empty());
            let opened = app.answer(&system, question, two);
            assert_eq!(opened.opened.len(), 1);
            assert_eq!(opened.opened[0].target.as_ref(), Some(two));
            assert_eq!(system.opened().len(), 1);

            let mut store = Store::default();
            let restore = store.request(&mut app, Restore);
            assert_eq!(targets(&ask(&app, &system)).len(), 2);
            store.resolve(&mut app, restore, Verified(Owned));
            let full = ask(&app, &system);
            assert_eq!(
                full.choices,
                choice::shown(&app.settings, &system.browsers.borrow())
            );
            assert_eq!(choice::matching(&full.choices, "Safari").len(), 1);
            store.update(&mut app, Revoked);
            assert_eq!(targets(&ask(&app, &system)), [one.clone(), two.clone()]);
            assert_eq!(before, settings::write(&app.settings));
            assert_eq!(store.prompts, [Restore]);
        }
    }
}

#[test]
fn the_current_machine_supplies_the_choices() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let chrome = Target::browser("chrome");
        let firefox = Target::browser("firefox");
        let work = Target::profile("chrome", "Profile 1");
        select(&mut app, &system, &work, &firefox);
        let before = settings::write(&app.settings);
        // Model the sandbox without browser profile support.
        system.browsers.borrow_mut()[1].capabilities.profiles = false;
        assert_eq!(
            targets(&ask(&app, &system)),
            [firefox.clone(), chrome.clone()]
        );
        system.browsers.borrow_mut()[1].capabilities.profiles = true;
        assert_eq!(
            targets(&ask(&app, &system)),
            [work.clone(), firefox.clone()]
        );
        system
            .browsers
            .borrow_mut()
            .retain(|browser| browser.id.as_str() != "chrome");
        assert_eq!(
            targets(&ask(&app, &system)),
            [firefox, Target::browser("safari")]
        );
        assert_eq!(settings::write(&app.settings), before);
        app.settings.primary = Some(work);
        let pending = app.deliver(&system, click(LINK)).question.unwrap();
        assert!(system.opened().is_empty());
        assert_eq!(
            targets(&pending),
            [Target::browser("firefox"), Target::browser("safari")]
        );
        app.answer(&system, pending, &Target::browser("firefox"));
        assert_eq!(
            system.opened(),
            [("Firefox".to_owned(), vec![LINK.to_owned()])]
        );
    }
}

#[test]
fn hidden_duplicates_and_aliases_do_not_create_more_choices() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let all = system.browsers.borrow();
        for row in choice::all(&app.settings, &all) {
            choice::set_shown(&mut app.settings, &all, &row.place.target(), false);
        }
        let firefox = Target::browser("firefox");
        let chrome = Target::browser("chrome");
        let listed = [firefox.clone(), chrome.clone()];
        let mut duplicate = app.settings.browsers[0].clone();
        duplicate.target = Target::browser("FIREFOX");
        app.settings.browsers.insert(0, duplicate);
        assert_eq!(targets(&ask(&app, &system)), listed);
        choice::set_shown(&mut app.settings, &all, &chrome, true);
        assert_eq!(targets(&ask(&app, &system)), std::slice::from_ref(&chrome));
        choice::set_shown(&mut app.settings, &all, &firefox, true);
        assert_eq!(targets(&ask(&app, &system)), listed);
    }
}

#[test]
fn an_open_picker_keeps_the_link_when_access_changes() {
    for platform in DESKTOPS {
        let system = FakeSystem::with_browsers();
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        store.update(&mut app, Owned);
        let question = ask(&app, &system);
        let third = Target::browser("safari");
        assert!(targets(&question).contains(&third));
        store.update(&mut app, Revoked);
        let answer = app.answer(&system, question, &third);
        let current = answer.question.unwrap();
        assert_eq!(
            targets(&current),
            [Target::browser("firefox"), Target::browser("chrome")]
        );
        assert!(system.opened().is_empty());
        assert_eq!(current.decisions.len(), 1);
        let report = app.answer(&system, current, &Target::browser("chrome"));
        assert_eq!(report.opened.len(), 1);
        assert_eq!(
            system.opened(),
            [("Chrome".to_owned(), vec![LINK.to_owned()])]
        );
        assert!(store.prompts.is_empty());
    }
}

#[test]
fn requests_and_overrides_cannot_add_a_third_choice() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let third = Target::browser("safari");
        for target in [
            third.clone(),
            Target::Running(Several {
                among: vec![Target::browser("chrome")],
                otherwise: Some(Box::new(third.clone())),
                ..Several::default()
            }),
        ] {
            app.settings.focus = Some(Focus {
                primary: Some(target.clone()),
                mode: None,
                extra: Default::default(),
            });
            let asked = click("https://other.example/");
            let mut forced = asked.clone();
            forced.force.target = Some(target);
            assert_eq!(
                targets(&app.deliver(&system, forced).question.unwrap()).len(),
                2
            );
            let report = app.deliver(&system, asked);
            assert!(report.opened.is_empty() && report.lost.is_empty());
            let pending = report.question.unwrap();
            let firefox = Target::browser("firefox");
            assert_eq!(
                targets(&pending),
                [firefox.clone(), Target::browser("chrome")]
            );
            let opened = app.answer(&system, pending, &firefox);
            assert_eq!(opened.opened.len(), 1);
            assert_eq!(opened.opened[0].target, Some(firefox));
        }
        assert_eq!(system.opened().len(), 2);
    }
}

#[test]
fn services_and_managed_rules_are_separate_from_user_rules() {
    let policy = br#"{"Organization":"Example","Rules":[{"name":"Intranet",
        "matchers":[{"type":"domain","values":["corp.example"]}],
        "target":{"type":"browser","browser":"chrome"}}]}"#;
    for platform in DESKTOPS {
        let mut desktop = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        system.apps.borrow_mut().push(fake::app("zoom.app", "Zoom"));
        system
            .schemes
            .borrow_mut()
            .push(("zoommtg".into(), "zoom.app".into()));
        // A modified export cannot elevate a custom rule.
        desktop.settings.rules[0].managed = true;
        desktop.settings = settings::read(&settings::write(&desktop.settings)).settings;
        assert!(!desktop.settings.rules[0].managed);
        desktop.settings = Arc::new(Managed::parse(policy).unwrap()).over(&desktop.settings);
        let before = settings::write(&desktop.settings);
        for (url, name) in [
            (LINK, "Firefox"),
            ("https://corp.example/", "Chrome"),
            ("https://zoom.us/j/81234567890?pwd=x", "Zoom"),
        ] {
            let report = desktop.deliver(&system, click(url));
            assert_eq!(report.opened.len(), 1);
            assert_eq!(system.opened().last().unwrap().0, name);
        }
        assert_eq!(system.opened().len(), 3);
        assert_eq!(settings::write(&desktop.settings), before);
    }
}

#[test]
fn two_profiles_of_a_broken_browser_still_have_a_fallback() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let work = Target::profile("chrome", "Profile 1");
        let home = Target::profile("chrome", "Default");
        select(&mut app, &system, &work, &home);
        app.settings.primary = Some(work.clone());
        let before = settings::write(&app.settings);
        system.broken.borrow_mut().push("chrome".into());
        let pending = ask(&app, &system);
        assert_eq!(targets(&pending), [work.clone(), home]);
        let typed = app.answer(&system, pending, &work);
        assert_eq!(typed.opened.len(), 1, "{:?}", typed.notices);
        let other = "https://other.example/ordinary";
        let opened = app.deliver(&system, click(other));
        assert_eq!(opened.opened.len(), 1, "{:?}", opened.notices);
        for report in [typed, opened] {
            assert!(report.lost.is_empty());
            assert_eq!(report.notices.len(), 1);
            assert_eq!(report.opened[0].target, Some(Target::browser("firefox")));
        }
        assert_eq!(
            system.opened(),
            [
                ("Firefox".to_owned(), vec![LINK.to_owned()]),
                ("Firefox".to_owned(), vec![other.to_owned()])
            ]
        );
        assert_eq!(settings::write(&app.settings), before);
    }
}

#[test]
fn a_running_browser_does_not_replace_a_chosen_profile() {
    for platform in DESKTOPS {
        for target in [
            Target::Running(Several::default()),
            Target::LastUsed(Several::default()),
        ] {
            let system = FakeSystem::with_browsers();
            *system.running.borrow_mut() = Availability::Available(vec!["chrome".into()]);
            *system.last_used.borrow_mut() = Availability::Available(vec!["chrome".into()]);
            let mut app = Desktop::start(platform);
            let work = Target::profile("chrome", "Profile 1");
            let home = Target::profile("chrome", "Default");
            select(&mut app, &system, &work, &home);
            app.settings.primary = Some(target);
            let pending = app.deliver(&system, click(LINK)).question.unwrap();
            assert!(system.opened().is_empty());
            assert_eq!(targets(&pending), [work.clone(), home]);
            let report = app.answer(&system, pending, &work);
            assert_eq!(report.opened.len(), 1);
            assert_eq!(report.opened[0].target, Some(work));
            assert_eq!(system.opened().len(), 1);
        }
    }
}

#[test]
fn a_running_filter_and_a_shortlist_cannot_bring_back_a_third_choice() {
    for platform in DESKTOPS {
        let system = FakeSystem::with_browsers();
        let mut app = Desktop::start(platform);
        let mut store = Store::default();
        app.settings.picker.running_only = true;
        *system.running.borrow_mut() = Availability::Available(vec!["safari".into()]);
        let chrome = Target::browser("chrome");
        let safari = Target::browser("safari");
        let allowed = [Target::browser("firefox"), chrome.clone()];
        assert_eq!(targets(&ask(&app, &system)), allowed);
        store.update(&mut app, Owned);
        let mut request = click(LINK);
        request.force.target = Some(Target::Shortlist(Several {
            among: vec![safari.clone(), chrome.clone()],
            ..Several::default()
        }));
        let original = app.deliver(&system, request).question.unwrap();
        assert_eq!(original.decisions[0].among.len(), 2);
        store.update(&mut app, Revoked);
        let refreshed = app.answer(&system, original, &safari).question.unwrap();
        assert_eq!(targets(&refreshed), allowed);
        assert_eq!(refreshed.decisions[0].among.len(), 2);
        let mut waiting = viareto_core::waiting::List::default();
        waiting.limit_choices(Some(refreshed.choices.clone()));
        waiting.add(refreshed, std::time::UNIX_EPOCH);
        assert!(
            waiting
                .choices()
                .iter()
                .all(|choice| allowed.contains(&choice.place.target()))
        );
        let pending = waiting.take(|_| true);
        app.answer(&system, pending, &chrome);
        assert_eq!(
            system.opened(),
            [("Chrome".to_owned(), vec![LINK.to_owned()])]
        );
    }
}

#[test]
fn an_interrupted_batch_only_sends_the_unopened_links_to_the_fallback() {
    for platform in DESKTOPS {
        let mut app = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let work = Target::profile("chrome", "Profile 1");
        select(
            &mut app,
            &system,
            &work,
            &Target::profile("chrome", "Default"),
        );
        app.settings.primary = Some(work);
        system.breaks_after.borrow_mut().push(("chrome".into(), 1));
        let other = "https://other.example/second";
        let mut request = click(LINK);
        request.links.push(Link::parse(other).unwrap());
        let opened = app.deliver(&system, request);
        assert_eq!(opened.opened.len(), 2);
        assert_eq!(opened.notices.len(), 1);
        assert!(opened.lost.is_empty());
        assert_eq!(
            system.opened(),
            [
                ("Chrome (Work)".to_owned(), vec![LINK.to_owned()]),
                ("Firefox".to_owned(), vec![other.to_owned()])
            ]
        );
    }
}

#[test]
fn an_application_destination_uses_the_same_browser_identity_as_the_router() {
    use viareto_core::browsers;
    use viareto_core::feature::Platform;
    for platform in DESKTOPS {
        let mut desktop = Desktop::start(platform);
        let system = FakeSystem::with_browsers();
        let entry = browsers::entry_name(
            &"com.google.Chrome".into(),
            std::path::Path::new(""),
            Platform::Macos,
        )
        .unwrap();
        system.browsers.borrow_mut()[1].entry = Some(entry);
        system.apps.borrow_mut().push(fake::app("notes", "Notes"));

        desktop.settings.primary = Some(Target::app("Google Chrome"));
        let ordinary = desktop.deliver(&system, click(LINK));
        assert_eq!(ordinary.opened.len(), 1);
        assert_eq!(ordinary.opened[0].target, Some(Target::browser("chrome")));

        let work = Target::profile("chrome", "Profile 1");
        let home = Target::profile("chrome", "Default");
        select(&mut desktop, &system, &work, &home);
        let saved = settings::write(&desktop.settings);
        for id in ["CHROME", "com.google.Chrome", "Google Chrome"] {
            let mut forced = click(LINK);
            forced.force.target = Some(Target::app(id));
            let report = desktop.deliver(&system, forced);
            assert!(report.opened.is_empty() && report.lost.is_empty(), "{id}");
            let pending = report.question.unwrap();
            assert_eq!(targets(&pending), [work.clone(), home.clone()]);
            let answer = desktop.answer(&system, pending, &work);
            assert_eq!(answer.opened.len(), 1);
            assert_eq!(answer.opened[0].target.as_ref(), Some(&work));
        }
        let mut other = click(LINK);
        other.force.target = Some(Target::app("notes"));
        let app = desktop.deliver(&system, other);
        assert_eq!(app.opened.len(), 1);
        assert_eq!(app.opened[0].target, Some(Target::app("notes")));
        assert_eq!(system.opened().len(), 5);
        assert_eq!(settings::write(&desktop.settings), saved);
    }
}

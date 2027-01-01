use super::*;
use crate::edition::Edition;
use crate::shop::News;

pub(crate) mod buying;
mod period;

const TEST: &str = "https://docs.example/plan";
const LATER: &str = "https://later.example/next";

fn fixture(platform: Platform) -> Bench {
    Bench::on(platform, |settings| {
        settings.primary = Some(Target::Prompt);
        let mut rule = Rule::new("work", "Work", Target::browser("safari"));
        rule.matchers
            .push(Matcher::new(MatcherKind::Domain, &["docs.example"]));
        settings.rules.push(rule);
    })
}

fn keys(bench: &Bench) -> Vec<&str> {
    bench
        .picker()
        .entries
        .iter()
        .map(|one| one.key.as_str())
        .collect()
}

impl Bench {
    /// The edition of a store, without a purchase or with one. Nothing of it
    /// exists on Linux.
    pub(super) fn preview(&mut self, free: bool) {
        if self.app.platform != Platform::Linux && self.app.seen.edition == Edition::Full {
            self.app.sell();
            self.app.choices_changed();
            self.app.draw_tray();
            self.app.draw_windows();
        }
        self.store(News::Access {
            owns: !free,
            trial: None,
        });
    }

    pub(super) fn store(&mut self, news: News) {
        self.send(Message::Store(news));
    }
}

#[test]
fn the_free_picker_and_menu_offer_the_same_pair_and_keep_the_rule_for_later() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        let before = write(bench.app.file.own());
        bench.preview(true);
        bench.click(&[TEST]);
        assert!(bench.opened().is_empty(), "{:?}", bench.opened());
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        assert!(bench.picker().always.is_none());
        for entry in &bench.picker().entries {
            assert!(
                entry
                    .menu
                    .iter()
                    .all(|item| !matches!(item, Entry::Command(command)
                if command.key.as_str().ends_with("/rule")))
            );
        }
        let menu = bench.commands().0;
        assert!(menu.iter().any(|key| key == "primary/browser:firefox"));
        assert!(!menu.iter().any(|key| key == "primary/browser:safari"));
        bench.press(Surface::Picker, "browser:chrome", &[Modifier::Shift]);
        assert_eq!(bench.opened(), [to("Chrome", &[TEST])]);
        assert_eq!(write(bench.app.file.own()), before);
        bench.preview(false);
        bench.click(&[TEST]);
        assert_eq!(
            bench.opened(),
            [to("Chrome", &[TEST]), to("Safari", &[TEST])]
        );
        assert_eq!(write(bench.app.file.own()), before);
    }
}

#[test]
fn a_change_of_access_preserves_a_pending_link_but_retires_an_old_choice() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        bench.click(&[LATER]);
        assert!(keys(&bench).contains(&"browser:safari"));
        let old = bench.picker.as_ref().unwrap().clone();
        bench.preview(true);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.signal(Signal::Used(Event {
            surface: Surface::Picker,
            serial: old.serial,
            action: Action::Used("browser:safari".into(), Change::Pressed(Vec::new())),
        }));
        bench.click(&[TEST]);
        assert!(bench.opened().is_empty());
        bench.choose("browser:firefox");
        assert_eq!(bench.opened(), [to("Firefox", &[LATER, TEST])]);
        assert!(bench.picker.is_none());
        assert!(bench.app.waiting.is_empty());
    }
}

#[test]
fn linux_always_has_every_choice_and_rule() {
    let mut bench = fixture(Platform::Linux);
    bench.preview(true);
    bench.click(&[TEST]);
    assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
    bench.click(&[LATER]);
    assert!(keys(&bench).contains(&"browser:safari"));
    assert!(bench.picker().always.is_some());
}

fn destinations(bench: &Bench, key: &str) -> Vec<String> {
    let Control::Choice { options, .. } = &bench.row(key).control else {
        panic!("no destinations")
    };
    options
        .iter()
        .map(|one| one.key.as_str().to_owned())
        .filter(|key| key.starts_with("browser:") || key.starts_with("profile:"))
        .collect()
}

fn move_up(bench: &mut Bench, target: &str) {
    bench.set(
        "shown",
        Change::Moved {
            item: Key::from("shown").part(target),
            before: Some("shown/browser:firefox".into()),
        },
    );
}

const HOME: &str = "profile:chrome:Default";
const WORK: &str = "profile:chrome:Profile 1";

#[test]
fn the_order_changes_the_pair_and_a_search_cannot_add_a_browser() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        bench.preview(true);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("browsers", Change::Pressed(Vec::new()));
        assert!(find_row(bench.form(), "license").is_some());
        assert!(find_row(bench.form(), "rule-list").is_none());
        assert_eq!(
            destinations(&bench, "primary"),
            ["browser:firefox", "browser:chrome"]
        );
        assert!(bench.items("shown").len() > 2);
        move_up(&mut bench, WORK);
        assert_eq!(destinations(&bench, "primary"), [WORK, "browser:firefox"]);
        bench.click(&[LATER]);
        assert_eq!(keys(&bench), [WORK, "browser:firefox"]);
        let search = |text: &str| Action::Used("filter".into(), Change::Typed(text.into()));
        bench.act(Surface::Picker, search("safari"));
        assert!(keys(&bench).is_empty());
        move_up(&mut bench, HOME);
        assert!(keys(&bench).is_empty());
        bench.act(Surface::Picker, search(""));
        assert_eq!(keys(&bench), [WORK, HOME]);
        assert_eq!(destinations(&bench, "alternative"), [WORK, HOME]);
        bench.choose(WORK);
        assert_eq!(bench.opened(), [to("Chrome (Work)", &[LATER])]);
        let before = write(bench.app.file.own());
        bench.preview(false);
        assert!(find_row(bench.form(), "license").is_none());
        assert!(find_row(bench.form(), "store-choices").is_none());
        assert_eq!(bench.items("rule-list").len(), 1);
        assert!(destinations(&bench, "primary").len() > 2);
        assert_eq!(write(bench.app.file.own()), before);
        bench.preview(true);
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), [WORK, HOME]);
        bench.choose(HOME);
        assert_eq!(
            bench.opened(),
            [to("Chrome (Work)", &[LATER]), to("Chrome (Home)", &[TEST])]
        );
    }
}

#[test]
fn two_profiles_of_a_broken_browser_still_have_a_fallback() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("browsers", Change::Pressed(Vec::new()));
        move_up(&mut bench, WORK);
        move_up(&mut bench, HOME);
        bench.preview(true);
        bench.system.broken.borrow_mut().push("chrome".into());
        bench.click(&[TEST, LATER]);
        assert_eq!(keys(&bench), [WORK, HOME]);
        bench.choose(WORK);
        assert_eq!(bench.opened(), [to("Firefox", &[TEST, LATER])]);
        assert!(bench.app.waiting.is_empty());
        bench.set("primary", Change::Chosen(HOME.into()));
        bench.click(&[LATER]);
        assert_eq!(
            bench.opened(),
            [to("Firefox", &[TEST, LATER]), to("Firefox", &[LATER])]
        );
    }
}

#[test]
fn a_third_browser_in_a_saved_shortlist_cannot_return_after_a_refund() {
    use viareto_core::target::Several;
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::Shortlist(Several {
                among: vec![Target::browser("safari"), Target::browser("chrome")],
                ..Several::default()
            }));
        });
        let saved = write(bench.app.file.own());
        bench.click(&[LATER]);
        assert_eq!(keys(&bench), ["browser:safari", "browser:chrome"]);
        bench.preview(true);
        assert_eq!(keys(&bench), ["browser:chrome"]);
        bench.preview(false);
        assert_eq!(keys(&bench), ["browser:safari", "browser:chrome"]);
        bench.preview(true);
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:firefox");
        assert_eq!(bench.opened(), [to("Firefox", &[LATER, TEST])]);
        assert_eq!(write(bench.app.file.own()), saved);
    }
}

#[test]
fn revoking_access_retires_only_unavailable_assignments_of_individual_links() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::Prompt);
        });
        bench.click(&[LATER, TEST]);
        bench.choose("each");
        let choices = &form(bench.each.as_ref().unwrap()).pages[0].sections[1].rows;
        let assignments = choices
            .iter()
            .map(|row| {
                let place = if row.label.contains("later.example") {
                    "browser:safari"
                } else {
                    "browser:chrome"
                };
                (row.key.clone(), Change::Chosen(place.into()))
            })
            .collect::<Vec<_>>();
        assert_eq!(assignments.len(), 2);
        for (key, change) in assignments {
            bench.act(Surface::Waiting, Action::Used(key, change));
        }
        bench.preview(true);
        bench.press(Surface::Waiting, "open", &[]);
        assert_eq!(bench.opened(), [to("Chrome", &[TEST])]);
        assert_eq!(bench.app.waiting.len(), 1);
        bench.press(Surface::TrayMenu, "waiting", &[]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:firefox");
        assert_eq!(
            bench.opened(),
            [to("Chrome", &[TEST]), to("Firefox", &[LATER])]
        );
        assert!(bench.app.waiting.is_empty());
    }
}

#[test]
fn a_saved_primary_and_a_forced_third_target_wait_for_an_allowed_choice() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::browser("safari"));
        });
        bench.preview(true);
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:chrome");
        bench.click(&["viareto:open?url=https%3A%2F%2Flater.example%2Fnext&app=safari"]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:firefox");
        bench.preview(false);
        bench.click(&[LATER]);
        assert_eq!(
            bench.opened(),
            [
                to("Chrome", &[TEST]),
                to("Firefox", &[LATER]),
                to("Safari", &[LATER])
            ]
        );
    }
}

/// The store preview uses the same event path as a user opening these pages.
/// Only these tests can supply a free desktop. No test product is required.
pub(crate) fn frames(platform: Platform, tag: &str) -> [(&'static str, Frame); 9] {
    viareto_core::text::english(|| {
        let mut bench = Bench::started(
            platform,
            true,
            |system| {
                *system.default_browser.borrow_mut() = stands(true, None);
                if platform == Platform::Macos {
                    // The user has not allowed the folder of a browser yet,
                    // so the sandbox shows no profiles.
                    for browser in system.browsers.borrow_mut().iter_mut() {
                        let name = match browser.name.as_str() {
                            "Chrome" => "Google Chrome",
                            other => other,
                        };
                        browser.path = format!("/Applications/{name}.app").into();
                        browser.profiles.clear();
                        browser.capabilities = viareto_core::target::Capabilities {
                            background: true,
                            ..Default::default()
                        };
                    }
                }
            },
            |settings| {
                settings.primary = Some(Target::Prompt);
                settings.alternative = Target::browser("chrome");
                let mut work = Rule::new("work", "Work", Target::browser("safari"));
                work.matchers
                    .push(Matcher::new(MatcherKind::Domain, &["docs.example"]));
                settings.rules.push(work);
            },
        );
        bench.preview(true);
        bench.press(Surface::TrayMenu, "settings", &[]);
        if tag != "en" {
            bench.set("language", Change::Chosen(tag.into()));
        }
        bench.set("browsers", Change::Pressed(Vec::new()));
        if platform == Platform::Windows {
            move_up(&mut bench, WORK);
            move_up(&mut bench, HOME);
            bench.set("alternative", Change::Chosen(HOME.into()));
        }
        let browsers = bench.options.clone().unwrap();
        bench.set("rules", Change::Pressed(Vec::new()));
        let rules = bench.options.clone().unwrap();
        let [offer, waiting, active, ended, failed, owned] = period::scenes(&mut bench, tag);
        bench.click(&[TEST]);
        assert!(bench.opened().is_empty());
        assert_eq!(keys(&bench).len(), 2);
        assert!(bench.picker().always.is_none());
        [
            ("browsers", browsers),
            ("rules", rules),
            ("picker", bench.picker.unwrap()),
            offer,
            waiting,
            active,
            ended,
            failed,
            owned,
        ]
    })
}

#[test]
fn the_store_preview_explains_the_limit_on_each_desktop_in_both_languages() {
    for platform in [Platform::Macos, Platform::Windows] {
        for tag in ["en", "ru"] {
            let [(_, browsers), (_, rules), (_, picker), ..] = frames(platform, tag);
            let shown = form(&browsers).items(&"shown".into()).unwrap();
            assert_eq!(shown.buttons.is_empty(), platform == Platform::Macos);
            let name = if tag == "ru" {
                "Бесплатный режим"
            } else {
                "Free mode"
            };
            for (frame, page, key) in [
                (&browsers, "browsers", "store-choices"),
                (&rules, "rules", "license"),
            ] {
                let form = form(frame);
                assert_eq!(form.page.as_str(), page);
                let row = find_row(form, key).unwrap();
                assert_eq!(row.label, name);
                let Control::Note { text, buttons, .. } = &row.control else {
                    panic!("no explanation")
                };
                assert_eq!(buttons.len(), 1);
                assert_eq!(buttons[0].key, Key::from(key).part("show-offer"));
                if key == "store-choices" {
                    let expected = match platform {
                        Platform::Macos => ["Firefox", "Chrome"],
                        _ => ["Chrome (Work)", "Chrome (Home)"],
                    };
                    assert!(
                        expected.iter().all(|target| text.contains(target)),
                        "{text}"
                    );
                    assert!(!text.contains("Safari"));
                }
                assert!(
                    text.contains(if tag == "ru" { "дв" } else { "two" }),
                    "{text}"
                );
                assert!(find_row(form, "rule-list").is_none());
            }
            let Content::Picker(picker) = picker.content else {
                panic!("not the picker")
            };
            let names = picker
                .entries
                .into_iter()
                .map(|one| one.key.as_str().to_owned())
                .collect::<Vec<_>>();
            if platform == Platform::Macos {
                assert_eq!(names, ["browser:firefox", "browser:chrome"]);
            } else {
                assert_eq!(names, [WORK, HOME]);
            }
        }
    }
}

#[test]
fn a_running_filter_can_remove_a_choice_but_never_add_a_third() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::Prompt);
            settings.picker.running_only = true;
        });
        *bench.system.running.borrow_mut() =
            Availability::Available(vec!["chrome".into(), "safari".into()]);
        bench.preview(true);
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), ["browser:chrome"]);
        // A window redraw must not drop the worker's running-only filter.
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("browsers", Change::Pressed(Vec::new()));
        assert_eq!(keys(&bench), ["browser:chrome"]);
        bench.choose("browser:chrome");
        *bench.system.running.borrow_mut() = Availability::Available(vec!["safari".into()]);
        bench.click(&[LATER]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:firefox");
        assert_eq!(
            bench.opened(),
            [to("Chrome", &[TEST]), to("Firefox", &[LATER])]
        );
    }
}

#[test]
fn the_first_question_can_arrive_before_the_menu_knows_any_browsers() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        let inventory = bench.outcome(Job::Look { apps: Vec::new() });
        bench.app.seen.browsers.clear();
        bench.preview(true);
        bench.click(&[LATER]);
        assert!(bench.opened().is_empty(), "{:?}", bench.opened());
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.send(Message::Done(inventory));
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:chrome");
        assert_eq!(bench.opened(), [to("Chrome", &[LATER])]);
    }
}

#[test]
fn a_refund_between_starting_a_job_and_showing_the_picker_limits_the_offer() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        bench.app.seen.browsers.clear();
        bench.preview(false);
        bench.hold = true;
        bench.click(&[LATER]);
        let job = bench.held.pop().unwrap();
        bench.hold = false;
        let result = bench.outcome(job);
        bench.preview(true);
        bench.send(Message::Done(result));
        assert!(bench.opened().is_empty());
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        assert!(bench.picker().always.is_none());
        bench.choose("browser:firefox");
        assert_eq!(bench.opened(), [to("Firefox", &[LATER])]);
    }
}

#[test]
fn a_purchase_before_the_first_picker_arrives_restores_the_full_list() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = fixture(platform);
        bench.app.seen.browsers.clear();
        bench.preview(true);
        bench.hold = true;
        bench.click(&[LATER]);
        let job = bench.held.pop().unwrap();
        bench.hold = false;
        let result = bench.outcome(job);
        bench.preview(false);
        bench.send(Message::Done(result));
        assert!(bench.opened().is_empty());
        assert!(keys(&bench).contains(&"browser:safari"));
        assert!(bench.picker().always.is_some());
        bench.choose("browser:safari");
        assert_eq!(bench.opened(), [to("Safari", &[LATER])]);
    }
}

fn recorded(platform: Platform) -> Bench {
    Bench::on(platform, |settings| {
        settings.primary = Some(Target::browser("firefox"));
        settings.history.keep = true;
        settings.notices.links = viareto_core::settings::Level::Rules;
        let mut rule = Rule::new("work", "Work", Target::browser("safari"));
        rule.matchers
            .push(Matcher::new(MatcherKind::Domain, &["docs.example"]));
        settings.rules.push(rule);
    })
}

#[test]
fn a_notification_for_an_old_rule_goes_to_the_explanation_after_a_refund() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = recorded(platform);
        bench.click(&[TEST]);
        bench.send(Message::Gathered);
        let notice = bench.notices.remove(0).key;
        bench.preview(true);
        bench.signal(Signal::Noticed {
            notice,
            button: Some("origin".into()),
        });
        assert!(bench.editor.is_none());
        assert_eq!(bench.form().page.as_str(), "rules");
        assert!(find_row(bench.form(), "license").is_some());
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
    }
}

#[test]
fn history_checks_the_current_offer_and_reopens_through_the_rules_in_force() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = recorded(platform);
        bench.click(&[TEST]);
        bench.press(Surface::TrayMenu, "history", &[]);
        let line = bench.line(Surface::History, 0);
        let third = line.part("open").part("browser:safari");
        let before = bench.history.as_ref().unwrap().serial;
        bench.preview(true);
        bench.signal(Signal::Used(Event {
            surface: Surface::History,
            serial: before,
            action: Action::Used(third.clone(), Change::Pressed(Vec::new())),
        }));
        bench.press(Surface::History, third.as_str(), &[]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
        bench.act(
            Surface::History,
            Action::Used("opened".into(), Change::Opened(line)),
        );
        let again = bench.line(Surface::History, 0);
        bench.press(
            Surface::History,
            again.part("open").part("browser:chrome").as_str(),
            &[],
        );
        assert_eq!(
            bench.opened(),
            [
                to("Safari", &[TEST]),
                to("Firefox", &[TEST]),
                to("Chrome", &[TEST]),
            ]
        );
    }
}

#[test]
fn a_browser_saved_as_an_application_still_uses_a_place_in_the_free_pair() {
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::app("SAFARI"));
        });
        let saved = write(bench.app.file.own());
        bench.preview(true);
        bench.click(&[TEST]);
        assert!(bench.opened().is_empty(), "{:?}", bench.opened());
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:chrome");
        bench.preview(false);
        bench.click(&[LATER]);
        assert_eq!(
            bench.opened(),
            [to("Chrome", &[TEST]), to("Safari", &[LATER])]
        );
        assert_eq!(write(bench.app.file.own()), saved);
    }
}

#[test]
fn a_service_with_a_suspended_browser_waits_for_a_choice_before_opening_a_link() {
    use viareto_core::settings::Use;
    const MEETING: &str = "https://zoom.us/j/81234567890";
    for platform in [Platform::Macos, Platform::Windows] {
        for target in [Target::browser("safari"), Target::app("safari")] {
            let mut bench = Bench::on(platform, |settings| {
                settings.primary = Some(Target::browser("firefox"));
                settings.apps.insert("zoom".into(), Use::Target(target));
            });
            let saved = write(bench.app.file.own());
            bench.preview(true);
            bench.click(&[MEETING]);
            assert!(bench.opened().is_empty(), "{:?}", bench.opened());
            assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
            bench.choose("browser:chrome");
            bench.preview(false);
            bench.click(&[MEETING]);
            assert_eq!(
                bench.opened(),
                [to("Chrome", &[MEETING]), to("Safari", &[MEETING])]
            );
            assert_eq!(write(bench.app.file.own()), saved);
        }
    }
}

#[test]
fn a_shortlist_in_flight_survives_a_refund_and_restoration() {
    use viareto_core::target::Several;
    for platform in [Platform::Macos, Platform::Windows] {
        let mut bench = Bench::on(platform, |settings| {
            settings.primary = Some(Target::Shortlist(Several {
                among: vec![Target::browser("safari"), Target::browser("chrome")],
                ..Several::default()
            }));
        });
        bench.preview(false);
        bench.hold = true;
        bench.click(&[LATER]);
        let job = bench.held.pop().unwrap();
        bench.hold = false;
        let result = bench.outcome(job);
        bench.preview(true);
        bench.send(Message::Done(result));
        assert_eq!(keys(&bench), ["browser:chrome"]);
        bench.preview(false);
        assert_eq!(keys(&bench), ["browser:safari", "browser:chrome"]);
        bench.choose("browser:safari");
        assert_eq!(bench.opened(), [to("Safari", &[LATER])]);
    }
}

//! The offer in the settings, from the button to the answer of the store.

use super::*;
use crate::edition::trial::LENGTH;
use crate::shop::{Answer, Wish};

const PLATFORMS: [Platform; 2] = [Platform::Macos, Platform::Windows];
const PRICE: &str = "$1.00";

fn pressed() -> Change {
    Change::Pressed(Vec::new())
}

/// The text of the offer and the keys of its buttons that can be pressed.
fn offer(bench: &Bench) -> (String, Vec<String>) {
    let Control::Note { text, buttons, .. } = &bench.row("purchase").control else {
        panic!("the offer is a text with buttons")
    };
    let keys = buttons
        .iter()
        .filter(|button| button.enabled)
        .map(|button| button.key.as_str().to_owned());
    (text.clone(), keys.collect())
}

#[test]
fn only_the_settings_ask_the_store() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.preview(true);
        bench.click(&[TEST]);
        bench.choose("browser:chrome");
        bench.click(&["viareto:open?url=https%3A%2F%2Flater.example%2Fnext&app=safari"]);
        bench.choose("browser:firefox");
        assert!(bench.asked_store.is_empty());
        bench.press(Surface::TrayMenu, "settings", &[]);
        assert_eq!(bench.asked_store, [Wish::Price]);
    }
}

#[test]
fn a_purchase_turns_everything_on_while_the_settings_are_open() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        let (_, buttons) = offer(&bench);
        assert_eq!(buttons, ["buy", "restore-purchase"]);
        bench.set("buy", pressed());
        assert_eq!(bench.asked_store, [Wish::Price, Wish::Buy]);
        // The window of the store is open. A link does not wait for it, and
        // nothing can be bought twice.
        assert!(offer(&bench).1.is_empty());
        bench.click(&[TEST]);
        bench.choose("browser:chrome");
        assert_eq!(bench.opened(), [to("Chrome", &[TEST])]);
        bench.store(News::Access {
            owns: true,
            trial: None,
        });
        bench.store(News::Answer(Answer::Done));
        assert!(offer(&bench).1.is_empty());
        assert!(find_row(bench.form(), "trial").is_none());
        bench.click(&[TEST]);
        assert_eq!(bench.opened().last(), Some(&to("Safari", &[TEST])));
    }
}

#[test]
fn what_went_wrong_is_said_and_can_be_tried_again() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        let (before, _) = offer(&bench);
        for (answer, words) in [
            (Answer::Failed(Some("no network".into())), "no network"),
            (Answer::Failed(None), "Try again later"),
            (Answer::Nothing, "no earlier purchase"),
        ] {
            bench.set("restore-purchase", pressed());
            bench.store(News::Answer(answer));
            let (text, buttons) = offer(&bench);
            assert!(text.contains(words), "{text}");
            assert_eq!(buttons, ["buy", "restore-purchase"]);
        }
        // Closing the window of the store is no failure.
        bench.set("buy", pressed());
        bench.store(News::Answer(Answer::Canceled));
        assert_eq!(offer(&bench).0, before);
        assert!(bench.app.seen.edition.limited());
    }
}

#[test]
fn a_purchase_that_waits_for_an_approval_is_not_offered_again() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        bench.set("buy", pressed());
        bench.store(News::Answer(Answer::Approval));
        let (text, buttons) = offer(&bench);
        assert!(text.contains("approve"), "{text}");
        assert_eq!(buttons, ["restore-purchase"]);
        assert!(bench.app.seen.edition.limited());
        // It comes by itself, days later.
        bench.store(News::Access {
            owns: true,
            trial: None,
        });
        assert!(!bench.app.seen.edition.limited());
        assert!(!offer(&bench).0.contains("approve"));
    }
}

#[test]
fn an_approved_trial_ends_the_waiting_and_a_look_into_the_settings_does_not() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        bench.set("start-trial", pressed());
        bench.store(News::Answer(Answer::Approval));
        let nothing = News::Access {
            owns: false,
            trial: None,
        };
        bench.store(nothing);
        assert!(offer(&bench).0.contains("approve"));
        bench.store(News::Access {
            owns: false,
            trial: Some(bench.calendar.now()),
        });
        assert!(!offer(&bench).0.contains("approve"));
        assert_eq!(offer(&bench).1, ["buy", "restore-purchase"]);
    }
}

#[test]
fn a_refund_while_the_settings_are_open_brings_the_offer_back() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.preview(false);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("general", pressed());
        assert!(bench.asked_store.is_empty());
        bench.store(News::Access {
            owns: false,
            trial: None,
        });
        assert_eq!(bench.asked_store, [Wish::Price]);
        bench.store(News::Price(PRICE.into()));
        assert_eq!(offer(&bench).1, ["buy", "restore-purchase"]);
    }
}

#[test]
fn without_a_price_nothing_is_sold_and_no_trial_begins() {
    for platform in PLATFORMS {
        for (news, words) in [
            (News::NoPrice(Some("no network".into())), "no network"),
            (News::NoPrice(None), "does not offer"),
            (News::Price(" ".into()), "does not offer"),
        ] {
            let mut bench = fixture(platform);
            bench.preview(true);
            bench.press(Surface::TrayMenu, "settings", &[]);
            bench.set("general", pressed());
            assert_eq!(offer(&bench).1, ["restore-purchase"]);
            bench.store(news);
            let (text, buttons) = offer(&bench);
            assert!(text.contains(words), "{text}");
            assert_eq!(buttons, ["ask-for-price", "restore-purchase"]);
            assert!(find_row(bench.form(), "trial").is_none());
            bench.set("ask-for-price", pressed());
            assert_eq!(bench.asked_store, [Wish::Price, Wish::Price]);
            bench.store(News::Price(PRICE.into()));
            assert_eq!(offer(&bench).1, ["buy", "restore-purchase"]);
            assert!(find_row(bench.form(), "trial").is_some());
            // A later failure takes no offer away.
            bench.store(News::NoPrice(None));
            assert_eq!(offer(&bench).1, ["buy", "restore-purchase"]);
        }
    }
}

#[test]
fn the_pages_with_a_limit_lead_to_the_offer() {
    for platform in PLATFORMS {
        for (page, row) in [("rules", "license"), ("browsers", "store-choices")] {
            let mut bench = fixture(platform);
            bench.with_offer(PRICE);
            bench.set(page, pressed());
            assert!(find_row(bench.form(), row).is_some());
            bench.set(Key::from(row).part("show-offer").as_str(), pressed());
            assert_eq!(bench.form().page.as_str(), "general");
            assert_eq!(offer(&bench).1, ["buy", "restore-purchase"]);
        }
    }
}

#[test]
fn somebody_who_bought_it_is_never_asked_and_the_store_is_left_alone() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.preview(false);
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("general", pressed());
        assert!(bench.asked_store.is_empty());
        assert!(offer(&bench).1.is_empty());
        // The thanks are no reason to scroll to the settings.
        let last = bench
            .form()
            .pages
            .iter()
            .find(|page| page.key.as_str() == "general");
        let last = last.unwrap().sections.last().unwrap();
        assert_eq!(last.rows[0].key.as_str(), "purchase");
    }
}

#[test]
fn an_action_of_shortcuts_has_the_same_offer_as_a_click() {
    let ask = |bench: &mut Bench, target: Option<Target>| {
        let (answer, answered) = std::sync::mpsc::channel();
        bench.send(Message::MayOpen(target, answer));
        answered.try_recv().unwrap()
    };
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        assert!(!ask(&mut bench, None));
        for (place, allowed) in [
            (Target::browser("firefox"), true),
            (Target::browser("chrome"), true),
            (Target::browser("safari"), false),
            (Target::app("SAFARI"), false),
            (Target::private("chrome"), false),
            (Target::profile("chrome", "Profile 1"), false),
            (Target::app("com.example.mail"), true),
        ] {
            assert_eq!(ask(&mut bench, Some(place.clone())), allowed, "{place:?}");
        }
        // The trial ends while Viareto runs, and the next question comes from
        // an action.
        bench.store(News::Access {
            owns: false,
            trial: Some(bench.calendar.now()),
        });
        assert!(ask(&mut bench, None));
        bench.calendar.pass(LENGTH);
        assert!(!ask(&mut bench, Some(Target::browser("safari"))));
        bench.preview(false);
        assert!(ask(&mut bench, None));
    }
    let mut bench = fixture(Platform::Linux);
    assert!(ask(&mut bench, None));
}

#[test]
fn a_reset_and_an_import_of_the_settings_change_no_purchase() {
    for platform in PLATFORMS {
        for owns in [true, false] {
            let mut bench = fixture(platform);
            bench.preview(!owns);
            bench.app.file.reset().unwrap();
            bench.send(Message::SettingsChanged);
            assert_eq!(bench.app.seen.edition.limited(), !owns);
            let saved = write(bench.app.file.own());
            assert!(!String::from_utf8_lossy(&saved).contains("trial"));
        }
    }
}

#[test]
fn a_slow_clock_does_not_end_a_trial_that_has_just_begun() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer(PRICE);
        bench.set("start-trial", pressed());
        // The date is from a computer of the store.
        let start = bench.calendar.now() + Duration::from_secs(90);
        bench.store(News::Access {
            owns: false,
            trial: Some(start),
        });
        bench.store(News::Answer(Answer::Done));
        assert_eq!(
            bench.app.seen.edition.trial().deadline(),
            Some(start + LENGTH)
        );
        bench.click(&[TEST]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
        // Somebody who sets the clock back by weeks gets no second trial.
        let mut bench = fixture(platform);
        bench.preview(true);
        bench.store(News::Access {
            owns: false,
            trial: Some(bench.calendar.now() + LENGTH),
        });
        assert!(bench.app.seen.edition.limited());
    }
}

const CHECKOUT: &str = "https://checkout.example/viareto/";

fn download() -> Bench {
    let mut bench = fixture(Platform::Macos);
    bench.preview(true);
    bench.app.seen.shop.checkout = Some(CHECKOUT);
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("general", pressed());
    bench
}

/// The Mac capture job uses the same General page as the direct download.
pub(crate) fn download_offer(tag: &str) -> Frame {
    viareto_core::text::english(|| {
        let mut bench = download();
        if tag != "en" {
            bench.set("language", Change::Chosen(tag.into()));
        }
        bench.options.expect("General is open")
    })
}

#[test]
fn the_download_explains_the_trial_in_both_languages() {
    for (tag, start, terms) in [
        ("en", "Start 14-Day Free Trial", "two browsers"),
        ("ru", "Начать 14 дней бесплатно", "два браузера"),
    ] {
        let frame = download_offer(tag);
        let row = find_row(form(&frame), "trial").unwrap();
        let Control::Note { text, buttons, .. } = &row.control else {
            panic!("trial offer missing")
        };
        assert_eq!(buttons[0].label, start);
        assert!(text.contains(terms), "{text}");
    }
}

#[test]
fn the_direct_edition_opens_checkout_only_on_request_and_needs_a_verified_key() {
    let mut bench = download();
    let buttons = ["buy", "activate-license"];
    assert_eq!(offer(&bench).1, buttons);
    assert!(find_row(bench.form(), "trial").is_some());
    assert!(bench.asked_store.is_empty());
    assert!(bench.opened().is_empty());

    bench.set("buy", pressed());
    bench.choose("browser:chrome");
    assert_eq!(bench.opened(), [to("Chrome", &[CHECKOUT])]);
    assert!(bench.asked_store.is_empty());
    assert!(bench.app.seen.edition.limited());
    bench.press(Surface::TrayMenu, "settings", &[]);
    bench.set("activate-license", pressed());
    assert_eq!(bench.asked_store, [Wish::Restore]);
    assert!(offer(&bench).1.is_empty());
    bench.store(News::Answer(Answer::Nothing));
    assert!(offer(&bench).0.contains("license key"));
    assert_eq!(offer(&bench).1, buttons);
    assert!(bench.app.seen.edition.limited());
    bench.set("activate-license", pressed());
    bench.store(News::Access {
        owns: true,
        trial: None,
    });
    bench.store(News::Answer(Answer::Done));
    assert!(offer(&bench).1.is_empty());
    assert!(!bench.app.seen.edition.limited());
    bench.click(&[TEST]);
    assert_eq!(bench.opened().last(), Some(&to("Safari", &[TEST])));
    assert_eq!(bench.asked_store, [Wish::Restore, Wish::Restore]);
    assert!(!String::from_utf8_lossy(&write(bench.app.file.own())).contains(CHECKOUT));
}

#[test]
fn a_download_trial_needs_a_press_and_a_saved_start_but_no_price_or_checkout() {
    let mut bench = download();
    bench.calendar.pass(LENGTH);
    assert!(bench.app.seen.edition.limited());
    assert!(bench.asked_store.is_empty());
    let Control::Note { buttons, .. } = &bench.row("trial").control else {
        panic!("trial offer missing")
    };
    assert_eq!(buttons[0].key.as_str(), "start-trial");
    assert!(buttons[0].enabled);
    bench.set("start-trial", pressed());
    assert_eq!(bench.asked_store, [Wish::Trial]);
    assert!(bench.app.seen.edition.limited());
    assert!(offer(&bench).1.is_empty());
    bench.store(News::Answer(Answer::Failed(None)));
    assert!(bench.app.seen.edition.limited());
    let Control::Note { text, .. } = &bench.row("trial").control else {
        panic!("trial error missing")
    };
    assert!(
        text.contains("trial") && text.contains("Try again"),
        "{text}"
    );
    assert!(!offer(&bench).0.contains("couldn’t activate"));
    bench.set("start-trial", pressed());
    let start = bench.calendar.now();
    bench.store(News::Access {
        owns: false,
        trial: Some(start),
    });
    bench.store(News::Answer(Answer::Done));
    assert_eq!(
        bench.app.seen.edition.trial().deadline(),
        Some(start + LENGTH)
    );
    assert_eq!(offer(&bench).1, ["buy", "activate-license"]);
    assert_eq!(bench.asked_store, [Wish::Trial, Wish::Trial]);
    assert!(bench.opened().is_empty());
    assert!(!String::from_utf8_lossy(&write(bench.app.file.own())).contains("trial"));
}

#[test]
fn a_key_unlocks_the_download_during_the_trial_or_after_rules_pause() {
    for expired in [false, true] {
        let mut bench = download();
        let start = bench.calendar.now();
        // The adapter also sends the original date on an offline restart.
        bench.store(News::Access {
            owns: false,
            trial: Some(start),
        });
        bench.calendar.pass(LENGTH - Duration::from_secs(1));
        bench.click(&[TEST]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
        if expired {
            bench.calendar.pass(Duration::from_secs(1));
            bench.click(&[TEST]);
            assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
            bench.choose("browser:chrome");
        }
        bench.press(Surface::TrayMenu, "settings", &[]);
        bench.set("general", pressed());
        assert_eq!(bench.app.seen.edition.limited(), expired);
        let Control::Note { buttons, .. } = &bench.row("trial").control else {
            panic!("trial status missing")
        };
        assert!(buttons.is_empty());
        assert_eq!(offer(&bench).1, ["buy", "activate-license"]);
        bench.set("activate-license", pressed());
        bench.store(News::Answer(Answer::Nothing));
        assert_eq!(bench.app.seen.edition.limited(), expired);
        bench.set("activate-license", pressed());
        bench.store(News::Access {
            owns: true,
            trial: None,
        });
        bench.store(News::Answer(Answer::Done));
        assert!(find_row(bench.form(), "trial").is_none());
        assert_eq!(bench.asked_store, [Wish::Restore, Wish::Restore]);
        bench.calendar.pass(LENGTH);
        bench.click(&[TEST]);
        assert_eq!(bench.opened().last(), Some(&to("Safari", &[TEST])));
        assert!(!bench.app.seen.edition.limited());
    }
}

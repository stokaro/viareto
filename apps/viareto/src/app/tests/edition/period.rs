//! The trial and purchase are independent. Drive the real Settings and
//! picker events with a clock we can move across the boundary.

use super::*;
use crate::edition::trial::{LENGTH, Trial};
use crate::shop::{Answer, News, Wish};

const PLATFORMS: [Platform; 2] = [Platform::Macos, Platform::Windows];

impl Bench {
    /// The store has the verified date of a trial.
    fn trial_from(&mut self, start: SystemTime) {
        let owns =
            !self.app.seen.edition.limited() && self.app.seen.edition.trial().deadline().is_none();
        self.store(News::Access {
            owns,
            trial: Some(start),
        });
        self.store(News::Answer(Answer::Done));
    }

    pub(super) fn with_offer(&mut self, price: &str) {
        self.preview(true);
        self.press(Surface::TrayMenu, "settings", &[]);
        self.set("general", Change::Pressed(Vec::new()));
        self.store(News::Price(price.into()));
    }
}

#[test]
fn the_offer_requires_a_price_and_only_a_receipt_unlocks_the_trial() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer("");
        assert!(find_row(bench.form(), "trial").is_none());
        bench.store(News::Price("$1.00".into()));
        let Control::Note { text, buttons, .. } = &bench.row("trial").control else {
            panic!("expected the store terms")
        };
        assert!(text.contains("$1.00") && text.contains("two browsers"));
        assert_eq!(buttons[0].key.as_str(), "start-trial");
        bench.calendar.pass(LENGTH);
        assert!(bench.app.seen.edition.limited());
        bench.set("start-trial", Change::Pressed(Vec::new()));
        assert_eq!(bench.asked_store, [Wish::Price, Wish::Trial]);
        assert!(bench.app.seen.edition.limited());
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.choose("browser:chrome");
        bench.store(News::Answer(Answer::Canceled));
        assert_eq!(bench.app.seen.edition.trial(), Trial::Unused);
        bench.set("start-trial", Change::Pressed(Vec::new()));
        bench.trial_from(bench.calendar.now());
        assert!(
            bench
                .ticks
                .last()
                .is_some_and(|(_, wait)| *wait <= MOST_WAIT)
        );
        bench.click(&[TEST]);
        assert_eq!(
            bench.opened(),
            [to("Chrome", &[TEST]), to("Safari", &[TEST])]
        );
    }
}

#[test]
fn expiration_is_checked_before_a_click_even_if_the_wake_is_late() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        let before = write(bench.app.file.own());
        bench.preview(true);
        let start = bench.calendar.now();
        bench.trial_from(start);
        let tick = bench.ticks.last().unwrap().0;
        bench.calendar.pass(LENGTH - Duration::from_secs(1));
        bench.click(&[TEST]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
        bench.calendar.pass(Duration::from_secs(1));
        bench.click(&[TEST]);
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        bench.send(Message::Ticked(tick));
        bench.store(News::Price("$1.00".into()));
        bench.trial_from(bench.calendar.now());
        bench.trial_from(start);
        assert_eq!(bench.app.seen.edition.trial(), Trial::Ended);
        assert!(bench.options.is_none() && bench.told.is_empty());
        bench.choose("browser:chrome");
        assert_eq!(
            bench.opened(),
            [to("Safari", &[TEST]), to("Chrome", &[TEST])]
        );
        assert_eq!(write(bench.app.file.own()), before);
        bench.preview(false);
        bench.click(&[TEST]);
        assert_eq!(bench.opened().last(), Some(&to("Safari", &[TEST])));
    }
}

#[test]
fn a_timer_reduces_the_open_picker_without_dropping_the_link() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.preview(true);
        bench.trial_from(bench.calendar.now() - LENGTH + Duration::from_secs(3));
        let &(tick, delay) = bench.ticks.last().unwrap();
        assert_eq!(delay, Duration::from_secs(3));
        bench.click(&[LATER]);
        assert!(keys(&bench).contains(&"browser:safari"));
        let serial = bench.picker.as_ref().unwrap().serial;
        bench.calendar.pass(delay);
        bench.send(Message::Ticked(tick));
        bench.signal(Signal::Used(Event {
            surface: Surface::Picker,
            serial,
            action: Action::Used("browser:safari".into(), Change::Pressed(Vec::new())),
        }));
        assert_eq!(keys(&bench), ["browser:firefox", "browser:chrome"]);
        assert!(bench.picker().always.is_none() && bench.told.is_empty());
        bench.choose("browser:firefox");
        assert_eq!(bench.opened(), [to("Firefox", &[LATER])]);
    }
}

#[test]
fn a_purchase_at_the_deadline_keeps_destinations_chosen_for_waiting_links() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.preview(true);
        bench.trial_from(bench.calendar.now());
        let other = "https://another.example/next";
        bench.click(&[LATER, other]);
        bench.choose("each");
        bench.act(
            Surface::Waiting,
            Action::Used("all".into(), Change::Chosen("browser:safari".into())),
        );
        bench.calendar.pass(LENGTH);
        bench.preview(false);
        bench.press(Surface::Waiting, "open", &[]);
        assert_eq!(bench.opened(), [to("Safari", &[LATER, other])]);
        assert!(bench.app.waiting.is_empty());
    }
}

#[test]
fn the_permanent_purchase_outlives_the_trial() {
    for platform in PLATFORMS {
        let mut bench = fixture(platform);
        bench.with_offer("$1.00");
        bench.trial_from(bench.calendar.now());
        let tick = bench.ticks.last().unwrap().0;
        bench.preview(false);
        bench.calendar.pass(LENGTH);
        bench.send(Message::Ticked(tick));
        assert!(find_row(bench.form(), "trial").is_none());
        bench.click(&[TEST]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
        bench.preview(true);
        assert_eq!(bench.app.seen.edition.trial(), Trial::Ended);
        bench.click(&[TEST]);
        assert_eq!(keys(&bench).len(), 2);
    }
}

#[test]
fn a_store_event_cannot_add_payment_controls_to_other_editions() {
    for platform in [Platform::Macos, Platform::Windows, Platform::Linux] {
        let mut bench = fixture(platform);
        if platform == Platform::Linux {
            bench.preview(true);
        }
        bench.store(News::Price("$1.00".into()));
        bench.press(Surface::TrayMenu, "settings", &[]);
        assert!(find_row(bench.form(), "trial").is_none());
        bench.trial_from(bench.calendar.now());
        bench.calendar.pass(LENGTH);
        bench.click(&[TEST]);
        assert_eq!(bench.opened(), [to("Safari", &[TEST])]);
    }
}

/// The screenshots use January 2 at 10:00 UTC and the local store fixture's
/// sample price. Format only this one future date in the selected language.
struct TrialClock {
    clock: FakeCalendar,
    end: SystemTime,
    day: &'static str,
}

impl Calendar for TrialClock {
    fn now(&self) -> SystemTime {
        self.clock.now()
    }

    fn day(&self, at: SystemTime) -> String {
        if at == self.end {
            self.day.into()
        } else {
            self.clock.day(at)
        }
    }

    fn time(&self, at: SystemTime, with_seconds: bool) -> String {
        self.clock.time(at, with_seconds)
    }
}

pub(super) fn scenes(bench: &mut Bench, tag: &str) -> [(&'static str, Frame); 6] {
    bench.calendar.0.set(Duration::from_secs(1_798_884_000));
    let now = bench.calendar.now();
    let (price, date) = match tag {
        "ru" => ("1,00 $", "16 января 2027 г."),
        _ => ("$1.00", "January 16, 2027"),
    };
    bench.app.calendar = Box::new(TrialClock {
        clock: bench.calendar.clone(),
        end: now + LENGTH,
        day: date,
    });
    bench.set("general", Change::Pressed(Vec::new()));
    bench.store(News::Price(price.into()));
    let offer = bench.options.clone().unwrap();
    bench.set("start-trial", Change::Pressed(Vec::new()));
    let waiting = bench.options.clone().unwrap();
    bench.trial_from(now);
    let active = bench.options.clone().unwrap();
    let tick = bench.ticks.last().unwrap().0;
    bench.calendar.pass(LENGTH);
    bench.send(Message::Ticked(tick));
    let ended = bench.options.clone().unwrap();
    bench.set("buy", Change::Pressed(Vec::new()));
    let why = match tag {
        "ru" => "Не удалось подключиться к App Store.",
        _ => "Cannot connect to the App Store.",
    };
    bench.store(News::Answer(Answer::Failed(Some(why.into()))));
    let failed = bench.options.clone().unwrap();
    bench.set("buy", Change::Pressed(Vec::new()));
    bench.preview(false);
    bench.store(News::Answer(Answer::Done));
    let owned = bench.options.clone().unwrap();
    // The rest of the pictures shows the free mode.
    bench.preview(true);
    [
        ("offer", offer),
        ("starting", waiting),
        ("trial", active),
        ("ended", ended),
        ("failed", failed),
        ("owned", owned),
    ]
}

#[test]
fn settings_show_the_terms_deadline_and_expiration_in_both_languages() {
    for platform in PLATFORMS {
        for tag in ["en", "ru"] {
            let [_, _, _, offer, waiting, active, ended, ..] = frames(platform, tag);
            let expected = match tag {
                "ru" => [
                    "1,00 $",
                    "подтверждения",
                    "16 января 2027 г.",
                    "приостановлены",
                ],
                _ => ["$1.00", "Waiting", "January 16, 2027", "paused"],
            };
            for ((name, frame), wanted) in [offer, waiting, active, ended].into_iter().zip(expected)
            {
                let form = form(&frame);
                assert_eq!(form.page.as_str(), "general");
                let row = find_row(form, "trial").unwrap();
                let Control::Note { text, buttons, .. } = &row.control else {
                    panic!("expected a note")
                };
                assert!(text.contains(wanted), "{text}");
                assert_eq!(buttons.len(), usize::from(name == "offer"));
                if name == "offer" {
                    assert!(row.label.contains("14"));
                }
                if name == "trial" {
                    assert!(text.contains("10:00:00"));
                }
                assert!(frame.dialog.is_none());
            }
        }
    }
}

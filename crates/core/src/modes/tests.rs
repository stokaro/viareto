use super::*;
use crate::ports::Utc;
use crate::request::{Key, Keys};
use crate::rules::Rule;
use crate::settings::{export, read, write};
use crate::shortcuts::{Place, Shortcut};

/// Monday, 21 December 2026.
const MONDAY: i64 = 20_808;

/// The clocks of Berlin in 2026.
struct Berlin;

/// The day on which the clocks go from 2:00 to 3:00, a Sunday.
const SPRING: i64 = 20_541;
/// The day on which they go from 3:00 back to 2:00, a Sunday.
const FALL: i64 = 20_751;

impl Zone for Berlin {
    fn offset(&self, second: i64) -> i64 {
        let [spring, fall] = [SPRING, FALL].map(|day| day * DAY + 60 * MINUTE);
        if (spring..fall).contains(&second) {
            7200
        } else {
            3600
        }
    }
}

fn time(text: &str) -> TimeOfDay {
    TimeOfDay::parse(text).unwrap()
}

fn at(day: i64, text: &str) -> SystemTime {
    from_seconds(day * DAY + i64::from(time(text).0) * MINUTE)
}

/// The second at which the clocks of Berlin are this far ahead of UTC.
fn in_berlin(day: i64, text: &str, ahead: i64) -> SystemTime {
    from_seconds(seconds(at(day, text)) - ahead * 60 * MINUTE)
}

fn mode(id: &str, name: &str, schedule: &[(&[Weekday], &str, &str)]) -> Mode {
    let periods = schedule.iter();
    Mode {
        id: id.to_owned(),
        name: name.to_owned(),
        primary: Some(Target::browser(id)),
        schedule: periods
            .map(|(days, from, to)| Period::new(days, time(from), time(to)))
            .collect(),
        ..Mode::default()
    }
}

/// Work from Monday to Friday, and Night that wins no overlap with it.
fn settings() -> Settings {
    Settings {
        primary: Some(Target::browser("firefox")),
        alternative: Target::browser("opera"),
        modes: vec![
            mode("work", "Work", &[(&Weekday::ALL[..5], "09:00", "18:00")]),
            mode("night", "Night", &[(&Weekday::ALL, "17:00", "02:00")]),
        ],
        ..Settings::default()
    }
}

fn now(settings: &Settings, at: SystemTime) -> (String, Why) {
    let current = settings.current_mode(at, &Utc);
    (current.id, current.why)
}

#[test]
fn a_time_of_day_is_read_and_written() {
    for (text, written) in [("09:00", "09:00"), ("9:05", "09:05"), (" 23:59 ", "23:59")] {
        assert_eq!(time(text).to_string(), written);
    }
    for text in ["24:00", "12:60", "12", "", "+1:00", "1:-1", "012:00", "a:b"] {
        assert_eq!(TimeOfDay::parse(text), None, "{text}");
    }
    let period: Period =
        serde_json::from_str(r#"{ "days": ["monday"], "from": "09:00", "to": "18:00" }"#).unwrap();
    assert_eq!(
        period,
        Period::new(&[Weekday::Monday], time("9:00"), time("18:00"))
    );
}

#[test]
fn a_day_has_its_name() {
    assert_eq!(Weekday::of(0), Weekday::Thursday);
    assert_eq!(Weekday::of(-1), Weekday::Wednesday);
    assert_eq!(Weekday::of(MONDAY), Weekday::Monday);
    assert_eq!(Weekday::of(SPRING), Weekday::Sunday);
}

#[test]
fn without_modes_the_default_one_is_in_force() {
    let settings = Settings::default();
    let current = settings.current_mode(at(MONDAY, "10:00"), &Utc);
    assert_eq!((current.id.as_str(), current.why), (DEFAULT, Why::Nothing));
    assert_eq!(current.until, None);
    assert_eq!(settings.next_change(at(MONDAY, "10:00"), &Utc), None);
}

#[test]
fn a_schedule_changes_the_mode_at_its_times() {
    let settings = settings();
    let cases = [
        (MONDAY, "01:59", "night"),
        (MONDAY, "02:00", DEFAULT),
        (MONDAY, "08:59", DEFAULT),
        (MONDAY, "09:00", "work"),
        // The first one in the list wins the hour that both want.
        (MONDAY, "17:30", "work"),
        (MONDAY, "18:00", "night"),
        (MONDAY + 1, "00:00", "night"),
        (MONDAY + 5, "12:00", DEFAULT),
        (MONDAY + 5, "17:00", "night"),
    ];
    for (day, text, id) in cases {
        let (found, why) = now(&settings, at(day, text));
        assert_eq!((found.as_str(), why), (id, Why::Schedule), "{day} {text}");
    }
    let next = |day, text| settings.next_change(at(day, text), &Utc);
    assert_eq!(next(MONDAY, "02:00"), Some(at(MONDAY, "09:00")));
    // The start of the other one changes nothing.
    assert_eq!(next(MONDAY, "09:00"), Some(at(MONDAY, "18:00")));
    assert_eq!(next(MONDAY, "18:00"), Some(at(MONDAY + 1, "02:00")));
}

#[test]
fn a_period_can_last_a_whole_day_and_a_week() {
    let one = |days: &[Weekday]| Settings {
        modes: vec![mode("m", "M", &[(days, "10:00", "10:00")])],
        ..Settings::default()
    };
    let monday = one(&[Weekday::Monday]);
    assert_eq!(now(&monday, at(MONDAY + 1, "09:59")).0, "m");
    assert_eq!(now(&monday, at(MONDAY + 1, "10:00")).0, DEFAULT);
    let next = monday.next_change(at(MONDAY + 1, "10:00"), &Utc);
    assert_eq!(next, Some(at(MONDAY + 7, "10:00")));
    let always = one(&Weekday::ALL);
    assert_eq!(always.next_change(at(MONDAY, "12:00"), &Utc), None);
    assert_eq!(one(&[]).next_change(at(MONDAY, "12:00"), &Utc), None);
}

#[test]
fn a_switch_holds_until_the_schedule_changes_the_mode() {
    let mut settings = settings();
    settings.switch_mode(DEFAULT, at(MONDAY, "10:00"), &Utc);
    let current = settings.current_mode(at(MONDAY, "17:59"), &Utc);
    assert_eq!((current.id.as_str(), current.why), (DEFAULT, Why::Chosen));
    assert_eq!(current.until, Some(at(MONDAY, "18:00")));
    assert_eq!(
        now(&settings, at(MONDAY, "18:00")),
        ("night".to_owned(), Why::Schedule)
    );
    // Also after a restart, and after days without the program.
    let settings = read(&write(&settings)).settings;
    assert_eq!(now(&settings, at(MONDAY, "12:00")).1, Why::Chosen);
    assert_eq!(now(&settings, at(MONDAY + 2, "12:00")).0, "work");
}

#[test]
fn a_switch_without_a_schedule_stays() {
    let mut settings = settings();
    for mode in &mut settings.modes {
        mode.schedule.clear();
    }
    settings.switch_mode("night", at(MONDAY, "10:00"), &Utc);
    let current = settings.current_mode(at(MONDAY + 400, "10:00"), &Utc);
    assert_eq!((current.id.as_str(), current.why), ("night", Why::Chosen));
    assert_eq!(current.until, None);
    settings.switch_mode(DEFAULT, at(MONDAY, "11:00"), &Utc);
    assert_eq!(now(&settings, at(MONDAY, "11:00")).1, Why::Nothing);
    assert_eq!(settings.switched, None);
    settings.switch_mode("gone", at(MONDAY, "11:00"), &Utc);
    assert_eq!(settings.switched, None);
}

#[test]
fn switching_to_the_mode_of_the_schedule_follows_it_again() {
    let mut settings = settings();
    settings.switch_mode("night", at(MONDAY, "10:00"), &Utc);
    settings.switch_mode("work", at(MONDAY, "11:00"), &Utc);
    assert_eq!(settings.switched, None);
    settings.switch_mode("night", at(MONDAY, "10:00"), &Utc);
    settings.follow_schedule();
    assert_eq!(now(&settings, at(MONDAY, "11:00")).0, "work");
}

#[test]
fn a_clock_that_went_back_does_not_end_a_switch() {
    let mut settings = settings();
    settings.switch_mode("night", at(MONDAY, "10:00"), &Utc);
    assert_eq!(now(&settings, at(MONDAY - 9, "10:00")).0, "night");
}

#[test]
fn a_schedule_follows_the_clocks_of_the_user() {
    let modes = [mode("m", "M", &[(&Weekday::ALL, "02:30", "04:00")])];
    let next = |after: SystemTime| {
        let next = next_change(&modes, seconds(after), &Berlin);
        next.map(from_seconds)
    };
    // The day before each change, and the one after.
    for (day, ahead) in [
        (SPRING - 1, 1),
        (SPRING + 1, 2),
        (FALL - 1, 2),
        (FALL + 1, 1),
    ] {
        let start = in_berlin(day, "02:30", ahead);
        assert_eq!(next(in_berlin(day, "00:00", ahead)), Some(start), "{day}");
        assert_eq!(next(start), Some(in_berlin(day, "04:00", ahead)), "{day}");
    }
    // There is no 2:30 on this day, so it starts when the clocks jump to 3:00.
    let start = in_berlin(SPRING, "03:00", 2);
    assert_eq!(next(in_berlin(SPRING, "00:00", 1)), Some(start));
    assert_eq!(next(start), Some(in_berlin(SPRING, "04:00", 2)));
    // And 2:30 comes twice on this one. The first counts, and nothing changes
    // when the clocks go back.
    let start = in_berlin(FALL, "02:30", 2);
    assert_eq!(next(in_berlin(FALL, "00:00", 2)), Some(start));
    assert_eq!(next(start), Some(in_berlin(FALL, "04:00", 1)));
}

#[test]
fn a_switch_holds_over_a_change_of_the_clocks() {
    let mut settings = settings();
    let before = in_berlin(SPRING - 1, "23:00", 1);
    settings.switch_mode("work", before, &Berlin);
    let end = in_berlin(SPRING, "03:00", 2);
    let current = settings.current_mode(before, &Berlin);
    assert_eq!((current.id.as_str(), current.until), ("work", Some(end)));
}

#[test]
fn a_mode_has_its_browsers() {
    let mut settings = settings();
    settings.modes[0].alternative = Some(Target::Prompt);
    let named = |settings: &Settings, at| {
        let now = settings.in_force(at, &Utc);
        (now.primary.cloned(), now.alternative.clone())
    };
    assert_eq!(
        named(&settings, at(MONDAY, "10:00")),
        (Some(Target::browser("work")), Target::Prompt)
    );
    // What a mode leaves open comes from the default one.
    assert_eq!(
        named(&settings, at(MONDAY, "20:00")),
        (Some(Target::browser("night")), Target::browser("opera"))
    );
    settings.modes[1].primary = None;
    assert_eq!(
        named(&settings, at(MONDAY, "20:00")).0,
        Some(Target::browser("firefox"))
    );
}

#[test]
fn a_browser_for_a_while_comes_before_every_mode() {
    let mut settings = settings();
    let start = at(MONDAY, "08:45");
    settings.lend(Target::browser("safari"), start + Duration::from_mins(30));
    let primary = |settings: &Settings, at| settings.in_force(at, &Utc).primary.cloned();
    for text in ["08:45", "09:14"] {
        let safari = Some(Target::browser("safari"));
        assert_eq!(primary(&settings, at(MONDAY, text)), safari, "{text}");
    }
    let end = at(MONDAY, "09:15");
    assert_eq!(primary(&settings, end), Some(Target::browser("work")));
    // The schedule goes on in the meantime.
    assert_eq!(settings.next_change(start, &Utc), Some(at(MONDAY, "09:00")));
    let between = at(MONDAY, "09:00");
    assert_eq!(settings.next_change(between, &Utc), Some(end));
    let mut settings = read(&write(&settings)).settings;
    assert!(settings.for_now(between).is_some());
    // A choice of the user ends it.
    settings.choose_primary(Target::browser("chrome"), between, &Utc);
    assert_eq!(settings.for_now, None);
    assert_eq!(settings.modes[0].primary, Some(Target::browser("chrome")));
    assert_eq!(settings.primary, Some(Target::browser("firefox")));
}

#[test]
fn a_number_that_is_no_time_does_no_harm() {
    let mut settings = settings();
    settings.lend(Target::Prompt, from_millis(u64::MAX));
    settings.for_now.as_mut().unwrap().until = u64::MAX;
    settings.switched = Some(Switched {
        mode: "work".to_owned(),
        at: u64::MAX,
        extra: Extra::new(),
    });
    let at = at(MONDAY, "12:00");
    let _ = settings.in_force(at, &Utc);
    if let Some(next) = settings.next_change(at, &Utc) {
        assert!(next > at);
    }
}

#[test]
fn a_focus_lends_a_mode_and_a_browser() {
    let mut settings = settings();
    let noon = at(MONDAY, "12:00");
    settings.begin_focus(Some(Target::browser("safari")), Some("night".to_owned()));
    let in_force = settings.in_force(noon, &Utc);
    assert_eq!(in_force.primary, Some(&Target::browser("safari")));
    assert_eq!(
        (in_force.mode.id.as_str(), in_force.mode.why),
        ("night", Why::Focus)
    );
    // It is in the file, so a restart changes nothing, and it is not in one
    // for another computer.
    assert_eq!(read(&write(&settings)).settings, settings);
    assert_eq!(read(&export(&settings, None)).settings.focus, None);
    settings.end_focus();
    assert_eq!(now(&settings, noon).0, "work");

    // A mode that the user switched to is there again afterwards.
    settings.switch_mode("night", noon, &Utc);
    settings.begin_focus(None, Some("work".to_owned()));
    assert_eq!(now(&settings, noon).1, Why::Focus);
    settings.end_focus();
    assert_eq!(now(&settings, noon), ("night".to_owned(), Why::Chosen));

    // One that does not exist lends nothing.
    settings.begin_focus(None, Some("gone".to_owned()));
    assert_eq!(settings.focus, None);
}

#[test]
fn a_choice_during_a_focus_stays() {
    let mut settings = settings();
    let noon = at(MONDAY, "12:00");
    settings.begin_focus(Some(Target::browser("safari")), Some("night".to_owned()));
    settings.choose_primary(Target::browser("chrome"), noon, &Utc);
    assert_eq!(settings.modes[1].primary, Some(Target::browser("chrome")));
    settings.switch_mode(DEFAULT, noon, &Utc);
    assert_eq!(settings.focus, None);
    settings.choose_primary(Target::browser("vivaldi"), noon, &Utc);
    settings.choose_alternative(Target::Prompt, noon, &Utc);
    settings.end_focus();
    assert_eq!(settings.primary, Some(Target::browser("vivaldi")));
    assert_eq!(settings.alternative, Target::Prompt);
    assert_eq!(now(&settings, noon), (DEFAULT.to_owned(), Why::Chosen));
}

#[test]
fn a_mode_goes_with_its_rules_or_without_them() {
    let mut settings = settings();
    for (id, modes) in [("a", &["work"][..]), ("b", &["work", "night"]), ("c", &[])] {
        let mut rule = Rule::new(id, id, Target::Prompt);
        rule.modes = modes.iter().map(|&mode| mode.to_owned()).collect();
        settings.rules.push(rule);
    }
    let noon = at(MONDAY, "12:00");
    settings.switch_mode(DEFAULT, noon, &Utc);
    settings.switch_mode("night", noon, &Utc);
    let only_in = |ids: &[&str]| {
        let ids: Vec<String> = ids.iter().map(|&id| id.to_owned()).collect();
        settings.rules_only_in(&ids)
    };
    assert_eq!(only_in(&["work"]), 1);
    assert_eq!(only_in(&["night"]), 0);
    assert_eq!(only_in(&["night", "work"]), 2);
    let ids = |settings: &Settings| {
        let rules = settings.rules.iter();
        rules
            .map(|rule| format!("{} {}", rule.id, rule.modes.join(" ")))
            .collect::<Vec<_>>()
    };
    let mut kept = settings.clone();
    kept.remove_mode("work", true);
    assert_eq!(ids(&kept), ["a ", "b night", "c "]);
    let mut gone = settings.clone();
    gone.remove_mode("work", false);
    assert_eq!(ids(&gone), ["b night", "c "]);
    // The mode in force can go too.
    gone.begin_focus(None, Some("night".to_owned()));
    gone.remove_mode("night", true);
    assert_eq!((&gone.switched, &gone.focus), (&None, &None));
    assert_eq!(now(&gone, noon), (DEFAULT.to_owned(), Why::Nothing));
}

#[test]
fn the_user_adds_changes_and_moves_modes() {
    let mut settings = settings();
    let ids = |settings: &Settings| {
        let modes = settings.modes.iter();
        modes.map(|mode| mode.id.clone()).collect::<Vec<_>>()
    };
    assert_eq!(ids(&settings), ["work", "night"]);
    let named = |id: &str, name: &str| Mode {
        id: id.to_owned(),
        name: name.to_owned(),
        ..Mode::default()
    };
    settings.put_mode(named("", "Travel"));
    settings.put_mode(named("night", "Late"));
    assert_eq!(ids(&settings), ["work", "night", "mode-1"]);
    assert_eq!(settings.mode_name("night"), Some("Late"));
    settings.move_mode("mode-1", Some("work"));
    settings.move_mode("work", None);
    settings.move_mode("work", Some("work"));
    settings.move_mode("gone", Some("work"));
    assert_eq!(ids(&settings), ["mode-1", "night", "work"]);

    // The keys for the next mode go with the last mode.
    let place = Place::find("KeyM").unwrap();
    let keys = Some(Shortcut::new(Keys::NONE.with(Key::Alt), place));
    settings.shortcuts.set(Command::NextMode, keys);
    settings.remove_mode("work", true);
    settings.remove_mode("night", true);
    assert_eq!(settings.shortcuts.next_mode, keys);
    settings.remove_mode("mode-1", true);
    assert_eq!(settings.shortcuts.next_mode, None);
}

#[test]
fn a_mode_is_found_by_its_name() {
    let settings = settings();
    let found = |wanted| settings.find_mode(wanted);
    assert_eq!(found("work"), Some("work"));
    assert_eq!(found(" NIGHT "), Some("night"));
    assert_eq!(found("Default"), Some(DEFAULT));
    assert_eq!(found("Home"), None);
}

#[test]
fn a_moment_is_shown_by_the_clocks_of_the_user() {
    let moment = in_berlin(MONDAY, "00:30", 1);
    assert_eq!(shown(moment, &Berlin), (Weekday::Monday, time("00:30")));
    assert_eq!(shown(moment, &Utc), (Weekday::Sunday, time("23:30")));
}

#[test]
fn the_modes_follow_each_other() {
    let mut settings = settings();
    let noon = at(MONDAY, "12:00");
    let mut seen = Vec::new();
    for _ in 0..3 {
        let next = settings.mode_after(&now(&settings, noon).0).to_owned();
        settings.switch_mode(&next, noon, &Utc);
        seen.push(next);
    }
    assert_eq!(seen, ["night", DEFAULT, "work"]);
    assert_eq!(Settings::default().mode_after(DEFAULT), DEFAULT);
}

#[test]
fn every_mode_has_an_identity_of_its_own() {
    let content = r#"{
        "schema_version": 2,
        "modes": [
            { "id": "a", "name": "A" }, { "id": "a", "name": "B" },
            { "id": "default", "name": "C" }, { "id": "", "name": "D", "color": "red" }
        ]
    }"#;
    let settings = read(content.as_bytes()).settings;
    let names: Vec<_> = settings.mode_names().collect();
    assert_eq!(
        names,
        [
            (DEFAULT, DEFAULT_NAME),
            ("a", "A"),
            ("mode-1", "B"),
            ("mode-2", "C"),
            ("mode-3", "D")
        ]
    );
    assert_eq!(settings.modes[3].extra["color"], "red");
}

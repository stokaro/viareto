//! The date and the time of day the way the language settings of the user write
//! them. Any thread can call this.

use std::time::SystemTime;

use gtk::glib;

fn local(at: SystemTime) -> Option<glib::DateTime> {
    let since = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    glib::DateTime::from_unix_local(i64::try_from(since.as_secs()).ok()?).ok()
}

fn written(at: &glib::DateTime, format: &str) -> String {
    at.format(format).map(Into::into).unwrap_or_default()
}

/// The day in words. `now` tells which one is today.
pub fn day(
    at: SystemTime,
    now: SystemTime,
    today: fn() -> String,
    yesterday: fn() -> String,
) -> String {
    let Some(at) = local(at) else {
        return String::new();
    };
    let date = |day: &glib::DateTime| day.ymd();
    let now = local(now);
    let is_before = |days: i32| {
        let day = now.as_ref().and_then(|now| now.add_days(-days).ok());
        day.is_some_and(|day| date(&day) == date(&at))
    };
    if is_before(0) {
        today()
    } else if is_before(1) {
        yesterday()
    } else if month_is_first() {
        written(&at, "%B %-d, %Y")
    } else {
        written(&at, "%-d %B %Y")
    }
}

/// Whether a short date is written like 12/23/2026.
fn month_is_first() -> bool {
    let sample = glib::DateTime::from_utc(2003, 2, 1, 0, 0, 0.0);
    sample.is_ok_and(|day| {
        let short = written(&day, "%x");
        short.trim_start_matches('0').starts_with('2') && !short.starts_with("2003")
    })
}

/// The time of day, with the seconds or without.
pub fn time(at: SystemTime, with_seconds: bool) -> String {
    let Some(at) = local(at) else {
        return String::new();
    };
    written(
        &at,
        match (has_two_halves(), with_seconds) {
            (true, true) => "%-I:%M:%S %p",
            (true, false) => "%-I:%M %p",
            (false, true) => "%H:%M:%S",
            (false, false) => "%H:%M",
        },
    )
}

/// A time without a day, in minutes since midnight.
pub fn minutes(minutes: i32) -> String {
    let at = glib::DateTime::from_utc(2003, 2, 1, minutes / 60 % 24, minutes % 60, 0.0);
    let format = if has_two_halves() {
        "%-I:%M %p"
    } else {
        "%H:%M"
    };
    at.map(|at| written(&at, format)).unwrap_or_default()
}

/// The minutes since midnight that somebody has typed, such as "9", "17:30"
/// or "5:30 pm". `None` when a day has no such time.
pub fn read_minutes(text: &str) -> Option<i32> {
    let text = text.trim().to_lowercase();
    let end = |digits: &str| {
        let is_digit = |letter: char| letter.is_ascii_digit();
        digits
            .find(|letter| !is_digit(letter))
            .unwrap_or(digits.len())
    };
    let (hour, rest) = text.split_at(end(&text));
    let mut hour: i32 = hour.parse().ok()?;
    let mut rest = rest.trim_start();
    let mut minute = 0;
    if let Some(after) = rest.strip_prefix([':', '.']) {
        let (digits, more) = after.split_at(end(after));
        minute = digits.parse().ok()?;
        rest = more.trim_start();
    }
    let half = |hour| {
        let at = glib::DateTime::from_utc(2003, 2, 1, hour, 0, 0.0);
        at.map(|at| written(&at, "%p").to_lowercase())
            .unwrap_or_default()
    };
    let (before, after) = (half(9), half(21));
    match rest {
        "" => {}
        half if half == after || matches!(half, "pm" | "p" | "p.m.") => {
            hour = hour % 12 + 12;
        }
        half if half == before || matches!(half, "am" | "a" | "a.m.") => hour %= 12,
        _ => return None,
    }
    let is_time = (0..24).contains(&hour) && (0..60).contains(&minute);
    is_time.then_some(hour * 60 + minute)
}

/// Whether the hours go to twelve, twice a day.
pub fn has_two_halves() -> bool {
    let sample = glib::DateTime::from_utc(2003, 2, 1, 15, 0, 0.0);
    sample.is_ok_and(|at| !written(&at, "%X").contains("15"))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const DAY: Duration = Duration::from_secs(86_400);

    #[test]
    fn days_have_words_and_times_have_minutes() {
        let now = SystemTime::now();
        let day = |at, now| {
            day(
                at,
                now,
                || "This day".to_owned(),
                || "The day before".to_owned(),
            )
        };
        assert_eq!(day(now, now), "This day");
        let noon = SystemTime::UNIX_EPOCH + DAY * 20_810 + Duration::from_secs(12 * 3600);
        assert_eq!(day(noon - DAY, noon), "The day before");
        assert!(day(now - DAY * 40, now).contains(' '));
        assert_eq!(day(SystemTime::UNIX_EPOCH - DAY, now), "");
        // The tests have no language, so this is the plain form.
        let noon = local(now).unwrap();
        assert_eq!(time(now, false), written(&noon, "%H:%M"));
        assert_eq!(time(now, true).len(), 8);
        assert_eq!(minutes(9 * 60 + 5), "09:05");
    }

    #[test]
    fn a_typed_time_is_read() {
        for (text, time) in [
            ("9", Some((9, 0))),
            (" 09:05 ", Some((9, 5))),
            ("17.30", Some((17, 30))),
            ("5:30 PM", Some((17, 30))),
            ("12 am", Some((0, 0))),
            ("12:15 p.m.", Some((12, 15))),
            ("0:00", Some((0, 0))),
            ("24:00", None),
            ("9:60", None),
            ("9:", None),
            ("noon", None),
            ("9 o'clock", None),
            ("", None),
        ] {
            let time = time.map(|(hour, minute)| hour * 60 + minute);
            assert_eq!(read_minutes(text), time, "{text:?}");
        }
    }
}

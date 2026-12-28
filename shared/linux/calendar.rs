//! The date and the time of day the way the language settings of the user write
//! them. Any thread can call this.

use std::time::SystemTime;

use crate::desktop_io::glib;

fn local(at: SystemTime) -> Option<glib::DateTime> {
    let since = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    glib::DateTime::from_unix_local(i64::try_from(since.as_secs()).ok()?).ok()
}

pub(crate) fn written(at: &glib::DateTime, format: &str) -> String {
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
    }
}

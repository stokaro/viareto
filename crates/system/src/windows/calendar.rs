//! The date and the time of day, as the user has set them up in the region
//! settings.

use std::time::SystemTime;

use viareto_core::ports::Calendar;
use viareto_core::say;

use super::{System, ffi};

impl Calendar for System {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }

    fn day(&self, at: SystemTime) -> String {
        day(at, self.now()).unwrap_or_default()
    }

    fn time(&self, at: SystemTime, with_seconds: bool) -> String {
        let local = ffi::local_time(at);
        let time = local.and_then(|at| ffi::written_time(&at, with_seconds));
        time.unwrap_or_default()
    }
}

/// `now` tells which day is today.
fn day(at: SystemTime, now: SystemTime) -> Option<String> {
    let (at, now) = (ffi::local_time(at)?, ffi::local_time(now)?);
    let is_same =
        |day: &ffi::Local| (day.wYear, day.wMonth, day.wDay) == (at.wYear, at.wMonth, at.wDay);
    if is_same(&now) {
        return Some(say!("day-today"));
    }
    if ffi::day_before(&now).is_some_and(|day| is_same(&day)) {
        return Some(say!("day-yesterday"));
    }
    ffi::written_day(&at)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    const DAY: Duration = Duration::from_hours(24);

    #[test]
    fn a_day_is_named_from_today() {
        let now = UNIX_EPOCH + DAY * 20_810 + Duration::from_hours(12);
        assert_eq!(day(now, now).as_deref(), Some("Today"));
        assert_eq!(day(now - DAY, now).as_deref(), Some("Yesterday"));
        let written = day(now - DAY * 2, now).unwrap();
        assert!(written.contains("2026"), "{written}");
        // The first day of a month comes after the last one of another.
        let first = UNIX_EPOCH + DAY * 20_454 + Duration::from_hours(12);
        assert_eq!(day(first - DAY, first).as_deref(), Some("Yesterday"));
    }

    #[test]
    fn the_seconds_are_there_when_they_are_wanted() {
        let system = System::default();
        let at = UNIX_EPOCH + Duration::from_hours(13) + Duration::from_secs(47);
        let (short, long) = (system.time(at, false), system.time(at, true));
        assert!(!short.contains("47"), "{short}");
        assert!(long.contains("47") && long.len() > short.len(), "{long}");
    }
}

//! The time zone of the user.

use viareto_core::ports::Zone;

use crate::System;

impl Zone for System {
    /// The library reads the settings of the system again every few minutes,
    /// so a journey to another zone needs no new start.
    #[cfg(unix)]
    fn offset(&self, second: i64) -> i64 {
        let at = jiff::Timestamp::from_second(second).unwrap_or_default();
        jiff::tz::TimeZone::system().to_offset(at).seconds().into()
    }

    #[cfg(windows)]
    fn offset(&self, second: i64) -> i64 {
        use std::time::{Duration, UNIX_EPOCH};

        let since = Duration::from_secs(second.try_into().unwrap_or_default());
        crate::windows::ahead_of_utc(UNIX_EPOCH + since).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_is_one_that_exists() {
        let system = System::default();
        // Both halves of a year, for the zones that move their clocks.
        for second in [1_767_225_600, 1_782_864_000] {
            let offset = system.offset(second);
            assert_eq!(offset % (15 * 60), 0, "{offset}");
            assert!((-12 * 3600..=14 * 3600).contains(&offset), "{offset}");
            // It is the same at the next second.
            assert_eq!(system.offset(second + 1), offset);
        }
    }
}

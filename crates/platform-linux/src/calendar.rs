//! A time of day in the GTK spin button.

use gtk::glib;

use crate::dates::written;
pub use crate::dates::{day, has_two_halves, time};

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_shown() {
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

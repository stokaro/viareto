//! The General page in the store preview.

use super::{Button, Moment, Row, Seen, Tone, say};
use crate::app::shell;

/// Only a store preview can supply a trial or its price.
pub(super) fn trial(seen: &Seen, moment: Moment<'_>) -> Option<Row> {
    use crate::edition::trial::Trial;

    let (title, text, buttons) = match seen.edition.trial() {
        Trial::Unknown => return None,
        Trial::Available(price) => (
            say!("store-trial-title"),
            say!("store-trial-terms", price = price),
            vec![Button::new("start-trial", say!("store-trial-start"))],
        ),
        Trial::Waiting(_) => (
            say!("store-trial-title"),
            say!("store-trial-wait"),
            Vec::new(),
        ),
        Trial::Active { end, .. } => (
            say!("store-trial-active"),
            say!(
                "store-trial-until",
                day = moment.calendar.day(end),
                time = moment.calendar.time(end, true),
            ),
            Vec::new(),
        ),
        Trial::Ended => (
            say!("store-trial-ended"),
            say!("store-trial-free"),
            Vec::new(),
        ),
    };
    Some(Row::new(
        "trial",
        title,
        shell::note(Tone::Plain, text, buttons),
    ))
}

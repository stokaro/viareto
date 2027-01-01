//! How the edition from the website stays up to date, on the page General.

use viareto_core::{PRODUCT_NAME, VERSION};

use super::{Button, Change, Control, Key, Moment, Row, Section, Tone, say};
use crate::app::shell;
use crate::app::updates::UPDATES;
use crate::updates::{Updates, Wish};

const VERSION_ROW: &str = "version";
const CHECK: &str = "check-for-updates";

pub(super) fn section(updates: &Updates, moment: Moment<'_>) -> Section {
    let mut automatic = Row::new(
        UPDATES,
        say!("updates-automatic"),
        Control::Switch(updates.automatic),
    )
    .help(say!("updates-automatic-help"))
    .words(&say!("updates-search"));
    automatic.problem = updates
        .problem
        .as_ref()
        .map(|why| say!("updates-problem", why = why));
    let (text, button) = match (&updates.available, updates.last) {
        (Some(version), _) => (
            say!("updates-available", version = version),
            say!("updates-show"),
        ),
        (None, Some(last)) => (
            say!(
                "updates-last",
                day = moment.calendar.day(last),
                time = moment.calendar.time(last, false),
            ),
            say!("updates-check"),
        ),
        (None, None) => (say!("updates-never"), say!("updates-check")),
    };
    let check = Button::new(CHECK, button).enabled(updates.problem.is_none());
    let version = Row::new(
        VERSION_ROW,
        format!("{PRODUCT_NAME} {VERSION}"),
        shell::note(Tone::Plain, text, vec![check]),
    );
    Section::new(vec![automatic, version]).title(say!("updates-title"))
}

pub(super) fn used(key: &Key, change: &Change) -> Option<Wish> {
    match (key.as_str(), change) {
        (CHECK, Change::Pressed(_)) => Some(Wish::Check),
        (UPDATES, Change::Switched(on)) => Some(Wish::Automatic(*on)),
        _ => None,
    }
}

//! The offer of the store on the page General.

use viareto_core::feature::Platform;

use super::{Button, Key, Moment, Row, Section, Seen, Tone, say};
use crate::app::shell;
use crate::edition::Edition;
use crate::edition::trial::Trial;
use crate::shop::{Answer, Price, Shop, Wish as Ask};

const PURCHASE: &str = "purchase";
const TRIAL: &str = "trial";
const START_TRIAL: &str = "start-trial";
const BUY: &str = "buy";
const RESTORE: &str = "restore-purchase";
#[cfg(any(test, paddle))]
const ACTIVATE: &str = "activate-license";
const ASK_AGAIN: &str = "ask-for-price";
const SHOW_OFFER: &str = "show-offer";

/// Puts the offer above everything else on the page. A purchase needs no such
/// place, so it moves to the end.
pub(super) fn add(
    sections: &mut Vec<Section>,
    seen: &Seen,
    platform: Platform,
    moment: Moment<'_>,
) {
    let store = match platform {
        Platform::Windows => say!("store-name-windows"),
        Platform::Macos | Platform::Linux => say!("store-name-macos"),
    };
    match seen.edition {
        Edition::Full => {}
        Edition::Store { free: false, .. } => {
            let text = shell::note(Tone::Success, say!("store-owned"), Vec::new());
            sections.push(Section::new(vec![Row::new(
                PURCHASE,
                say!("store-full-title"),
                text,
            )]));
        }
        Edition::Store { .. } => {
            let mut rows: Vec<Row> = trial(seen, moment).into_iter().collect();
            rows.push(purchase(&seen.shop, &store));
            sections.insert(0, Section::new(rows));
        }
    }
}

/// Only an explicit press of Paste License Key reads the clipboard.
#[cfg(any(test, paddle))]
fn direct(shop: &Shop) -> Row {
    let ready = shop.waits.is_none();
    let (tone, text) = match shop.last {
        Some(Answer::Nothing) => (Tone::Warning, say!("direct-invalid")),
        Some(Answer::Failed(_)) => (Tone::Warning, say!("direct-failed")),
        _ => (Tone::Plain, say!("direct-terms")),
    };
    let buttons = vec![
        Button::new(BUY, say!("direct-buy")).enabled(ready),
        Button::new(ACTIVATE, say!("direct-activate")).enabled(ready),
    ];
    Row::new(
        PURCHASE,
        say!("store-full-title"),
        shell::note(tone, text, buttons),
    )
}

/// The download starts its trial locally. The store needs a price first.
fn trial(seen: &Seen, moment: Moment<'_>) -> Option<Row> {
    let shop = &seen.shop;
    let (title, text, buttons) = match (seen.edition.trial(), &shop.price) {
        (Trial::Active { end, .. }, _) => (
            say!("store-trial-active"),
            say!(
                "store-trial-until",
                day = moment.calendar.day(end),
                time = moment.calendar.time(end, true),
            ),
            Vec::new(),
        ),
        (Trial::Ended, _) => (
            say!("store-trial-ended"),
            say!("store-trial-free"),
            Vec::new(),
        ),
        #[cfg(any(test, paddle))]
        (Trial::Unused, _) if shop.checkout.is_some() => {
            let (tone, text) = if shop.trial_failed {
                (Tone::Warning, say!("direct-trial-failed"))
            } else {
                (Tone::Plain, say!("direct-trial-terms"))
            };
            let start =
                Button::new(START_TRIAL, say!("direct-trial-start")).enabled(shop.waits.is_none());
            return Some(Row::new(
                TRIAL,
                say!("store-trial-active"),
                shell::note(tone, text, vec![start]),
            ));
        }
        (Trial::Unused, _) if shop.waits == Some(Ask::Trial) => (
            say!("store-trial-title"),
            say!("store-trial-wait"),
            Vec::new(),
        ),
        (Trial::Unused, Price::Known(price)) => (
            say!("store-trial-title"),
            say!("store-trial-terms", price = price),
            vec![Button::new(START_TRIAL, say!("store-trial-start")).enabled(shop.waits.is_none())],
        ),
        (Trial::Unused, _) => return None,
    };
    Some(Row::new(
        TRIAL,
        title,
        shell::note(Tone::Plain, text, buttons),
    ))
}

fn purchase(shop: &Shop, store: &str) -> Row {
    #[cfg(any(test, paddle))]
    if shop.checkout.is_some() {
        return direct(shop);
    }
    let mut tone = Tone::Plain;
    let mut text = match &shop.price {
        Price::Known(_) => say!("store-full-terms"),
        Price::Asked => say!("store-full-asks", store = store),
        Price::Unknown(Some(why)) => say!("store-full-no-price", store = store, why = why),
        Price::Unknown(None) => say!("store-full-not-offered", store = store),
    };
    let about = match &shop.last {
        _ if matches!(shop.waits, Some(Ask::Buy | Ask::Restore)) => {
            Some(say!("store-full-waits", store = store))
        }
        Some(Answer::Approval) => Some(say!("store-approval")),
        Some(Answer::Nothing) => Some(say!("store-nothing", store = store)),
        Some(Answer::Failed(why)) => {
            tone = Tone::Warning;
            Some(match why {
                Some(why) => say!("store-failed", store = store, why = why),
                None => say!("store-failed-unknown", store = store),
            })
        }
        Some(Answer::Done | Answer::Canceled) | None => None,
    };
    // What has just happened is more urgent than the offer.
    if let Some(about) = about {
        text = about;
    }
    let first = match &shop.price {
        // A second request could cost nothing, but it would look like one.
        _ if shop.last == Some(Answer::Approval) => None,
        Price::Known(price) => Some(Button::new(BUY, say!("store-full-buy", price = price))),
        Price::Unknown(_) => Some(Button::new(ASK_AGAIN, say!("store-full-again"))),
        Price::Asked => None,
    };
    let restore = Button::new(RESTORE, say!("store-full-restore"));
    let buttons = first
        .into_iter()
        .chain([restore])
        .map(|button| button.enabled(shop.waits.is_none()))
        .collect();
    Row::new(
        PURCHASE,
        say!("store-full-title"),
        shell::note(tone, text, buttons),
    )
}

/// From a page that explains the free mode to the offer.
pub(super) fn show_offer(row: &str) -> Button {
    Button::new(Key::from(row).part(SHOW_OFFER), say!("store-show-offer"))
}

pub(super) fn shows_offer(key: &Key) -> bool {
    key.as_str().ends_with(SHOW_OFFER)
}

pub(super) fn pressed(key: &str) -> Option<Ask> {
    match key {
        START_TRIAL => Some(Ask::Trial),
        BUY => Some(Ask::Buy),
        RESTORE => Some(Ask::Restore),
        #[cfg(any(test, paddle))]
        ACTIVATE => Some(Ask::Restore),
        ASK_AGAIN => Some(Ask::Price),
        _ => None,
    }
}

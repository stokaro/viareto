//! How a place looks in the menu, the picker and the settings.

use viareto_core::choice::{self, Choice};
use viareto_core::ports::Place;
use viareto_core::settings::Settings;
use viareto_core::target::Browser;
use viareto_ui_model::{Badge, Icon, Symbol};

/// The name of a place that stays the same while the list changes.
pub fn key(place: &Place) -> String {
    match place {
        Place::Browser {
            browser,
            profile: Some(profile),
        } => format!("profile:{}:{}", browser.id.as_str(), profile.as_str()),
        Place::Browser { browser, .. } => format!("browser:{}", browser.id.as_str()),
        Place::Private { browser } => format!("private:{}", browser.id.as_str()),
        Place::App { app } => format!("app:{}", app.id.as_str()),
    }
}

/// The icon of the browser behind a place.
pub fn icon(place: &Place) -> Icon {
    match place {
        Place::Browser { browser, .. } | Place::Private { browser } => Icon::App {
            id: browser.id.as_str().to_owned(),
            path: browser.path.clone(),
        },
        Place::App { app } => Icon::App {
            id: app.id.as_str().to_owned(),
            path: Default::default(),
        },
    }
}

/// What tells a profile and a private window from the browser itself.
pub fn badge(place: &Place) -> Option<Badge> {
    match place {
        Place::Browser {
            browser,
            profile: Some(id),
        } => {
            let profile = browser.profile(id)?;
            if let Some(picture) = &profile.picture {
                return Some(Badge::Picture(Icon::File(picture.clone())));
            }
            let letters = choice::initials(profile);
            (!letters.is_empty()).then_some(Badge::Initials(letters))
        }
        Place::Private { .. } => Some(Badge::Picture(Icon::Symbol(Symbol::PrivateWindow))),
        Place::Browser { .. } | Place::App { .. } => None,
    }
}

/// The place that links without a rule go to. Before the user chose one, or
/// when the chosen one is gone, it is the first in the list, as the router
/// does it. A primary browser that is hidden from the list is still the
/// primary one.
pub fn primary(settings: &Settings, browsers: &[Browser]) -> Option<Choice> {
    settings
        .primary
        .as_ref()
        .and_then(|target| choice::find(&choice::all(settings, browsers), target).cloned())
        .or_else(|| choice::shown(settings, browsers).into_iter().next())
}

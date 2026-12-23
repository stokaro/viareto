//! Finds a browser, a profile or an app by what a person or another program
//! calls it.
//!
//! The name is compared with the places that links can go to anyway. It never
//! reaches the system, so nobody can start a program with it.

use std::fmt;

use crate::feature::Platform;
use crate::ports::{App, Catalog, Place};
use crate::route::{self, Destination, Resolved};
use crate::services::SERVICES;
use crate::settings::Settings;
use crate::target::{AppId, Browser, Target};

/// A place for links, by names or identities.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Named {
    pub app: String,
    pub profile: Option<String>,
    /// A private window, which has no profile.
    pub private: bool,
}

/// Why there is no such place. The names are kept as they came and are
/// shortened when they are shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotFound {
    UnknownApp(String),
    SeveralApps(String),
    UnknownProfile { browser: String, name: String },
    SeveralProfiles { browser: String, name: String },
    ProfilesUnknown { browser: String },
    CannotOpen { app: String, why: String },
}

/// A text of the sender in a message: one short line, without characters that
/// change how the rest is read.
pub(crate) fn shown(text: &str) -> String {
    const MOST: usize = 60;
    let is_plain = |one: &char| {
        !one.is_control()
            && !matches!(one, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let mut characters = text.chars().filter(is_plain);
    let mut short: String = characters.by_ref().take(MOST).collect();
    if characters.next().is_some() {
        short.push('…');
    }
    short
}

impl fmt::Display for NotFound {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NotFound::UnknownApp(name) => write!(
                formatter,
                "no installed browser or app that takes links is called \"{}\"",
                shown(name)
            ),
            NotFound::SeveralApps(name) => write!(
                formatter,
                "several browsers or apps are called \"{}\". Use the identity of one",
                shown(name)
            ),
            NotFound::UnknownProfile { browser, name } => {
                write!(formatter, "{browser} has no profile \"{}\"", shown(name))
            }
            NotFound::SeveralProfiles { browser, name } => write!(
                formatter,
                "{browser} has several profiles with the name \"{}\". Use the identity of one",
                shown(name)
            ),
            NotFound::ProfilesUnknown { browser } => {
                write!(formatter, "the profiles of {browser} cannot be read")
            }
            NotFound::CannotOpen { app, why } => {
                write!(formatter, "nothing opens in {app}: {why}")
            }
        }
    }
}

impl std::error::Error for NotFound {}

impl Named {
    /// Finds the place among the installed browsers and the apps that get
    /// links from Viareto.
    pub fn find(
        &self,
        settings: &Settings,
        catalog: &dyn Catalog,
        platform: Platform,
    ) -> Result<(Target, Place), NotFound> {
        let app = &self.app;
        let browsers = catalog.browsers().unwrap_or_default();
        let named = |browser: &Browser| (browser.id.clone(), browser.name.clone());
        let found = match pick(app, &browsers, named) {
            Found::One(browser) => match &self.profile {
                Some(profile) => Target::profile(browser.id.clone(), profile_of(browser, profile)?),
                None if self.private => Target::private(browser.id.clone()),
                None => Target::browser(browser.id.clone()),
            },
            Found::Several => return Err(NotFound::SeveralApps(app.clone())),
            Found::None => {
                let apps = apps(settings, catalog, platform);
                match pick(app, &apps, |app: &App| (app.id.clone(), app.name.clone())) {
                    Found::One(app) if self.private || self.profile.is_some() => {
                        return Err(NotFound::CannotOpen {
                            app: app.name.clone(),
                            why: "it is no browser and has neither profiles nor private windows"
                                .to_owned(),
                        });
                    }
                    Found::One(app) => Target::app(app.id.clone()),
                    Found::Several => return Err(NotFound::SeveralApps(app.clone())),
                    Found::None => return Err(NotFound::UnknownApp(app.clone())),
                }
            }
        };
        match route::resolve(&found, &browsers, |id| catalog.app(id)) {
            Ok(Resolved {
                destination: Destination::Place { place },
                ..
            }) => Ok((found, place)),
            Ok(_) => Err(NotFound::UnknownApp(app.clone())),
            Err(why) => Err(NotFound::CannotOpen {
                app: shown(app),
                why,
            }),
        }
    }
}

enum Found<'a, T> {
    One(&'a T),
    Several,
    None,
}

/// Finds something by its identity, or by its name when only one has it.
fn pick<'a, T>(wanted: &str, all: &'a [T], named: impl Fn(&T) -> (AppId, String)) -> Found<'a, T> {
    let id = AppId::new(wanted);
    if let Some(found) = all.iter().find(|one| named(one).0 == id) {
        return Found::One(found);
    }
    let wanted = wanted.to_lowercase();
    let mut called = all
        .iter()
        .filter(|one| named(one).1.to_lowercase() == wanted);
    match (called.next(), called.next()) {
        (Some(found), None) => Found::One(found),
        (Some(_), Some(_)) => Found::Several,
        (None, _) => Found::None,
    }
}

/// The identity of a profile that exists. One that nobody can check is
/// refused, because a browser makes a new profile for a name it does not know.
fn profile_of(browser: &Browser, wanted: &str) -> Result<String, NotFound> {
    if browser.profiles_unknown.is_some() {
        return Err(NotFound::ProfilesUnknown {
            browser: browser.name.clone(),
        });
    }
    let profiles = &browser.profiles;
    if let Some(profile) = profiles.iter().find(|one| one.id.as_str() == wanted) {
        return Ok(profile.id.as_str().to_owned());
    }
    let lower = wanted.to_lowercase();
    let mut called = profiles
        .iter()
        .filter(|one| one.name.to_lowercase() == lower);
    let (browser, name) = (browser.name.clone(), wanted.to_owned());
    match (called.next(), called.next()) {
        (Some(profile), None) => Ok(profile.id.as_str().to_owned()),
        (Some(_), Some(_)) => Err(NotFound::SeveralProfiles { browser, name }),
        (None, _) => Err(NotFound::UnknownProfile { browser, name }),
    }
}

/// The apps that get links from Viareto anyway: those of the
/// services, and those that the user has chosen in the settings.
fn apps(settings: &Settings, catalog: &dyn Catalog, platform: Platform) -> Vec<App> {
    let of_services = SERVICES
        .iter()
        .flat_map(|service| service.apps(platform, catalog));
    let chosen = settings.destinations().filter_map(|target| match target {
        Target::App(target) => catalog.app(&target.app),
        _ => None,
    });
    let mut apps: Vec<App> = Vec::new();
    for app in of_services.chain(chosen) {
        if !apps.iter().any(|known| known.id == app.id) {
            apps.push(app);
        }
    }
    apps
}

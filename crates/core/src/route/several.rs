//! Destinations that name several browsers. Which one gets a link is decided
//! when the link comes.

use std::fmt;

use serde::Serialize;

use super::{Destination, Resolved, Router, resolve};
use crate::choice::{self, Choice};
use crate::ports::{App, Availability, Place};
use crate::request::Source;
use crate::settings::Settings;
use crate::target::{AppId, Browser, Several, Target, Way};

/// Why one of several browsers gets a link.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum Picked {
    Running,
    LastUsed,
    /// The rest of the list is not on this computer.
    Only,
    /// The user is asked, about this many.
    Asked {
        count: usize,
    },
    /// None of them applied, and this is what the user wants then.
    Otherwise {
        because: String,
    },
}

/// The words that come after "because".
impl fmt::Display for Picked {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Picked::Running => formatter.write_str("it was running"),
            Picked::LastUsed => formatter.write_str("it was used last"),
            Picked::Only => formatter.write_str("no other of its list is on this computer"),
            Picked::Asked { count } => {
                write!(formatter, "{count} of its list are on this computer")
            }
            Picked::Otherwise { because } => formatter.write_str(because),
        }
    }
}

/// Where a link can go on this computer. A profile that is gone does not
/// count, because the list has others.
fn place_of(
    target: &Target,
    browsers: &[Browser],
    app: impl FnOnce(&AppId) -> Option<App>,
) -> Option<Place> {
    match target {
        Target::Browser(_) | Target::Private(_) | Target::App(_) => {}
        _ => return None,
    }
    match resolve(target, browsers, app) {
        Ok(Resolved {
            destination: Destination::Place { place },
            notice: None,
            ..
        }) => Some(place),
        _ => None,
    }
}

/// The browsers that count while the user has named none: the shown ones, in
/// the order of the user. A profile says nothing about which one is in use,
/// so the browser itself chooses it.
fn all_shown(settings: &Settings, browsers: &[Browser]) -> Vec<Place> {
    let mut places: Vec<Place> = Vec::new();
    for choice in choice::shown(settings, browsers) {
        let Place::Browser { browser, .. } = choice.place else {
            continue;
        };
        if !places.iter().any(|place| *place.app_id() == browser.id) {
            let profile = None;
            places.push(Place::Browser { browser, profile });
        }
    }
    places
}

/// What stands in when none of the list applies. Only a browser, an app or
/// the picker can do that.
fn stand_in(several: &Several) -> Option<Result<&Target, String>> {
    let target = several.otherwise.as_deref()?;
    Some(match target {
        Target::Browser(_) | Target::Private(_) | Target::App(_) | Target::Prompt => Ok(target),
        _ => Err(format!("{} cannot stand in for it", target.label())),
    })
}

/// Whether links can go to a destination of the settings, and what the user
/// has to know about it.
pub fn usable(
    target: &Target,
    browsers: &[Browser],
    app: impl Fn(&AppId) -> Option<App>,
) -> Result<Option<String>, String> {
    let Some((way, several)) = target.several() else {
        return resolve(target, browsers, app).map(|resolved| resolved.notice);
    };
    let mut among = several.among.iter();
    let is_there = |target| place_of(target, browsers, &app).is_some();
    if several.among.is_empty() {
        if way == Way::Shortlist {
            return Err("it has no browser".to_owned());
        }
    } else if !among.any(is_there) {
        return Err("none of its browsers is on this computer".to_owned());
    }
    let problem = match stand_in(several) {
        None => return Ok(None),
        Some(Err(why)) => why,
        Some(Ok(target)) => match resolve(target, browsers, app) {
            Ok(resolved) => return Ok(resolved.notice),
            Err(why) => format!("{} cannot be used: {why}", target.label()),
        },
    };
    let case = way.none();
    Ok(Some(format!("For the case that {case}: {problem}.")))
}

impl Router<'_> {
    /// Chooses among the browsers of a destination.
    pub(super) fn pick(
        &self,
        way: Way,
        several: &Several,
        browsers: &[Browser],
        source: Option<&Source>,
    ) -> Result<Resolved, String> {
        let app = |id: &AppId| self.ports.catalog.app(id);
        let mut places: Vec<Place> = match several.among.as_slice() {
            [] if way == Way::Shortlist => Vec::new(),
            [] => all_shown(self.settings, browsers),
            among => among
                .iter()
                .filter_map(|target| place_of(target, browsers, app))
                .collect(),
        };
        let found = if way == Way::Shortlist {
            if places.len() > 1 {
                return Ok(self.ask_among(places, browsers));
            }
            places.pop().map(|place| (place, Picked::Only)).ok_or(None)
        } else {
            // A link never goes back to the browser that sent it, and the user
            // may just have sent it away from there.
            places.retain(|place| !source.is_some_and(|source| super::is_source(place, source)));
            let ids: Vec<AppId> = places.iter().map(|place| place.app_id().clone()).collect();
            let session = self.ports.session;
            let (told, picked) = match way {
                Way::LastUsed => (session.last_used(&ids), Picked::LastUsed),
                _ => (session.running(&ids), Picked::Running),
            };
            match told {
                Availability::Unavailable(why) => Err(Some(why.to_string())),
                Availability::Available(told) => {
                    let place = match way {
                        // The system has the order.
                        Way::LastUsed => told
                            .iter()
                            .find_map(|id| places.iter().find(|place| place.app_id() == id)),
                        // The user has the order.
                        _ => places.iter().find(|place| told.contains(place.app_id())),
                    };
                    place.map(|place| (place.clone(), picked)).ok_or(None)
                }
            }
        };
        match found {
            Ok((place, picked)) => Ok(Resolved {
                picked: Some(picked),
                ..Resolved::plain(Destination::Place { place })
            }),
            Err(why) => self.pick_other(several, why.unwrap_or(way.none().to_owned()), browsers),
        }
    }

    fn ask_among(&self, places: Vec<Place>, browsers: &[Browser]) -> Resolved {
        let all = choice::all(self.settings, browsers);
        let listed = |place: Place| {
            let known = all.iter().find(|choice| choice.place == place);
            known.cloned().unwrap_or_else(|| Choice {
                name: place.name(),
                place,
                letter: None,
                shown: true,
            })
        };
        let among: Vec<Choice> = places.into_iter().map(listed).collect();
        let count = among.len();
        Resolved {
            picked: Some(Picked::Asked { count }),
            among,
            ..Resolved::plain(Destination::Prompt)
        }
    }

    /// The destination for the case that none of the list applies: the one
    /// that the user chose for it, or the primary browser.
    fn pick_other(
        &self,
        several: &Several,
        because: String,
        browsers: &[Browser],
    ) -> Result<Resolved, String> {
        let plain = |target: &Target| resolve(target, browsers, |id| self.ports.catalog.app(id));
        let resolved = match stand_in(several) {
            Some(Err(why)) => return Err(format!("{because}, and {why}")),
            Some(Ok(target)) => plain(target).map_err(|why| {
                let name = target.label();
                format!("{because}, and {name} cannot be used: {why}")
            })?,
            None => {
                let primary = self.settings.primary.as_ref();
                // The primary browser can be such a list itself.
                let primary = primary.filter(|primary| primary.several().is_none());
                match primary.and_then(|primary| plain(primary).ok()) {
                    Some(resolved) => resolved,
                    None => {
                        let nobody = Source::Unknown("it does not matter".to_owned());
                        let place = self.first_browser(browsers, &nobody, None);
                        Resolved::plain(Destination::Place {
                            place: place.ok_or("no browser is installed")?,
                        })
                    }
                }
            }
        };
        Ok(Resolved {
            picked: Some(Picked::Otherwise { because }),
            ..resolved
        })
    }
}

#[cfg(test)]
mod tests;

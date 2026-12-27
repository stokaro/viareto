//! How a place looks in the menu, the picker and the settings.

use viareto_core::browsers::is_router;
use viareto_core::choice::{self, Choice};
use viareto_core::ports::{App, Place};
use viareto_core::route::{Destination, resolve, unusable, usable};
use viareto_core::settings::Settings;
use viareto_core::target::{AppId, AppTarget, Browser, Extra, Target, Way};
use viareto_ui_model::{Badge, Choice as Offered, FileDialog, FileUse, Icon, Key, Symbol};

use super::several;
use crate::work::Seen;

/// The choice that opens the picker.
const PROMPT: &str = "prompt";
/// The choice for a destination that is set and not in the list.
const OTHER: &str = "other";

/// The choice that opens the panel for an app.
pub const CHOOSE_APP: &str = "choose-app";
/// The title of an alert after the user chose an app there.
pub const NOT_USABLE: &str = "This app cannot be used";

/// The name of a place that stays the same while the list changes.
pub fn key(place: &Place) -> String {
    match place {
        Place::Browser {
            browser,
            profile: Some(profile),
        } => format!("profile:{}:{}", browser.id.as_str(), profile.as_str()),
        Place::Browser { browser, .. } => format!("browser:{}", browser.id.as_str()),
        Place::Private { browser } => format!("private:{}", browser.id.as_str()),
        Place::App {
            app,
            workspace: Some(workspace),
        } => format!("workspace:{}:{}", app.id.as_str(), workspace.id),
        Place::App { app, .. } => format!("app:{}", app.id.as_str()),
    }
}

/// The icon of the browser behind a place.
pub fn icon(place: &Place) -> Icon {
    match place {
        Place::Browser { browser, .. } | Place::Private { browser } => Icon::App {
            id: browser.id.as_str().to_owned(),
            path: browser.path.clone(),
        },
        Place::App { app, .. } => Icon::App {
            id: app.id.as_str().to_owned(),
            path: app.path.clone(),
        },
    }
}

/// The icon of a browser or of an app that was looked for.
pub fn app_icon(id: &AppId, seen: &Seen) -> Icon {
    let mut browsers = seen.browsers.iter();
    let browser = browsers.find(|browser| browser.id == *id);
    let path = browser
        .map(|browser| &browser.path)
        .or_else(|| seen.app(id).map(|app| &app.path));
    match path {
        Some(path) => Icon::App {
            id: id.as_str().to_owned(),
            path: path.clone(),
        },
        None => Icon::Symbol(Symbol::App),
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
            if let Some(container) = &profile.container {
                return Some(Badge::Colored(letters, container.rgb()));
            }
            (!letters.is_empty()).then_some(Badge::Initials(letters))
        }
        Place::Private { .. } => Some(Badge::Picture(Icon::Symbol(Symbol::PrivateWindow))),
        Place::Browser { .. } | Place::App { .. } => None,
    }
}

/// The badge for the picker and the menu, where the user can leave out those
/// of the profiles.
pub fn chosen_badge(place: &Place, settings: &Settings) -> Option<Badge> {
    let is_profile = matches!(
        place,
        Place::Browser {
            profile: Some(_),
            ..
        }
    );
    badge(place).filter(|_| settings.picker.badges || !is_profile)
}

/// The place that links without a rule go to with this primary browser.
/// Before the user chose one, or when the chosen one is gone, it is the first
/// in the list, as the router does it. A primary browser that is hidden from
/// the list is still the primary one.
pub fn primary(
    settings: &Settings,
    target: Option<&Target>,
    browsers: &[Browser],
) -> Option<Choice> {
    target
        .and_then(|target| choice::find(&choice::all(settings, browsers), target).cloned())
        .or_else(|| choice::shown(settings, browsers).into_iter().next())
}

/// How a stored destination looks on this computer.
pub struct Stored {
    pub name: String,
    pub icon: Option<Icon>,
    pub badge: Option<Badge>,
    /// Where a link goes, if there is such a place.
    pub place: Option<Place>,
    /// Why a link goes elsewhere, as a sentence.
    pub problem: Option<String>,
}

pub fn stored(target: &Target, seen: &Seen) -> Stored {
    let mut stored = Stored {
        name: target.label(),
        icon: None,
        badge: None,
        place: None,
        problem: None,
    };
    match target {
        Target::Prompt => {
            stored.name = "Ask every time".to_owned();
            stored.icon = Some(Icon::Symbol(Symbol::Ask));
            return stored;
        }
        Target::Nothing => {
            stored.name = "Do not open".to_owned();
            stored.icon = Some(Icon::Symbol(Symbol::Nothing));
            return stored;
        }
        Target::Copy => {
            stored.name = "Copy the link".to_owned();
            stored.icon = Some(Icon::Symbol(Symbol::Copy));
            return stored;
        }
        Target::Absent => {
            stored.name = "No destination yet".to_owned();
            stored.icon = Some(Icon::Symbol(Symbol::App));
            stored.problem = Some(
                "The rule comes from another system. Choose where its links open on this one."
                    .to_owned(),
            );
            return stored;
        }
        Target::Automation(automation) => {
            stored.name = format!("the automation “{}”", short(&automation.run, 40));
            stored.icon = Some(Icon::Symbol(Symbol::Script));
            stored.problem = (!automation.confirmed).then(|| {
                "Viareto does not run it until you allow it in the editor of the rule.".to_owned()
            });
            return stored;
        }
        _ => {}
    }
    let looked = |id: &AppId| seen.apps.iter().find(|(app, _)| app == id);
    if let Some((way, _)) = target.several() {
        several::name(way).clone_into(&mut stored.name);
        stored.icon = Some(several::icon(way));
        let unseen = seen.fronts_unseen.as_ref();
        stored.problem = match unseen.filter(|_| way == Way::LastUsed) {
            Some(why) => Some(format!(
                "Nobody can tell which browser was used last, because {why}."
            )),
            None => usable(target, &seen.browsers, |id| looked(id)?.1.clone())
                .unwrap_or_else(|why| seen.problem.is_none().then(|| unusable(target, &why))),
        };
        return stored;
    }
    match resolve(target, &seen.browsers, |id| looked(id)?.1.clone()) {
        Ok(found) => {
            if let Destination::Place { place } = found.destination {
                stored.icon = Some(icon(&place));
                stored.badge = badge(&place);
                if found.notice.is_none() {
                    stored.name = place.name();
                }
                stored.place = Some(place);
            }
            stored.problem = found.notice;
        }
        Err(why) => {
            // Nobody has looked yet, or the list could not be read.
            let is_known = match target {
                Target::App(app) => looked(&app.app).is_some(),
                _ => seen.problem.is_none(),
            };
            stored.problem = is_known.then(|| unusable(target, &why));
        }
    }
    stored
}

/// The workspaces of this app, one place for each.
pub fn workspaces_of(app: &App) -> impl Iterator<Item = Choice> + '_ {
    app.workspaces.all().iter().map(|workspace| {
        let place = Place::App {
            app: app.clone(),
            workspace: Some(workspace.clone()),
        };
        Choice {
            name: place.name(),
            place,
            letter: None,
            shown: true,
        }
    })
}

/// The workspaces of every app of a service.
pub fn workspaces(seen: &Seen) -> impl Iterator<Item = Choice> + '_ {
    let apps = seen.services.iter().filter_map(|(_, apps)| apps.first());
    apps.flat_map(workspaces_of)
}

/// The choices for a destination, and the chosen one.
pub fn choices(
    list: &[Choice],
    target: Option<&Target>,
    seen: &Seen,
) -> (Vec<Offered>, Option<Key>) {
    let mut options = offered(list);
    options.push(Offered::new(PROMPT, "Ask every time").icon(Icon::Symbol(Symbol::Ask)));
    let chosen = target.map(|target| match target {
        Target::Prompt => PROMPT.into(),
        _ => chosen_of(list, target, seen, &mut options),
    });
    (options, chosen)
}

/// The choices for these places alone.
pub fn offered(list: &[Choice]) -> Vec<Offered> {
    let offer = |choice: &Choice| {
        let mut option =
            Offered::new(Key::new(key(&choice.place)), &choice.name).icon(icon(&choice.place));
        option.badge = badge(&choice.place);
        option
    };
    list.iter().map(offer).collect()
}

/// The choice for this target. One that is not in the list stays set until
/// the user chooses another one, so it gets a choice of its own.
fn chosen_of(list: &[Choice], target: &Target, seen: &Seen, options: &mut Vec<Offered>) -> Key {
    if let Some(choice) = choice::find(list, target) {
        return Key::new(key(&choice.place));
    }
    let stored = stored(target, seen);
    let is_missing =
        target.app_id().is_some() && stored.place.is_none() && stored.problem.is_some();
    let mut other = Offered::new(
        OTHER,
        if is_missing {
            format!("{} (not installed)", stored.name)
        } else {
            stored.name
        },
    );
    other.icon = stored.icon;
    other.badge = stored.badge;
    options.push(other);
    OTHER.into()
}

/// The destination behind a choice. `None` for the one that is set already.
pub fn chosen(list: &[Choice], chosen: &Key) -> Option<Target> {
    if chosen.as_str() == PROMPT {
        return Some(Target::Prompt);
    }
    list.iter()
        .find(|choice| key(&choice.place) == chosen.as_str())
        .map(|choice| choice.place.target())
}

/// The last choice of a list, for an app that is not in it.
pub fn another_app() -> Offered {
    Offered::new(CHOOSE_APP, "Another App…").icon(Icon::Symbol(Symbol::App))
}

/// The panel in which the user finds an app.
pub fn app_panel(key: &str, title: &str) -> FileDialog {
    FileDialog {
        key: key.into(),
        title: title.to_owned(),
        accept: "Choose".to_owned(),
        purpose: FileUse::App,
        kinds: Vec::new(),
    }
}

/// The destination for an app from the panel, or why it cannot be one.
pub fn target_for(app: App, seen: &Seen) -> Result<Target, String> {
    if is_router(&app.id) {
        return Err(format!(
            "{} is a link router, and the link would come back from there.",
            app.name
        ));
    }
    if seen.browsers.iter().any(|browser| browser.id == app.id) {
        return Ok(Target::browser(app.id));
    }
    Ok(Target::App(AppTarget {
        app: app.id,
        workspace: None,
        label: Some(app.name),
        extra: Extra::new(),
    }))
}

/// A link in at most this many letters. The end of a link often tells more
/// than its middle.
pub fn short_link(link: &str, most: usize) -> String {
    let length = link.chars().count();
    if length <= most {
        return link.to_owned();
    }
    let end = most / 3;
    let start: String = link.chars().take(most - end - 1).collect();
    let end: String = link.chars().skip(length - end).collect();
    format!("{start}…{end}")
}

/// A text from a file in one line of at most this many letters.
pub fn short(text: &str, most: usize) -> String {
    let mut line: String = text
        .chars()
        .take(most + 1)
        .map(|letter| if letter.is_control() { ' ' } else { letter })
        .collect();
    if line.chars().count() > most {
        line.pop();
        line.push('…');
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_link_keeps_both_ends() {
        let link = "https://a.example/one/two/three?page=42";
        assert_eq!(short_link(link, 39), link);
        assert_eq!(short_link(link, 30), "https://a.example/o…ee?page=42");
        assert_eq!(short_link("äöüäöüäöü", 6), "äöü…öü");
    }
}

//! The user's list of browsers, profiles and private windows.
//!
//! The settings keep the order, the letters and what is hidden. The machine
//! says what is installed. This module joins the two for the picker, the menu
//! and the settings.

use serde::Serialize;

use crate::ports::Place;
use crate::settings::Settings;
use crate::target::{Browser, Family, Profile, ProfilesUnknown, Target};

/// One line of the list.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    #[serde(flatten)]
    pub place: Place,
    pub name: String,
    pub letter: Option<char>,
    pub shown: bool,
}

/// Every destination on this machine that opens web links, in the user's
/// order. What the user has not placed yet follows in the system's order.
pub fn all(settings: &Settings, browsers: &[Browser]) -> Vec<Choice> {
    let mut found: Vec<(Place, bool)> = browsers.iter().flat_map(places).collect();
    let mut list = Vec::with_capacity(found.len());
    for entry in &settings.browsers {
        let Some(at) = found
            .iter()
            .position(|(place, _)| place.target().is_same(&entry.target))
        else {
            // Not installed now. The entry stays in the settings.
            continue;
        };
        let (place, _) = found.remove(at);
        list.push(Choice {
            name: place.name(),
            place,
            letter: entry.letter,
            shown: entry.shown,
        });
    }
    list.extend(found.into_iter().map(|(place, shown)| Choice {
        name: place.name(),
        place,
        letter: None,
        shown,
    }));
    list
}

/// The destinations the picker and the menu list.
pub fn shown(settings: &Settings, browsers: &[Browser]) -> Vec<Choice> {
    let mut list = all(settings, browsers);
    if list.iter().any(|choice| choice.shown) {
        list.retain(|choice| choice.shown);
    }
    // With everything hidden the list would be empty, and a link would have
    // nowhere to go. Then everything counts as shown.
    list
}

/// The destinations of one browser and whether each is shown until the user
/// decides: the browser itself, its profiles when it has several, and its
/// private window, which is hidden at first.
fn places(browser: &Browser) -> Vec<(Place, bool)> {
    let mut places = vec![(
        Place::Browser {
            browser: browser.clone(),
            profile: None,
        },
        browser.is_browser,
    )];
    if browser.capabilities.profiles && browser.profiles.len() > 1 {
        places.extend(browser.profiles.iter().map(|profile| {
            let place = Place::Browser {
                browser: browser.clone(),
                profile: Some(profile.id.clone()),
            };
            (place, true)
        }));
    }
    if browser.capabilities.private_window {
        places.push((
            Place::Private {
                browser: browser.clone(),
            },
            false,
        ));
    }
    places
}

/// Up to two letters that stand for a profile without a picture.
pub fn initials(profile: &Profile) -> String {
    let mut words = profile
        .name
        .split_whitespace()
        .filter_map(|word| word.chars().find(|c| c.is_alphanumeric()));
    let first = words.next();
    let last = words.next_back();
    first
        .into_iter()
        .chain(last)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Why a browser offers no profiles, for the settings.
pub fn why_no_profiles(browser: &Browser) -> Option<&'static str> {
    match browser.profiles_unknown {
        Some(ProfilesUnknown::NotPermitted) => {
            return Some("The system does not let Viareto read this browser's data.");
        }
        Some(ProfilesUnknown::Unreadable) => {
            return Some("This browser's list of profiles cannot be read.");
        }
        None if browser.capabilities.profiles => return None,
        None => {}
    }
    Some(match browser.family {
        Family::Safari => "Safari has no way to open a link in a chosen profile.",
        Family::Chromium | Family::Firefox => {
            "Viareto has not been verified with this browser's profiles."
        }
        Family::Other => "Viareto does not know how this browser keeps its profiles.",
    })
}

/// The position of a target in the user's list, for a message or a check
/// mark.
pub fn find<'a>(choices: &'a [Choice], target: &Target) -> Option<&'a Choice> {
    choices
        .iter()
        .find(|choice| choice.place.target().is_same(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Catalog as _;
    use crate::ports::fake::{FakeSystem, profile};
    use crate::settings::Shown;
    use crate::target::Extra;

    fn entry(target: Target, shown: bool, letter: Option<char>) -> Shown {
        Shown {
            target,
            shown,
            letter,
            extra: Extra::new(),
        }
    }

    fn names(choices: &[Choice]) -> Vec<&str> {
        choices.iter().map(|choice| choice.name.as_str()).collect()
    }

    #[test]
    fn everything_but_private_windows_is_shown_at_first() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let settings = Settings::default();
        assert_eq!(
            names(&shown(&settings, &browsers)),
            [
                "Firefox",
                "Chrome",
                "Chrome (Home)",
                "Chrome (Work)",
                "Safari"
            ]
        );
        assert_eq!(all(&settings, &browsers).len(), 7);
    }

    #[test]
    fn the_users_order_letters_and_hidden_entries_are_kept() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let settings = Settings {
            browsers: vec![
                entry(Target::browser("safari"), true, Some('s')),
                entry(Target::browser("gone"), true, Some('g')),
                entry(Target::browser("chrome"), false, None),
                entry(Target::private("firefox"), true, None),
            ],
            ..Settings::default()
        };
        let list = shown(&settings, &browsers);
        assert_eq!(
            names(&list),
            [
                "Safari",
                "Firefox (private window)",
                "Firefox",
                "Chrome (Home)",
                "Chrome (Work)"
            ]
        );
        assert_eq!(list[0].letter, Some('s'));
        assert!(find(&list, &Target::profile("chrome", "Profile 1")).is_some());
        assert!(find(&list, &Target::browser("chrome")).is_none());
    }

    #[test]
    fn a_list_with_everything_hidden_still_has_somewhere_to_go() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers.truncate(1);
        let settings = Settings {
            browsers: vec![entry(Target::browser("firefox"), false, None)],
            ..Settings::default()
        };
        assert_eq!(
            names(&shown(&settings, &browsers)),
            ["Firefox", "Firefox (private window)"]
        );
        assert!(shown(&settings, &[]).is_empty());
    }

    #[test]
    fn an_app_that_is_no_browser_is_listed_and_hidden() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers[2].is_browser = false;
        let settings = Settings::default();
        assert!(!names(&shown(&settings, &browsers)).contains(&"Safari"));
        assert!(names(&all(&settings, &browsers)).contains(&"Safari"));
    }

    #[test]
    fn a_single_profile_is_the_browser_itself() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers.retain(|browser| browser.name == "Chrome");
        browsers[0].profiles.truncate(1);
        assert_eq!(names(&shown(&Settings::default(), &browsers)), ["Chrome"]);
    }

    #[test]
    fn initials_come_from_the_first_and_the_last_word() {
        for (name, expected) in [
            ("Work", "W"),
            ("ada lovelace", "AL"),
            ("One of many", "OM"),
            ("(9) lives", "9L"),
            ("ß", "SS"),
            ("  ", ""),
        ] {
            assert_eq!(initials(&profile("x", name)), expected);
        }
    }

    #[test]
    fn a_browser_without_profiles_says_why() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        assert_eq!(why_no_profiles(&browsers[1]), None);
        assert!(why_no_profiles(&browsers[2]).unwrap().contains("Safari"));
    }
}

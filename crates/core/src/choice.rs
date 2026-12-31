//! The user's list of browsers, profiles and private windows.
//!
//! The settings keep the order, the letters and what is hidden. The machine
//! says what is installed. This module joins the two for the picker, the menu
//! and the settings, and it makes the user's changes to the list.

use std::fmt;
use std::path::Path;

use serde::Serialize;

use crate::browsers;
use crate::feature::Platform;
use crate::ports::Place;
use crate::settings::{Settings, Shown};
use crate::target::{Browser, Extra, Family, Launch, Profile, ProfilesUnknown, Target};
use crate::{say, word};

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
            // The entry stays in the settings, see `missing`.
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

/// The entries of the user's list that this machine has no destination for:
/// the browser or the profile is gone, or the settings come from another
/// computer.
pub fn missing<'a>(settings: &'a Settings, browsers: &[Browser]) -> Vec<&'a Target> {
    let found: Vec<Target> = browsers
        .iter()
        .flat_map(places)
        .map(|(place, _)| place.target())
        .collect();
    let listed = settings.browsers.iter().map(|entry| &entry.target);
    listed
        .filter(|target| !found.iter().any(|found| found.is_same(target)))
        .collect()
}

/// Takes the entries of [`missing`] out of the settings.
pub fn forget_missing(settings: &mut Settings, browsers: &[Browser]) {
    let gone: Vec<Target> = missing(settings, browsers).into_iter().cloned().collect();
    settings
        .browsers
        .retain(|entry| !gone.contains(&entry.target));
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

/// The destinations that have every typed word in their name. Those where the
/// words begin a word of the name come first, so "s" finds Safari before
/// Microsoft Edge. Otherwise the order stays.
pub fn matching(choices: &[Choice], text: &str) -> Vec<Choice> {
    let text = text.to_lowercase();
    let wanted: Vec<&str> = text.split_whitespace().collect();
    let mut found: Vec<(bool, &Choice)> = Vec::new();
    for choice in choices {
        let name = choice.name.to_lowercase();
        let mut words = name.split(|c: char| !c.is_alphanumeric());
        if wanted.iter().all(|part| name.contains(part)) {
            let begins = |part: &&str| words.any(|word| word.starts_with(part));
            found.push((!wanted.iter().all(begins), choice));
        }
    }
    found.sort_by_key(|(is_inside, _)| *is_inside);
    found
        .into_iter()
        .map(|(_, choice)| choice.clone())
        .collect()
}

/// The destinations of one browser and whether each is shown until the user
/// decides: the browser itself, its profiles when it has several, the
/// containers of Firefox, and its private window, which is hidden at first.
fn places(browser: &Browser) -> Vec<(Place, bool)> {
    let mut places = vec![(
        Place::Browser {
            browser: browser.clone(),
            profile: None,
        },
        browser.is_browser,
    )];
    if browser.capabilities.profiles {
        let are_several = browser.has_several_profiles();
        let profiles = browser.profiles.iter();
        let profiles = profiles.filter(|it| are_several || it.container.is_some());
        places.extend(profiles.map(|profile| {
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

/// Up to two letters that stand for a profile without a picture. A container
/// has a color too, so its own name is enough.
pub fn initials(profile: &Profile) -> String {
    let container = profile.container.as_ref();
    let name = container.map_or(&profile.name, |container| &container.name);
    let mut words = name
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

/// Keep the reason separate from the names so Settings can explain it
/// once, even with multiple editions of the same browser installed.
#[derive(Clone, Copy, Eq, PartialEq)]
enum ProfileProblem {
    Unknown(ProfilesUnknown),
    NoMenu,
    NoArguments,
    Untested,
    Unsupported,
}

impl ProfileProblem {
    fn of(browser: &Browser) -> Option<Self> {
        if let Some(reason) = browser.profiles_unknown {
            return Some(Self::Unknown(reason));
        }
        if browser.capabilities.profiles {
            return None;
        }
        Some(match browser.family {
            Family::Safari => Self::NoMenu,
            Family::Chromium | Family::Firefox if !browser.capabilities.arguments => {
                Self::NoArguments
            }
            Family::Chromium | Family::Firefox => Self::Untested,
            Family::Other => Self::Unsupported,
        })
    }

    fn explain(self, name: &str) -> String {
        match self {
            Self::Unknown(ProfilesUnknown::NotPermitted) => {
                say!("profiles-not-permitted", name = name)
            }
            Self::Unknown(ProfilesUnknown::NotChosen) => say!("profiles-not-chosen", name = name),
            Self::Unknown(ProfilesUnknown::Unreadable) => say!("profiles-unreadable", name = name),
            Self::Unknown(ProfilesUnknown::MenuUnused) => say!("profiles-menu-unused", name = name),
            Self::Unknown(ProfilesUnknown::MenuNotPermitted) => {
                say!("profiles-menu-forbidden", name = name)
            }
            Self::Unknown(ProfilesUnknown::MenuNotSeen) => {
                say!("profiles-menu-not-seen", name = name)
            }
            Self::NoMenu => say!("profiles-no-menu", name = name),
            Self::NoArguments => say!("profiles-no-arguments", name = name),
            Self::Untested => say!("profiles-untested", name = name),
            Self::Unsupported => say!("profiles-unknown", name = name),
        }
    }
}

/// One explanation for the browser list on the command line.
pub fn why_no_profiles(browser: &Browser) -> Option<String> {
    Some(ProfileProblem::of(browser)?.explain(&browser.name))
}

/// Browser names for the permission notice and Diagnostics. Files & Folders
/// on macOS shows a single switch for editions sharing a data folder, such
/// as Firefox and Firefox Developer Edition. Never display the path.
pub fn denied_profile_names(browsers: &[Browser], platform: Platform) -> Option<String> {
    let mut folders = Vec::new();
    let mut names = Vec::new();
    for browser in browsers.iter().filter(|browser| {
        browser.is_browser
            && browser.capabilities.profiles
            && browser.profiles_unknown == Some(ProfilesUnknown::NotPermitted)
    }) {
        if platform == Platform::Macos
            && let Some(data) = &browser.data
        {
            if folders.contains(&data) {
                continue;
            }
            folders.push(data);
        }
        if !names.contains(&browser.name.as_str()) {
            names.push(browser.name.as_str());
        }
    }
    (!names.is_empty()).then(|| names.join(word!("list-comma")))
}

/// The folders that the user can choose in this edition to get the profiles
/// into the list, each with the names of its browsers. Editions of one browser
/// can share a folder.
pub fn folders_to_choose(browsers: &[Browser]) -> Vec<(String, &Path)> {
    let mut folders: Vec<(String, &Path)> = Vec::new();
    for browser in browsers.iter().filter(|browser| {
        browser.is_browser
            && browser.capabilities.profiles
            && browser.profiles_unknown == Some(ProfilesUnknown::NotChosen)
    }) {
        let Some(data) = browser.data.as_deref() else {
            continue;
        };
        match folders.iter_mut().find(|(_, folder)| *folder == data) {
            Some((names, _)) => {
                names.push_str(word!("list-comma"));
                names.push_str(&browser.name);
            }
            None => folders.push((browser.name.clone(), data)),
        }
    }
    folders
}

/// The browsers whose profiles this edition can use only with the script of the
/// user, see [`LaunchScript`](crate::ports::LaunchScript).
pub fn needs_script(browser: &Browser, platform: Platform) -> bool {
    let known = browsers::known(&browser.id, &browser.path, platform);
    browser.is_browser
        && !browser.capabilities.profiles
        && !browser.capabilities.arguments
        && browsers::capabilities(known, platform).profiles
}

/// One line per reason, in order of first appearance in the list.
pub fn profile_notes<'a>(browsers: impl Iterator<Item = &'a Browser>) -> String {
    let mut groups: Vec<(ProfileProblem, Vec<&str>)> = Vec::new();
    for browser in browsers {
        let Some(reason) = ProfileProblem::of(browser) else {
            continue;
        };
        if let Some((_, names)) = groups.iter_mut().find(|(kind, _)| *kind == reason) {
            if !names.contains(&browser.name.as_str()) {
                names.push(&browser.name);
            }
        } else {
            groups.push((reason, vec![&browser.name]));
        }
    }
    groups
        .into_iter()
        .map(|(reason, names)| reason.explain(&names.join(word!("list-comma"))))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Writes the list into the settings the way the user sees it, so that a
/// change of one entry leaves the others where they are.
fn settle(settings: &mut Settings, browsers: &[Browser]) {
    for choice in all(settings, browsers) {
        let target = choice.place.target();
        if !settings
            .browsers
            .iter()
            .any(|entry| entry.target.is_same(&target))
        {
            settings.browsers.push(Shown {
                target,
                shown: choice.shown,
                letter: None,
                launch: Launch::default(),
                extra: Extra::new(),
            });
        }
    }
}

fn entry<'a>(settings: &'a mut Settings, target: &Target) -> Option<&'a mut Shown> {
    settings
        .browsers
        .iter_mut()
        .find(|entry| entry.target.is_same(target))
}

/// Shows a destination in the picker and the menu, or hides it.
pub fn set_shown(settings: &mut Settings, browsers: &[Browser], target: &Target, shown: bool) {
    settle(settings, browsers);
    if let Some(entry) = entry(settings, target) {
        entry.shown = shown;
    }
}

/// Sets the visibility of the entire list in a working copy of the
/// settings. Keep the saved order, shortcuts and launch arguments. Like
/// [`set_shown`], this leaves [`shown`]'s empty-list fallback in force.
pub fn show_only(settings: &mut Settings, browsers: &[Browser], targets: &[Target]) {
    settle(settings, browsers);
    for entry in &mut settings.browsers {
        entry.shown = targets.iter().any(|target| entry.target.is_same(target));
    }
}

/// Puts a destination before another one, or at the end.
pub fn move_before(
    settings: &mut Settings,
    browsers: &[Browser],
    target: &Target,
    before: Option<&Target>,
) {
    settle(settings, browsers);
    let position = |list: &[Shown], target: &Target| {
        list.iter()
            .position(|candidate| candidate.target.is_same(target))
    };
    if before.is_some_and(|before| before.is_same(target)) {
        return;
    }
    let Some(from) = position(&settings.browsers, target) else {
        return;
    };
    let moved = settings.browsers.remove(from);
    let to = before
        .and_then(|before| position(&settings.browsers, before))
        .unwrap_or(settings.browsers.len());
    settings.browsers.insert(to, moved);
}

/// Why a letter cannot choose a destination in the picker.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LetterProblem {
    /// The digits belong to the positions, and other characters are not on
    /// every keyboard.
    NotALetter,
    Taken {
        letter: char,
        by: String,
    },
}

impl fmt::Display for LetterProblem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LetterProblem::NotALetter => formatter.write_str(word!("letter-only")),
            LetterProblem::Taken { letter, by } => formatter.write_str(&say!(
                "letter-in-use",
                letter = letter.to_uppercase().to_string(),
                by = by
            )),
        }
    }
}

/// Reads the letter that the user typed for a destination. `None` takes the
/// letter away.
pub fn read_letter(
    settings: &Settings,
    browsers: &[Browser],
    target: &Target,
    typed: &str,
) -> Result<Option<char>, LetterProblem> {
    let mut lower = typed.trim().chars().flat_map(char::to_lowercase);
    let letter = match (lower.next(), lower.next()) {
        (None, _) => return Ok(None),
        (Some(letter), None) if letter.is_alphabetic() => letter,
        _ => return Err(LetterProblem::NotALetter),
    };
    let other = all(settings, browsers).into_iter().find(|choice| {
        choice
            .letter
            .is_some_and(|taken| taken.to_lowercase().eq([letter]))
            && !choice.place.target().is_same(target)
    });
    match other {
        Some(other) => Err(LetterProblem::Taken {
            letter,
            by: other.name,
        }),
        None => Ok(Some(letter)),
    }
}

/// Gives a destination a letter from [`read_letter`]. A destination that is
/// not installed now loses the same letter, because the user cannot see it
/// there.
pub fn set_letter(
    settings: &mut Settings,
    browsers: &[Browser],
    target: &Target,
    letter: Option<char>,
) {
    settle(settings, browsers);
    if letter.is_some() {
        for entry in &mut settings.browsers {
            if entry.letter == letter {
                entry.letter = None;
            }
        }
    }
    if let Some(entry) = entry(settings, target) {
        entry.letter = letter;
    }
}

/// Sets the arguments that a browser gets with every link.
pub fn set_launch(settings: &mut Settings, browsers: &[Browser], target: &Target, launch: Launch) {
    settle(settings, browsers);
    if let Some(entry) = entry(settings, target) {
        entry.launch = launch;
    }
}

/// The position of a target in the user's list, for a message or a check
/// mark.
pub fn find<'a>(choices: &'a [Choice], target: &Target) -> Option<&'a Choice> {
    let same = |target: &Target| {
        let mut choices = choices.iter();
        choices.find(|choice| choice.place.target().is_same(target))
    };
    same(target).or_else(|| same(&from_elsewhere(choices, target)?))
}

/// The same destination with the identity that its browser has on this
/// computer, when it is stored with the one of another system.
fn from_elsewhere(choices: &[Choice], target: &Target) -> Option<Target> {
    let id = match target {
        Target::Browser(target) if target.profile.is_none() => &target.browser,
        Target::Private(target) => &target.app,
        _ => return None,
    };
    let browser = choices.iter().find_map(|choice| {
        let (Place::Browser { browser, .. } | Place::Private { browser }) = &choice.place else {
            return None;
        };
        browsers::find(std::slice::from_ref(browser), id).map(|(browser, _)| browser)
    })?;
    Some(match target {
        Target::Private(_) => Target::private(browser.id.as_str()),
        _ => Target::browser(browser.id.as_str()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::Catalog as _;
    use crate::ports::fake::{FakeSystem, container, profile};

    fn placed(target: Target, shown: bool, letter: Option<char>) -> Shown {
        Shown {
            target,
            shown,
            letter,
            launch: Launch::default(),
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
                placed(Target::browser("safari"), true, Some('s')),
                placed(Target::browser("gone"), true, Some('g')),
                placed(Target::browser("chrome"), false, None),
                placed(Target::private("firefox"), true, None),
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
        // What is not here keeps its place until the user lets go of it.
        assert_eq!(missing(&settings, &browsers), [&Target::browser("gone")]);
        let mut settings = settings;
        forget_missing(&mut settings, &browsers);
        assert_eq!(settings.browsers.len(), 3);
        assert_eq!(missing(&settings, &browsers), [] as [&Target; 0]);
        assert_eq!(shown(&settings, &browsers), list);
    }

    #[test]
    fn showing_specific_profiles_keeps_their_order_and_letters() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let work = Target::profile("chrome", "Profile 1");
        let mut settings = Settings {
            browsers: vec![placed(work.clone(), false, Some('w'))],
            ..Default::default()
        };
        show_only(
            &mut settings,
            &browsers,
            &[Target::browser("FIREFOX"), work],
        );
        let choices = shown(&settings, &browsers);
        assert_eq!(names(&choices), ["Chrome (Work)", "Firefox"]);
        assert_eq!(choices[0].letter, Some('w'));
        show_only(&mut settings, &browsers, &[Target::browser("chrome")]);
        assert_eq!(names(&shown(&settings, &browsers)), ["Chrome"]);
        assert_eq!(all(&settings, &browsers)[0].letter, Some('w'));
    }

    #[test]
    fn a_list_with_everything_hidden_still_has_somewhere_to_go() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers.truncate(1);
        let settings = Settings {
            browsers: vec![placed(Target::browser("firefox"), false, None)],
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
    fn a_change_of_one_entry_leaves_the_others_in_place() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let mut settings = Settings::default();
        set_shown(&mut settings, &browsers, &Target::browser("chrome"), false);
        assert_eq!(
            names(&shown(&settings, &browsers)),
            ["Firefox", "Chrome (Home)", "Chrome (Work)", "Safari"]
        );
        let private = Target::private("firefox");
        set_shown(&mut settings, &browsers, &private, true);
        move_before(&mut settings, &browsers, &private, None);
        move_before(
            &mut settings,
            &browsers,
            &Target::browser("safari"),
            Some(&Target::browser("firefox")),
        );
        assert_eq!(
            names(&shown(&settings, &browsers)),
            [
                "Safari",
                "Firefox",
                "Chrome (Home)",
                "Chrome (Work)",
                "Firefox (private window)"
            ]
        );
        // Neither of these is a move.
        let before = settings.clone();
        let safari = Target::browser("safari");
        move_before(&mut settings, &browsers, &safari, Some(&safari));
        move_before(&mut settings, &browsers, &Target::browser("gone"), None);
        assert_eq!(settings, before);
    }

    #[test]
    fn an_entry_that_is_not_installed_keeps_its_place() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let mut settings = Settings {
            browsers: vec![
                placed(Target::browser("gone"), true, None),
                placed(Target::browser("safari"), true, None),
            ],
            ..Settings::default()
        };
        let firefox = Target::browser("firefox");
        let safari = Target::browser("safari");
        move_before(&mut settings, &browsers, &firefox, Some(&safari));
        let targets: Vec<String> = settings.browsers[..3]
            .iter()
            .map(|entry| entry.target.label())
            .collect();
        assert_eq!(targets, ["gone", "firefox", "safari"]);
    }

    #[test]
    fn a_letter_belongs_to_one_destination() {
        let browsers = FakeSystem::with_browsers().browsers().unwrap();
        let mut settings = Settings {
            browsers: vec![placed(Target::browser("gone"), true, Some('f'))],
            ..Settings::default()
        };
        let firefox = Target::browser("firefox");
        let safari = Target::browser("safari");
        // The browser that is gone does not stand in the way.
        let letter = read_letter(&settings, &browsers, &firefox, " F").unwrap();
        assert_eq!(letter, Some('f'));
        set_letter(&mut settings, &browsers, &firefox, letter);
        assert_eq!(settings.browsers[0].letter, None);
        assert_eq!(read_letter(&settings, &browsers, &firefox, "f"), Ok(letter));

        let taken = read_letter(&settings, &browsers, &safari, "f").unwrap_err();
        assert_eq!(
            taken.to_string(),
            "The letter F already belongs to Firefox."
        );
        for typed in ["1", "ab", "-", "🦊"] {
            assert_eq!(
                read_letter(&settings, &browsers, &safari, typed),
                Err(LetterProblem::NotALetter),
                "{typed}"
            );
        }
        assert_eq!(
            read_letter(&settings, &browsers, &safari, "ž"),
            Ok(Some('ž'))
        );
        assert_eq!(read_letter(&settings, &browsers, &firefox, ""), Ok(None));
        set_letter(&mut settings, &browsers, &firefox, None);
        assert_eq!(read_letter(&settings, &browsers, &safari, "f"), Ok(letter));
    }

    #[test]
    fn a_part_of_the_name_finds_it() {
        let choice = |name: &str| Choice {
            place: Place::Private {
                browser: FakeSystem::with_browsers().browsers().unwrap().remove(0),
            },
            name: name.to_owned(),
            letter: None,
            shown: true,
        };
        let choices = [
            "Microsoft Edge",
            "Safari",
            "Chrome (Work)",
            "Chrome (Home)",
            "Mein Büro",
        ]
        .map(choice);
        let of = |text: &str| -> Vec<String> {
            let found = matching(&choices, text).into_iter();
            found.map(|choice| choice.name).collect()
        };
        // The beginning of a word goes before the middle of one.
        assert_eq!(of("s"), ["Safari", "Microsoft Edge"]);
        assert_eq!(of("work"), ["Chrome (Work)"]);
        // The words can come in any order.
        assert_eq!(of("ho chr"), ["Chrome (Home)"]);
        assert_eq!(of("BÜ"), ["Mein Büro"]);
        assert!(of("opera").is_empty());
        assert_eq!(of(" ").len(), choices.len());
    }

    #[test]
    fn a_single_profile_is_the_browser_itself() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers.retain(|browser| browser.name == "Chrome");
        browsers[0].profiles.truncate(1);
        assert_eq!(names(&shown(&Settings::default(), &browsers)), ["Chrome"]);
    }

    #[test]
    fn containers_are_beside_their_profile() {
        let mut browsers = FakeSystem::with_browsers().browsers().unwrap();
        browsers.truncate(1);
        browsers[0].profiles = vec![profile("a", "default"), container("a", 2, "Work", "orange")];
        let settings = Settings::default();
        let choices = shown(&settings, &browsers);
        assert_eq!(names(&choices), ["Firefox", "Firefox (Work)"]);
        assert_eq!(initials(&browsers[0].profiles[1]), "W");
        let (found, around) = choices[1].place.in_container().unwrap();
        assert_eq!((found.number, around), (2, choices[0].place.clone()));

        // With another profile each one has its own name.
        browsers[0].profiles.push(profile("b", "Other"));
        browsers[0].profiles[1].name = "default, Work".to_owned();
        let choices = shown(&settings, &browsers);
        let expected = [
            "Firefox",
            "Firefox (default)",
            "Firefox (default, Work)",
            "Firefox (Other)",
        ];
        assert_eq!(names(&choices), expected);
        assert_eq!(initials(&browsers[0].profiles[1]), "W");
        let (_, around) = choices[2].place.in_container().unwrap();
        assert_eq!(around, choices[1].place);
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

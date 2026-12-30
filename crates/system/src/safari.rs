//! Profiles and private windows of Safari, through its menu.
//!
//! Safari has no other way, see `docs/decisions/safari-profiles.md`. Its menu
//! entries and windows have identifiers that name the profile and are the same
//! in every language. Apple does not document them, so each step looks whether
//! it has worked, and a link is handed over only after the last one.

use std::thread;
use std::time::{Duration, Instant};

use percent_encoding::percent_decode_str;
use serde::{Deserialize, Serialize};
use viareto_core::ports::Place;
use viareto_core::target::{Browser, Capabilities, Family, Profile, ProfileId, ProfilesUnknown};
use viareto_core::{say, word};

/// A part of Safari: the program, a menu, a window or something in it.
pub trait Part: Sized + Clone {
    fn text(&self, attribute: &str) -> Option<String>;
    fn is(&self, attribute: &str) -> bool;
    fn parts(&self, attribute: &str) -> Vec<Self>;
    fn set(&self, attribute: &str, on: bool) -> bool;
    fn act(&self, action: &str) -> bool;
}

/// The identity of the profile that was there first, as Safari has it in its
/// own data. Its name changes with the language. The others have no identity
/// that a program can see without the permission for the whole disk, so
/// theirs is the name.
const FIRST: &str = "DefaultProfile";

/// What Viareto remembers, because the menu is only there while Safari runs.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Note {
    /// The names, the first profile first. Without any the user has set up no
    /// profiles, and `None` stands for a menu that nobody has seen.
    profiles: Option<Vec<String>>,
}

/// How long each step may take.
pub struct Limits {
    menu: Duration,
    window: Duration,
    front: Duration,
}

pub const LIMITS: Limits = Limits {
    menu: Duration::from_secs(10),
    window: Duration::from_secs(5),
    front: Duration::from_secs(3),
};

/// Where a link shall go.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Goal<'a> {
    Profile(&'a ProfileId),
    Private,
}

impl Goal<'_> {
    /// `None` for everything that opens without the menu.
    pub fn of(place: &Place) -> Option<Goal<'_>> {
        match place {
            Place::Browser {
                browser,
                profile: Some(profile),
            } if browser.family == Family::Safari => Some(Goal::Profile(profile)),
            Place::Private { browser } if browser.family == Family::Safari => Some(Goal::Private),
            _ => None,
        }
    }
}

/// Adds what the menu offers to the entry of Safari.
pub fn complete(browser: &mut Browser, note: Option<&Note>, is_allowed: impl FnOnce() -> bool) {
    let Some(note) = note else {
        browser.profiles_unknown = Some(ProfilesUnknown::MenuUnused);
        return;
    };
    let is_allowed = is_allowed();
    browser.capabilities = Capabilities {
        profiles: true,
        private_window: is_allowed,
        ..browser.capabilities
    };
    browser.profiles_unknown = match (is_allowed, &note.profiles) {
        (false, _) => Some(ProfilesUnknown::MenuNotPermitted),
        (true, None) => Some(ProfilesUnknown::MenuNotSeen),
        (true, Some(_)) => None,
    };
    let names = note.profiles.iter().flatten().enumerate();
    browser.profiles = names
        .map(|(at, name)| Profile {
            id: ProfileId::new(if at == 0 { FIRST } else { name }),
            name: name.clone(),
            picture: None,
            container: None,
        })
        .collect();
}

/// The entries of the menu File that open a window.
struct Menu<P> {
    private: Option<P>,
    /// The first profile first. Its name is empty while the user has set up no
    /// profiles.
    profiles: Vec<(String, P)>,
}

impl<P: Part> Menu<P> {
    fn of(app: &P) -> Option<Menu<P>> {
        let titles = app.parts("AXMenuBar").into_iter();
        let mut menus = titles
            .flat_map(|bar| bar.parts("AXChildren"))
            .flat_map(|title| title.parts("AXChildren"));
        let file = menus.find(|menu| identifier(menu) == "SafariFileMenu")?;
        let mut found = Menu {
            private: None,
            profiles: Vec::new(),
        };
        for entry in file.parts("AXChildren") {
            let name = identifier(&entry);
            if name == "NewPrivateWindow" {
                found.private = Some(entry);
            } else if let Some((name, is_first)) = window_entry(&name) {
                let at = if is_first { 0 } else { found.profiles.len() };
                found.profiles.insert(at, (name, entry));
            }
        }
        // While Safari starts, the menu is there before its entries.
        (!found.profiles.is_empty()).then_some(found)
    }

    fn names(&self) -> Vec<String> {
        let names = self.profiles.iter().map(|(name, _)| name.clone());
        // Without profiles there is one entry, for an ordinary window.
        names.filter(|_| self.profiles.len() > 1).collect()
    }
}

fn identifier(part: &impl Part) -> String {
    part.text("AXIdentifier").unwrap_or_default()
}

/// The profile of an entry such as `NewWork%20AWindow?isDefaultProfile=false`,
/// and whether it is the first one.
fn window_entry(identifier: &str) -> Option<(String, bool)> {
    let rest = identifier.strip_prefix("New")?;
    let (name, is_first) = rest.rsplit_once("Window?isDefaultProfile=")?;
    Some((decoded(name)?, is_first == "true"))
}

fn decoded(name: &str) -> Option<String> {
    let name = percent_decode_str(name).decode_utf8().ok()?;
    Some(name.into_owned())
}

/// The windows with pages, the one in front first.
fn windows<P: Part>(app: &P) -> Vec<(String, P)> {
    let windows = app.parts("AXWindows").into_iter();
    windows
        .filter_map(|window| {
            let name = identifier(&window);
            let (_, identity) = name
                .starts_with("SafariWindow")
                .then_some(name.as_str())?
                .rsplit_once("UUID=")?;
            Some((identity.to_owned(), window))
        })
        .collect()
}

/// The profile that a window shows in its toolbar.
fn profile_of<P: Part>(window: &P) -> Option<String> {
    let button = button(window)?;
    let rest = button.strip_prefix("Profile=")?;
    // A name can have these signs in it too.
    decoded(rest.rsplit_once("&Icon=").map_or(rest, |(name, _)| name))
}

/// What the button for profiles and tab groups of a window says. A private
/// window has no such button, and neither has one without its toolbar.
fn button<P: Part>(window: &P) -> Option<String> {
    /// The button is in the toolbar, or in a group there.
    fn find<P: Part>(part: &P, depth: usize) -> Option<String> {
        if let Some(rest) = identifier(part).strip_prefix("TabGroupPickerButton?") {
            return Some(rest.to_owned());
        }
        let mut parts = part.parts("AXChildren").into_iter();
        (depth > 0).then(|| parts.find_map(|part| find(&part, depth - 1)))?
    }
    let parts = window.parts("AXChildren").into_iter();
    let mut bars = parts.filter(|part| part.text("AXRole").as_deref() == Some("AXToolbar"));
    bars.find_map(|bar| find(&bar, 2))
}

/// What the menu has now. `None` when it cannot be read.
pub fn look<P: Part>(app: &P) -> Option<Note> {
    Menu::of(app).map(|menu| Note {
        profiles: Some(menu.names()),
    })
}

/// Makes a window of the profile the main one of Safari, where links from
/// other apps go. `private` has the windows that Viareto has opened: Safari
/// does not say in every language alike which ones are private.
pub fn bring<P: Part>(
    app: &P,
    goal: Goal<'_>,
    is_new: bool,
    private: &mut Vec<String>,
    limits: &Limits,
) -> Result<(), String> {
    let menu = until(limits.menu, || Menu::of(app)).ok_or(word!("safari-read"))?;
    if is_new {
        // It opens a window by itself, which would come before a new one.
        until(limits.window, || (!windows(app).is_empty()).then_some(()));
    }
    let before = windows(app);
    private.retain(|identity| before.iter().any(|(one, _)| one == identity));
    let (name, entry) = match goal {
        Goal::Private => (None, menu.private.as_ref()),
        Goal::Profile(id) => {
            let names = menu.names();
            let is_wanted = |at: usize, name: &str| match id.as_str() {
                FIRST => at == 0,
                id => at > 0 && name == id,
            };
            let at = (0..names.len()).find(|at| is_wanted(*at, &names[*at]));
            let at = at.ok_or(word!("safari-missing"))?;
            (Some(names[at].clone()), Some(&menu.profiles[at].1))
        }
    };
    let is_wanted = |(identity, window): &&(String, P)| match &name {
        Some(name) => profile_of(window).as_ref() == Some(name),
        None => private.contains(identity),
    };
    let (open, minimized): (Vec<_>, Vec<_>) = before
        .iter()
        .filter(is_wanted)
        .partition(|(_, window)| !window.is("AXMinimized"));
    let window = if let Some((_, window)) = open.into_iter().chain(minimized).next() {
        window.clone()
    } else {
        let entry = entry.ok_or(word!("safari-no-private"))?;
        if !entry.act("AXPress") {
            return Err(say!("safari-no-answer"));
        }
        let is_other = |(identity, _): &(String, P)| before.iter().all(|(one, _)| one != identity);
        let (identity, window) = until(limits.window, || windows(app).into_iter().find(is_other))
            .ok_or(word!("safari-no-window"))?;
        match (&name, profile_of(&window)) {
            (None, None) => private.push(identity),
            (Some(name), Some(shown)) if shown != *name => {
                return Err(say!("safari-wrong-profile"));
            }
            (None, Some(_)) => return Err(say!("safari-not-private")),
            (Some(_), _) => {}
        }
        window
    };
    if window.is("AXMinimized") {
        window.set("AXMinimized", false);
    }
    window.set("AXMain", true);
    window.act("AXRaise");
    until(limits.front, || window.is("AXMain").then_some(()))
        .ok_or_else(|| say!("safari-not-front"))
}

/// Makes an ordinary window the main one when a private window is, which
/// Viareto has opened for an earlier link. Otherwise the next ordinary link
/// would open there. When it does not work, Safari decides as always.
pub fn leave_private<P: Part>(app: &P, private: &[String], limits: &Limits) {
    let before = windows(app);
    let is_private = |identity: &String| private.contains(identity);
    let mut main = before.iter().filter(|(_, window)| window.is("AXMain"));
    if !main.any(|(identity, _)| is_private(identity)) {
        return;
    }
    // Every ordinary window has this button, also without profiles.
    let mut ordinary = before
        .iter()
        .filter(|(identity, window)| !is_private(identity) && !window.is("AXMinimized"));
    if let Some((_, window)) = ordinary.find(|(_, window)| button(window).is_some()) {
        window.set("AXMain", true);
        window.act("AXRaise");
        until(limits.front, || window.is("AXMain").then_some(()));
        return;
    }
    let Some(menu) = Menu::of(app) else { return };
    if menu.profiles[0].1.act("AXPress") {
        until(limits.window, || {
            let windows = windows(app);
            let mut main = windows.iter().filter(|(_, window)| window.is("AXMain"));
            main.any(|(identity, _)| !is_private(identity))
                .then_some(())
        });
    }
}

/// Asks again and again until there is an answer.
pub fn until<T>(limit: Duration, look: impl Fn() -> Option<T>) -> Option<T> {
    const PAUSE: Duration = Duration::from_millis(20);
    let end = Instant::now() + limit;
    loop {
        if let Some(found) = look() {
            return Some(found);
        }
        if Instant::now() >= end {
            return None;
        }
        thread::sleep(PAUSE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    use viareto_core::ports::fake::browser;

    /// The identifiers of Safari 27.2 on macOS 15, 26 and 27.
    const PERSONAL: &str = "NewPersonalWindow?isDefaultProfile=true";
    const WORK: &str = "NewWork%20%C3%84/%C3%9F?Window?isDefaultProfile=false";
    const PRIVATE: &str = "NewPrivateWindow";
    const NAME: &str = "Work Ä/ß?";

    #[derive(Clone, Default)]
    struct Shown {
        identity: String,
        /// The identifier of the button for the profile.
        button: Option<&'static str>,
        main: bool,
        minimized: bool,
    }

    #[derive(Default)]
    struct Safari {
        entries: Vec<&'static str>,
        /// The one in front first.
        windows: RefCell<Vec<Shown>>,
        pressed: RefCell<Vec<&'static str>>,
        is_deaf: Cell<bool>,
        opens_nothing: Cell<bool>,
        opens_another: Cell<bool>,
        stays_behind: Cell<bool>,
    }

    #[derive(Clone)]
    enum Node {
        App,
        Bar,
        Title,
        File,
        Entry(usize),
        Window(String),
        Toolbar(String),
        Group(String),
        Button(&'static str),
    }

    #[derive(Clone)]
    struct Fake(Rc<Safari>, Node);

    impl Fake {
        fn new(entries: &[&'static str], windows: &[(&str, &'static str)]) -> Fake {
            let windows = windows.iter().map(|(identity, button)| Shown {
                identity: (*identity).to_owned(),
                button: (!button.is_empty()).then_some(*button),
                ..Shown::default()
            });
            let safari = Safari {
                entries: entries.to_vec(),
                windows: RefCell::new(windows.collect()),
                ..Safari::default()
            };
            Fake(Rc::new(safari), Node::App)
        }

        fn part(&self, node: Node) -> Fake {
            Fake(Rc::clone(&self.0), node)
        }

        fn shown<T>(&self, identity: &str, look: impl FnOnce(&mut Shown) -> T) -> T {
            let mut windows = self.0.windows.borrow_mut();
            let window = windows.iter_mut().find(|one| one.identity == identity);
            look(window.expect("the window is there"))
        }

        fn main(&self) -> Option<String> {
            let windows = self.0.windows.borrow();
            let main = windows.iter().find(|window| window.main);
            main.map(|window| window.identity.clone())
        }

        fn bring(&self, goal: Goal<'_>, private: &mut Vec<String>) -> Result<(), String> {
            const SHORT: Limits = Limits {
                menu: Duration::ZERO,
                window: Duration::ZERO,
                front: Duration::ZERO,
            };
            bring(self, goal, false, private, &SHORT)
        }
    }

    const PERSONAL_BUTTON: &str = "TabGroupPickerButton?Profile=Personal&Icon=person.fill";
    const WORK_BUTTON: &str =
        "TabGroupPickerButton?Profile=Work%20%C3%84/%C3%9F?&Icon=person.lanyardcard.fill";

    impl Part for Fake {
        fn text(&self, attribute: &str) -> Option<String> {
            Some(match (attribute, &self.1) {
                ("AXRole", Node::Toolbar(_)) => "AXToolbar".to_owned(),
                ("AXIdentifier", Node::File) => "SafariFileMenu".to_owned(),
                ("AXIdentifier", Node::Entry(at)) => self.0.entries[*at].to_owned(),
                ("AXIdentifier", Node::Button(name)) => (*name).to_owned(),
                ("AXIdentifier", Node::Window(identity)) => {
                    format!("SafariWindow?IsSecure=true&UUID={identity}")
                }
                _ => return None,
            })
        }

        fn is(&self, attribute: &str) -> bool {
            let Node::Window(identity) = &self.1 else {
                return false;
            };
            self.shown(identity, |window| match attribute {
                "AXMain" => window.main,
                "AXMinimized" => window.minimized,
                _ => false,
            })
        }

        fn parts(&self, attribute: &str) -> Vec<Fake> {
            let nodes = match (attribute, &self.1) {
                ("AXMenuBar", Node::App) => vec![Node::Bar],
                ("AXWindows", Node::App) => {
                    let windows = self.0.windows.borrow();
                    let names = windows.iter().map(|window| window.identity.clone());
                    names.map(Node::Window).collect()
                }
                ("AXChildren", Node::Bar) => vec![Node::Title],
                ("AXChildren", Node::Title) => vec![Node::File],
                ("AXChildren", Node::File) => (0..self.0.entries.len()).map(Node::Entry).collect(),
                ("AXChildren", Node::Window(one)) => vec![Node::Toolbar(one.clone())],
                ("AXChildren", Node::Toolbar(one)) => vec![Node::Group(one.clone())],
                ("AXChildren", Node::Group(one)) => {
                    let button = self.shown(one, |window| window.button);
                    button.map(Node::Button).into_iter().collect()
                }
                _ => Vec::new(),
            };
            nodes.into_iter().map(|node| self.part(node)).collect()
        }

        fn set(&self, attribute: &str, on: bool) -> bool {
            let Node::Window(identity) = &self.1 else {
                return false;
            };
            match attribute {
                "AXMain" if !self.0.stays_behind.get() => {
                    for window in self.0.windows.borrow_mut().iter_mut() {
                        window.main = on && window.identity == *identity;
                    }
                }
                "AXMinimized" => self.shown(identity, |window| window.minimized = on),
                _ => return false,
            }
            true
        }

        fn act(&self, action: &str) -> bool {
            if let (Node::Entry(at), "AXPress") = (&self.1, action) {
                if self.0.is_deaf.get() {
                    return false;
                }
                let entry = self.0.entries[*at];
                self.0.pressed.borrow_mut().push(entry);
                let button = match entry {
                    _ if self.0.opens_another.get() => Some(PERSONAL_BUTTON),
                    PRIVATE => None,
                    WORK => Some(WORK_BUTTON),
                    _ => Some(PERSONAL_BUTTON),
                };
                if !self.0.opens_nothing.get() {
                    let mut windows = self.0.windows.borrow_mut();
                    let identity = format!("new-{}", windows.len());
                    let main = !self.0.stays_behind.get();
                    if main {
                        windows.iter_mut().for_each(|window| window.main = false);
                    }
                    let window = Shown {
                        identity,
                        button,
                        main,
                        minimized: false,
                    };
                    windows.insert(0, window);
                }
            }
            true
        }
    }

    fn work() -> ProfileId {
        ProfileId::new(NAME)
    }

    #[test]
    fn the_menu_has_the_names_in_every_language() {
        for (first, name) in [
            (PERSONAL, "Personal"),
            (
                "New%E5%80%8B%E4%BA%BA%E7%94%A8Window?isDefaultProfile=true",
                "個人用",
            ),
        ] {
            // The first profile is not always the first entry.
            let safari = Fake::new(&["NewTab", WORK, first, PRIVATE, "OpenFile"], &[]);
            let seen = look(&safari).unwrap();
            let names = [name, NAME].map(str::to_owned).to_vec();
            assert_eq!(seen.profiles, Some(names));
        }
        // The user has set up no profiles.
        let plain = Fake::new(&["NewWindow?isDefaultProfile=true", PRIVATE], &[]);
        assert_eq!(look(&plain).unwrap().profiles, Some(Vec::new()));
        // Safari starts, or a new version has other names.
        assert_eq!(look(&Fake::new(&["NewTab"], &[])), None);
    }

    #[test]
    fn only_a_profile_and_a_private_window_need_the_menu() {
        let safari = browser("com.apple.Safari", "Safari", Family::Safari);
        let chrome = browser("com.google.Chrome", "Chrome", Family::Chromium);
        let place = |browser: &Browser, profile: Option<ProfileId>| Place::Browser {
            browser: browser.clone(),
            profile,
        };
        let work = work();
        assert_eq!(
            Goal::of(&place(&safari, Some(work.clone()))),
            Some(Goal::Profile(&work))
        );
        assert_eq!(Goal::of(&place(&safari, None)), None);
        assert_eq!(Goal::of(&place(&chrome, Some(work.clone()))), None);
        let private = |browser: Browser| Place::Private { browser };
        assert_eq!(Goal::of(&private(safari)), Some(Goal::Private));
        assert_eq!(Goal::of(&private(chrome)), None);
    }

    #[test]
    fn a_window_of_the_profile_that_is_there_is_taken() {
        let windows = [("p", PERSONAL_BUTTON), ("w", WORK_BUTTON), ("x", "")];
        let safari = Fake::new(&[PERSONAL, WORK, PRIVATE], &windows);
        safari
            .bring(Goal::Profile(&work()), &mut Vec::new())
            .unwrap();
        assert_eq!(safari.main().as_deref(), Some("w"));
        let first = ProfileId::new(FIRST);
        safari
            .bring(Goal::Profile(&first), &mut Vec::new())
            .unwrap();
        assert_eq!(safari.main().as_deref(), Some("p"));
        assert!(safari.0.pressed.borrow().is_empty());
        // One that is minimized comes back when there is no other one.
        safari.shown("w", |window| window.minimized = true);
        safari
            .bring(Goal::Profile(&work()), &mut Vec::new())
            .unwrap();
        assert_eq!(safari.main().as_deref(), Some("w"));
        assert!(!safari.shown("w", |window| window.minimized));
    }

    #[test]
    fn a_window_is_opened_when_there_is_none() {
        let safari = Fake::new(&[PERSONAL, WORK, PRIVATE], &[("p", PERSONAL_BUTTON)]);
        safari
            .bring(Goal::Profile(&work()), &mut Vec::new())
            .unwrap();
        assert_eq!(*safari.0.pressed.borrow(), [WORK]);
        assert_eq!(safari.main().as_deref(), Some("new-1"));
    }

    #[test]
    fn a_private_link_goes_only_into_a_window_that_is_known_as_private() {
        // Nobody knows whether "x" is private, or has its toolbar hidden.
        let safari = Fake::new(&[PERSONAL, WORK, PRIVATE], &[("x", "")]);
        let mut private = Vec::new();
        safari.bring(Goal::Private, &mut private).unwrap();
        assert_eq!(*safari.0.pressed.borrow(), [PRIVATE]);
        assert_eq!(private, ["new-1"]);
        // The next one goes there too, until the user closes the window.
        safari.bring(Goal::Private, &mut private).unwrap();
        assert_eq!(safari.0.pressed.borrow().len(), 1);
        safari.0.windows.borrow_mut().remove(0);
        safari.bring(Goal::Private, &mut private).unwrap();
        assert_eq!(safari.0.pressed.borrow().len(), 2);
        assert_eq!(private.len(), 1);
    }

    #[test]
    fn an_ordinary_link_does_not_follow_a_private_one() {
        let windows = [("x", ""), ("w", WORK_BUTTON), ("p", PERSONAL_BUTTON)];
        let safari = Fake::new(&[PERSONAL, WORK, PRIVATE], &windows);
        let mut private = Vec::new();
        safari.bring(Goal::Private, &mut private).unwrap();
        assert_eq!(safari.main().as_deref(), Some("new-3"));
        leave_private(&safari, &private, &LIMITS);
        // Nobody knows what "x" is.
        assert_eq!(safari.main().as_deref(), Some("w"));
        // The user went to another window, and that one stays.
        safari
            .part(Node::Window("x".to_owned()))
            .set("AXMain", true);
        leave_private(&safari, &private, &LIMITS);
        assert_eq!(safari.main().as_deref(), Some("x"));
        // Without an ordinary window a new one opens.
        let alone = Fake::new(&["NewWindow?isDefaultProfile=true", PRIVATE], &[]);
        let mut private = Vec::new();
        alone.bring(Goal::Private, &mut private).unwrap();
        leave_private(&alone, &private, &LIMITS);
        assert_eq!(alone.0.pressed.borrow().len(), 2);
        assert_eq!(alone.main().as_deref(), Some("new-1"));
    }

    #[test]
    fn every_step_that_fails_is_noticed() {
        let fresh = || Fake::new(&[PERSONAL, WORK, PRIVATE], &[]);
        let work = work();
        let fails = |safari: &Fake, goal| safari.bring(goal, &mut Vec::new()).unwrap_err();
        let gone = ProfileId::new("Gone");
        assert!(fails(&fresh(), Goal::Profile(&gone)).contains("not in its menu"));
        // The name of the first profile is no identity.
        let name = ProfileId::new("Personal");
        assert!(fails(&fresh(), Goal::Profile(&name)).contains("not in its menu"));
        let changed = Fake::new(&["NewTab"], &[]);
        assert!(fails(&changed, Goal::Private).contains("cannot be read"));
        let safari = fresh();
        safari.0.is_deaf.set(true);
        assert!(fails(&safari, Goal::Private).contains("does not answer"));
        let safari = fresh();
        safari.0.opens_nothing.set(true);
        assert!(fails(&safari, Goal::Profile(&work)).contains("no window"));
        let safari = fresh();
        safari.0.opens_another.set(true);
        assert!(fails(&safari, Goal::Profile(&work)).contains("another profile"));
        assert!(fails(&safari, Goal::Private).contains("not private"));
        let safari = fresh();
        safari.0.stays_behind.set(true);
        assert!(fails(&safari, Goal::Profile(&work)).contains("front"));
    }

    #[test]
    fn the_entry_of_safari_says_what_is_missing() {
        let state = |note: Option<&Note>, is_allowed| {
            let mut safari = browser("com.apple.Safari", "Safari", Family::Safari);
            complete(&mut safari, note, || {
                assert!(note.is_some(), "the user has not enabled the Safari menu");
                is_allowed
            });
            let can = safari.capabilities;
            let names: Vec<String> = safari.profiles.iter().map(|one| one.name.clone()).collect();
            (
                safari.profiles_unknown,
                can.profiles,
                can.private_window,
                names,
            )
        };
        let unseen = Note::default();
        let seen = Note {
            profiles: Some(vec!["Personal".to_owned(), NAME.to_owned()]),
        };
        let names = vec!["Personal".to_owned(), NAME.to_owned()];
        use ProfilesUnknown::{MenuNotPermitted, MenuNotSeen, MenuUnused};
        for is_allowed in [false, true] {
            let nothing = (Some(MenuUnused), false, false, Vec::new());
            assert_eq!(state(None, is_allowed), nothing);
        }
        let refused = (Some(MenuNotPermitted), true, false, names.clone());
        assert_eq!(state(Some(&seen), false), refused);
        assert_eq!(
            state(Some(&unseen), true),
            (Some(MenuNotSeen), true, true, Vec::new())
        );
        assert_eq!(state(Some(&seen), true), (None, true, true, names));
        let text = serde_json::to_string(&seen).unwrap();
        assert_eq!(serde_json::from_str::<Note>(&text).unwrap(), seen);
    }
}

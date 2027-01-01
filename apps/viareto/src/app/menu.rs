//! The menu of the menu bar or tray item, described from the settings and
//! from what the system has.

use viareto_core::PRODUCT_NAME;
use viareto_core::catalog::is_built;
use viareto_core::choice::Choice;
use viareto_core::feature::Platform;
use viareto_core::ports::Place;
use viareto_core::say;
use viareto_core::settings::{Settings, TrayIcon};
use viareto_core::target::{Target, Way};
use viareto_core::waiting::List;
use viareto_core::went::Trace;
use viareto_ui_model::{
    Command, Entry, Icon, Key, KeyName, Modifier, Shortcut, Submenu, Symbol, Tone, Tray,
};

use super::managed;
use super::modes::{self, Moment};
use super::registration::BECOME_DEFAULT;
use super::{place, several, went};
use crate::work::Seen;

pub const MESSAGES: &str = "messages";
pub const WAITING: &str = "waiting";
pub const OPEN_COPIED: &str = "open-copied";
pub const HISTORY: &str = "history";
pub const LOG: &str = "log";
pub const SETTINGS: &str = "settings";
pub const FEEDBACK: &str = "feedback";
pub const QUIT: &str = "quit";
/// The button that closes an alert.
pub const CLOSE: &str = "close";
const PRIMARY: &str = "primary";
const ASK: &str = "primary/prompt";
/// The primary browser, while it is one of several.
const SEVERAL: &str = "primary/several";
const START: &str = "start";

/// The modifier of the menu's shortcuts.
const fn command(platform: Platform) -> Modifier {
    match platform {
        Platform::Macos => Modifier::Command,
        Platform::Windows | Platform::Linux => Modifier::Control,
    }
}

/// As the entries of a menu are written.
fn title(way: Way) -> String {
    match way {
        Way::Running => say!("menu-running"),
        Way::LastUsed => say!("menu-last-used"),
        Way::Shortlist => say!("menu-shortlist"),
    }
}

/// What the user should know, beside what they chose. A hidden icon comes back
/// for a problem and for lost links. It does so for links that were put away,
/// too, until they are answered.
#[derive(Clone, Copy, Debug)]
pub struct News {
    pub messages: usize,
    /// The user has not read yet why something failed.
    pub has_problem: bool,
    /// Links wait that the user may not see.
    pub reminds: bool,
    /// Another app has taken links, and the user wants to know it.
    pub is_lost: bool,
}

pub fn describe(
    settings: &Settings,
    seen: &Seen,
    waiting: &List,
    trace: &Trace,
    news: News,
    moment: Moment<'_>,
    platform: Platform,
) -> Tray {
    let News {
        messages,
        has_problem,
        reminds,
        is_lost,
    } = news;
    let view = seen.choices(settings).view(settings);
    let settings = view.as_ref();
    let choices = seen.shown(settings);
    let now = moment.in_force(settings);
    let way = now.primary.and_then(Target::several);
    let way = way.map(|(way, _)| way);
    let primary = place::primary(settings, now.primary, &seen.browsers);
    let primary = primary.filter(|_| way.is_none());
    let asks = now.primary == Some(&Target::Prompt);
    let shortcut = |digit: char| Shortcut::new(&[command(platform)], KeyName::Character(digit));

    let mut entries: Vec<Entry> = Vec::new();
    if seen.standing.is_viareto() == Some(false) {
        entries.push(
            Command::new(BECOME_DEFAULT, say!("menu-become-default"))
                .icon(Icon::Symbol(Symbol::Warning))
                .tone(Tone::Warning)
                .into(),
        );
    }
    #[cfg(any(test, paddle))]
    entries.extend(super::updates::found(seen.updates.as_deref()).map(Entry::from));
    if messages > 0 {
        entries.push(
            Command::new(MESSAGES, say!("menu-messages", count = messages))
                .icon(Icon::Symbol(Symbol::Info))
                .into(),
        );
    }
    // A single question that the user has asked for is on the screen anyway.
    let shows_waiting = waiting.len() > 1 || reminds;
    if shows_waiting {
        entries.push(
            Command::new(WAITING, say!("menu-waiting", count = waiting.len()))
                .icon(Icon::Symbol(Symbol::Ask))
                .into(),
        );
    }
    if !entries.is_empty() {
        entries.push(Entry::Separator);
    }

    entries.push(Entry::Heading(say!("menu-open-links-in")));
    // The organization has chosen the browser, and the others can only start.
    let locked_by = settings
        .managed_by()
        .filter(|_| settings.is_locked("primary"));
    if let Some(by) = locked_by {
        entries.push(Entry::Heading(managed::sentence(by)));
    }
    let digits = ('1'..='9').map(Some).chain(std::iter::repeat(None));
    for (choice, digit) in choices.iter().zip(digits) {
        let checked = !asks
            && primary
                .as_ref()
                .is_some_and(|primary| primary.place == choice.place);
        let key = Key::from(PRIMARY).part(&place::key(&choice.place));
        let mut entry = Command::new(key, &choice.name)
            .icon(place::icon(&choice.place))
            .badge(place::chosen_badge(&choice.place, settings))
            .enabled(locked_by.is_none())
            .checked(checked);
        if seen.access.keys_unknown.is_none() {
            entry = entry.alternate(Modifier::Alt, say!("menu-start", browser = &choice.name));
        }
        entry.shortcut = digit.map(shortcut);
        entries.push(entry.into());
    }
    if let Some(problem) = seen.browser_problem() {
        entries.push(Entry::Heading(problem));
    }
    if let Some(way) = way {
        let entry = Command::new(SEVERAL, title(way)).icon(several::icon(way));
        entries.push(entry.checked(true).into());
    }
    entries.push(
        Command::new(ASK, say!("menu-ask"))
            .icon(Icon::Symbol(Symbol::Ask))
            .enabled(locked_by.is_none())
            .checked(asks)
            .shortcut(shortcut('0'))
            .into(),
    );
    entries.extend(modes::entries(settings, seen, &now, &choices, moment));
    // Nobody can tell that a key is held, or the entries are off, so their
    // second meaning needs a place of its own.
    if (seen.access.keys_unknown.is_some() || locked_by.is_some()) && !choices.is_empty() {
        let start = |choice: &Choice| {
            let key = Key::from(START).part(&place::key(&choice.place));
            Command::new(key, &choice.name)
                .icon(place::icon(&choice.place))
                .badge(place::chosen_badge(&choice.place, settings))
                .into()
        };
        entries.push(Entry::Submenu(Submenu {
            label: say!("menu-start-browser"),
            icon: None,
            enabled: true,
            entries: choices.iter().map(start).collect(),
        }));
    }

    entries.push(Entry::Separator);
    if is_built("clipboard.open", platform) {
        entries.push(
            Command::new(OPEN_COPIED, say!("menu-open-copied"))
                .shortcut(shortcut('v'))
                .into(),
        );
    }
    if is_built("routing.notices", platform) {
        entries.extend(went::recent(trace, settings, platform));
    }
    entries.push(Command::new(HISTORY, say!("menu-history")).into());
    entries.push(Command::new(LOG, say!("menu-log")).into());
    entries.push(
        Command::new(SETTINGS, say!("menu-settings"))
            .shortcut(shortcut(','))
            .into(),
    );
    entries.push(Command::new(FEEDBACK, say!("menu-feedback")).into());
    #[cfg(any(test, paddle))]
    entries.extend(super::updates::look(seen.updates.as_deref()).map(Entry::from));
    entries.push(Entry::Separator);
    entries.push(
        Command::new(QUIT, say!("menu-quit"))
            .shortcut(shortcut('q'))
            .into(),
    );

    let icon = match (settings.tray.icon, &primary) {
        (TrayIcon::PrimaryBrowser, _) if asks => Icon::Symbol(Symbol::Ask),
        (TrayIcon::PrimaryBrowser, Some(primary)) => place::icon(&primary.place),
        (TrayIcon::PrimaryBrowser, None) if let Some(way) = way => several::icon(way),
        (TrayIcon::PrimaryBrowser, None) | (TrayIcon::Outline, _) => {
            Icon::Viareto("tray-outline".into())
        }
        (TrayIcon::Filled, _) => Icon::Viareto("tray-filled".into()),
    };
    let temporary = modes::for_a_while(settings, seen, moment);
    let has_temporary = temporary.is_some();
    let (browser, time) = temporary
        .map(|(name, until)| (name, moment.time(until)))
        .unwrap_or_default();
    let label = say!(
        "menu-icon",
        app = PRODUCT_NAME,
        modes = !settings.modes.is_empty(),
        mode = place::short(&now.mode.name, 60),
        temporary = has_temporary,
        browser = browser,
        time = time,
        lost = is_lost,
        count = if shows_waiting { waiting.len() } else { 0 },
    );
    Tray {
        icon,
        is_marked: is_lost,
        label,
        visible: !settings.tray.hidden || has_problem || is_lost || waiting.put_away() > 0,
        entries,
    }
}

/// What a menu entry stands for: a place, a place to start, or the picker.
pub enum Entered {
    Place(Place),
    Start(Place),
    Ask,
    /// Something about the modes.
    Mode(modes::Wish),
}

/// Finds the browser behind a menu entry.
pub fn entered(key: &Key, settings: &Settings, seen: &Seen) -> Option<Entered> {
    if key.as_str() == ASK {
        return Some(Entered::Ask);
    }
    let shown = seen.shown(settings);
    if let Some(wish) = modes::wish(key, &shown) {
        return Some(Entered::Mode(wish));
    }
    let (group, name) = key.as_str().split_once('/')?;
    let entered = match group {
        PRIMARY => Entered::Place,
        START => Entered::Start,
        _ => return None,
    };
    shown
        .into_iter()
        .find(|choice| place::key(&choice.place) == name)
        .map(|choice| entered(choice.place))
}

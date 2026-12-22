//! The menu of the menu bar or tray item, described from the settings and
//! from what the system has.

use viareto_core::choice::{self, Choice};
use viareto_core::feature::Platform;
use viareto_core::ports::Place;
use viareto_core::settings::{Settings, TrayIcon};
use viareto_core::target::Target;
use viareto_ui_model::{
    Command, Entry, Icon, Key, KeyName, Modifier, Shortcut, Symbol, Tone, Tray,
};

use crate::work::Seen;

pub const BECOME_DEFAULT: &str = "become-default";
pub const MESSAGES: &str = "messages";
pub const OPEN_COPIED: &str = "open-copied";
pub const FEEDBACK: &str = "feedback";
pub const QUIT: &str = "quit";
const PRIMARY: &str = "primary";
const ASK: &str = "primary/prompt";

/// The modifier of the menu's shortcuts.
const fn command(platform: Platform) -> Modifier {
    match platform {
        Platform::Macos => Modifier::Command,
        Platform::Windows | Platform::Linux => Modifier::Control,
    }
}

/// The name of a place that stays the same while the list changes.
pub fn place_key(place: &Place) -> String {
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

/// The place that links without a rule go to. Before the user chose one, it
/// is the first in the list, as the router does it.
fn primary<'a>(settings: &Settings, choices: &'a [Choice]) -> Option<&'a Choice> {
    settings
        .primary
        .as_ref()
        .and_then(|target| choice::find(choices, target))
        .or_else(|| choices.first())
}

fn asks(settings: &Settings) -> bool {
    settings.primary == Some(Target::Prompt)
}

pub fn describe(settings: &Settings, seen: &Seen, messages: usize, platform: Platform) -> Tray {
    let choices = choice::shown(settings, &seen.browsers);
    // A primary browser that is hidden from the list is still the primary one.
    let all = choice::all(settings, &seen.browsers);
    let primary = match &settings.primary {
        Some(target) => choice::find(&all, target).or_else(|| primary(settings, &choices)),
        None => primary(settings, &choices),
    };
    let asks = asks(settings);
    let shortcut = |digit: char| Shortcut::new(&[command(platform)], KeyName::Character(digit));

    let mut entries: Vec<Entry> = Vec::new();
    if seen.is_default == Some(false) {
        entries.push(
            Command::new(BECOME_DEFAULT, "Make Viareto the Default Browser…")
                .icon(Icon::Symbol(Symbol::Warning))
                .tone(Tone::Warning)
                .into(),
        );
    }
    if messages > 0 {
        let label = if messages == 1 {
            "Show 1 Message…".to_owned()
        } else {
            format!("Show {messages} Messages…")
        };
        entries.push(
            Command::new(MESSAGES, label)
                .icon(Icon::Symbol(Symbol::Info))
                .into(),
        );
    }
    if !entries.is_empty() {
        entries.push(Entry::Separator);
    }

    entries.push(Entry::Heading("Open Links In".into()));
    let digits = ('1'..='9').map(Some).chain(std::iter::repeat(None));
    for (choice, digit) in choices.iter().zip(digits) {
        let checked = !asks && primary.is_some_and(|primary| primary.place == choice.place);
        let key = Key::from(PRIMARY).part(&place_key(&choice.place));
        let mut entry = Command::new(key, &choice.name)
            .icon(icon(&choice.place))
            .checked(checked)
            .alternate(Modifier::Alt, format!("Start {}", choice.name));
        entry.shortcut = digit.map(shortcut);
        entries.push(entry.into());
    }
    if let Some(problem) = &seen.problem {
        entries.push(Entry::Heading(problem.clone()));
    }
    entries.push(
        Command::new(ASK, "Ask Every Time")
            .icon(Icon::Symbol(Symbol::Ask))
            .checked(asks)
            .shortcut(shortcut('0'))
            .into(),
    );

    entries.push(Entry::Separator);
    entries.push(
        Command::new(OPEN_COPIED, "Open Copied Link")
            .shortcut(shortcut('v'))
            .into(),
    );
    entries.push(Command::new(FEEDBACK, "Send Feedback…").into());
    entries.push(Entry::Separator);
    entries.push(
        Command::new(QUIT, "Quit Viareto")
            .shortcut(shortcut('q'))
            .into(),
    );

    let icon = match (settings.tray.icon, primary) {
        (TrayIcon::PrimaryBrowser, _) if asks => Icon::Symbol(Symbol::Ask),
        (TrayIcon::PrimaryBrowser, Some(primary)) => icon(&primary.place),
        (TrayIcon::PrimaryBrowser, None) | (TrayIcon::Outline, _) => {
            Icon::Viareto("tray-outline".into())
        }
        (TrayIcon::Filled, _) => Icon::Viareto("tray-filled".into()),
    };
    Tray {
        icon,
        label: "Viareto".into(),
        visible: true,
        entries,
    }
}

/// What a menu entry stands for: a place, or the picker.
pub enum Entered {
    Place(Place),
    Ask,
}

/// Finds the browser behind a menu entry.
pub fn entered(key: &Key, settings: &Settings, seen: &Seen) -> Option<Entered> {
    if key.as_str() == ASK {
        return Some(Entered::Ask);
    }
    let name = key.as_str().strip_prefix(PRIMARY)?.strip_prefix('/')?;
    choice::shown(settings, &seen.browsers)
        .into_iter()
        .find(|choice| place_key(&choice.place) == name)
        .map(|choice| Entered::Place(choice.place))
}

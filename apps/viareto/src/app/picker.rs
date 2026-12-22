//! The picker for a question, and what the user's choice in it means.

use viareto_core::choice::{self, Choice};
use viareto_core::event::Reason;
use viareto_core::feature::Platform;
use viareto_core::ports::Place;
use viareto_core::route::Question;
use viareto_core::rules::{host_for_rule, opens_host};
use viareto_core::settings::{IconSize, Settings};
use viareto_core::target::{OpenOptions, Target};
use viareto_ui_model::{
    Badge, Button, ButtonLook, Command, Entry, Held, Icon, Key, KeyName, Modifier, Picker,
    PickerAction, PickerEntry, Shortcut, Size, Symbol, Tone,
};

use super::menu::{icon, place_key};

const COPY: &str = "copy";
const SHARE: &str = "share";
const NEW_WINDOW: &str = "new-window";
const PRIVATE: &str = "private";
const RULE: &str = "rule";

/// The key that opens the link in the background, and the one for shortcuts.
const fn main_modifier(platform: Platform) -> Modifier {
    match platform {
        Platform::Macos => Modifier::Command,
        Platform::Windows | Platform::Linux => Modifier::Control,
    }
}

/// The one host of the links, if they share it.
pub fn host(question: &Question) -> Option<&str> {
    let mut hosts = question
        .decisions
        .iter()
        .map(|decision| host_for_rule(&decision.link));
    let first = hosts.next()??;
    hosts.all(|host| host == Some(first)).then_some(first)
}

/// The rule that sent the links to the picker.
pub fn asking_rule(question: &Question) -> Option<&str> {
    question
        .decisions
        .iter()
        .find_map(|decision| match &decision.reason {
            Reason::Rule { id, .. } => Some(id.as_str()),
            _ => None,
        })
}

fn entry(choice: &Choice, position: usize, host: Option<&str>, settings: &Settings) -> PickerEntry {
    let key = Key::new(place_key(&choice.place));
    let (name, badge) = match &choice.place {
        Place::Browser {
            browser,
            profile: Some(id),
        } => match browser.profile(id) {
            Some(profile) => {
                let badge = match &profile.picture {
                    Some(picture) => Badge::Picture(Icon::File(picture.clone())),
                    None => Badge::Initials(choice::initials(profile)),
                };
                let badge = match badge {
                    Badge::Initials(letters) if letters.is_empty() => None,
                    badge => Some(badge),
                };
                (
                    profile.name.clone(),
                    badge.filter(|_| settings.picker.badges),
                )
            }
            None => (choice.name.clone(), None),
        },
        Place::Private { browser } => (
            browser.name.clone(),
            Some(Badge::Picture(Icon::Symbol(Symbol::PrivateWindow))),
        ),
        Place::Browser { .. } | Place::App { .. } => (choice.name.clone(), None),
    };
    let mut menu: Vec<Entry> = Vec::new();
    if let Place::Browser { browser, .. } = &choice.place {
        if browser.capabilities.new_window {
            menu.push(
                Command::new(key.part(NEW_WINDOW), "Open in New Window")
                    .icon(Icon::Symbol(Symbol::NewWindow))
                    .into(),
            );
        }
        if browser.capabilities.private_window {
            menu.push(
                Command::new(key.part(PRIVATE), "Open in Private Window")
                    .icon(Icon::Symbol(Symbol::PrivateWindow))
                    .into(),
            );
        }
    }
    if let Some(host) = host {
        if !menu.is_empty() {
            menu.push(Entry::Separator);
        }
        let exists = opens_host(&settings.rules, host, &choice.place.target());
        let label = if exists {
            format!("A Rule Already Opens {host} Here")
        } else {
            format!("Always Open {host} Here")
        };
        menu.push(Command::new(key.part(RULE), label).enabled(!exists).into());
    }
    PickerEntry {
        key,
        name,
        label: choice.name.clone(),
        icon: icon(&choice.place),
        badge,
        digit: (position < 9)
            .then(|| char::from_digit(position as u32 + 1, 10))
            .flatten(),
        letter: choice.letter,
        menu,
    }
}

/// Describes the picker. `waiting` is how many other questions come after
/// this one.
pub fn describe(
    question: &Question,
    waiting: usize,
    settings: &Settings,
    platform: Platform,
) -> Picker {
    let host = host(question);
    let entries: Vec<PickerEntry> = question
        .choices
        .iter()
        .enumerate()
        .map(|(position, choice)| entry(choice, position, host, settings))
        .collect();
    let focus = settings
        .primary
        .as_ref()
        .and_then(|primary| choice::find(&question.choices, primary))
        .map(|choice| Key::new(place_key(&choice.place)))
        .or_else(|| Some(entries.first()?.key.clone()));
    let links: Vec<String> = question
        .decisions
        .iter()
        .map(|decision| decision.link.to_string())
        .collect();
    let count = links.len();
    let note = match (count, waiting) {
        (0 | 1, 0) => None,
        (0 | 1, 1) => Some("1 more link is waiting".to_owned()),
        (0 | 1, _) => Some(format!("{waiting} more questions are waiting")),
        (_, 0) => Some(format!("Opens {count} links")),
        (_, _) => Some(format!("Opens {count} links, and more are waiting")),
    };
    let mut held = vec![Held {
        modifier: main_modifier(platform),
        label: "Opens in the background".into(),
        shows_actions: false,
    }];
    if let Some(host) = host {
        held.push(Held {
            modifier: Modifier::Shift,
            label: format!("Always opens {host} there"),
            shows_actions: false,
        });
    }
    held.push(Held {
        modifier: Modifier::Alt,
        label: "Copy or share the link".into(),
        shows_actions: true,
    });
    let copy = Button::new(COPY, if count > 1 { "Copy Links" } else { "Copy Link" })
        .icon(Icon::Symbol(Symbol::Copy))
        .look(ButtonLook::Icon)
        .shortcut(Shortcut::new(
            &[main_modifier(platform)],
            KeyName::Character('c'),
        ));
    let mut actions = vec![PickerAction {
        button: copy,
        share: None,
    }];
    if platform != Platform::Linux {
        actions.push(PickerAction {
            button: Button::new(SHARE, "Share…")
                .icon(Icon::Symbol(Symbol::Share))
                .look(ButtonLook::Icon),
            share: Some(links.clone()),
        });
    }
    Picker {
        label: "Choose a browser for the link".into(),
        link: settings
            .picker
            .link
            .then(|| links.first().cloned())
            .flatten(),
        note: note.map(|text| (Tone::Secondary, text)),
        entries,
        focus,
        icon_size: match settings.picker.icon_size {
            IconSize::Small => Size::Small,
            IconSize::Medium => Size::Medium,
            IconSize::Large => Size::Large,
        },
        show_names: settings.picker.names,
        held,
        actions,
    }
}

/// What the user wants with the question.
#[derive(Debug)]
pub enum Wish {
    Open {
        target: Target,
        options: OpenOptions,
        /// Also open the host there from now on.
        always: bool,
    },
    Copy(String),
    /// The shell shows the share menu. The question stays.
    Nothing,
}

pub fn wish(question: &Question, key: &Key, held: &[Modifier], platform: Platform) -> Option<Wish> {
    if key.as_str() == COPY {
        let links: Vec<&str> = question
            .decisions
            .iter()
            .map(|decision| decision.link.as_str())
            .collect();
        return Some(Wish::Copy(links.join("\n")));
    }
    if key.as_str() == SHARE {
        return Some(Wish::Nothing);
    }
    let mut options = OpenOptions {
        background: held.contains(&main_modifier(platform)),
        new_window: false,
    };
    question.choices.iter().find_map(|choice| {
        let entry = Key::new(place_key(&choice.place));
        let mut target = choice.place.target();
        let mut always = held.contains(&Modifier::Shift);
        if *key == entry.part(NEW_WINDOW) {
            options.new_window = true;
            always = false;
        } else if *key == entry.part(PRIVATE) {
            target = Target::private(choice.place.app_id().clone());
            always = false;
        } else if *key == entry.part(RULE) {
            always = true;
        } else if *key != entry {
            return None;
        }
        Some(Wish::Open {
            target,
            options,
            always,
        })
    })
}

/// The name of a rule's destination for a message.
pub fn name_of(question: &Question, target: &Target) -> String {
    choice::find(&question.choices, target)
        .map_or_else(|| target.label(), |choice| choice.name.clone())
}

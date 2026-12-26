//! The picker for a question, and what the user's choice in it means.

use viareto_core::choice::{self, Choice};
use viareto_core::event::Reason;
use viareto_core::feature::Platform;
use viareto_core::ports::{Calendar, Place};
use viareto_core::route::Question;
use viareto_core::rules::{host_for_rule, opens_host};
use viareto_core::settings::{IconSize, Settings};
use viareto_core::target::{OpenOptions, Target};
use viareto_core::waiting::{List, Waiting as Kept};
use viareto_ui_model::{
    Button, ButtonLook, Check, Command, Entry, Held, Icon, Key, KeyName, Modifier, Picker,
    PickerAction, PickerEntry, Shortcut, Size, Symbol, Tone, Waiting, WaitingLink,
};

use super::modes::Moment;
use super::place;

const COPY: &str = "copy";
const SHARE: &str = "share";
const NEW_WINDOW: &str = "new-window";
const PRIVATE: &str = "private";
const RULE: &str = "rule";
/// The check box for all links. The one of a link has its number after it.
const WAITING: &str = "waiting";
const EACH: &str = "each";
const DISCARD: &str = "discard";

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
    let key = Key::new(place::key(&choice.place));
    let name = match &choice.place {
        Place::Browser {
            browser,
            profile: Some(id),
        } => browser
            .profile(id)
            .map_or_else(|| choice.name.clone(), |profile| profile.name.clone()),
        Place::Private { browser } => browser.name.clone(),
        Place::Browser { .. } | Place::App { .. } => choice.name.clone(),
    };
    let badge = place::chosen_badge(&choice.place, settings);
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
        icon: place::icon(&choice.place),
        badge,
        digit: (position < 9)
            .then(|| char::from_digit(position as u32 + 1, 10))
            .flatten(),
        letter: choice.letter,
        menu,
    }
}

/// The question in words. A screen reader says it when the picker opens, and
/// not the text above the entries, so the site has to be in it. It is also the
/// title of the window, so the site is not in it when the user hides the link.
fn question_for(host: Option<&str>, count: usize) -> String {
    match (host, count) {
        (Some(host), _) => format!("Choose a browser for {host}"),
        (None, 0 | 1) => "Choose a browser for the link".into(),
        (None, _) => format!("Choose a browser for {count} links"),
    }
}

/// Where a link came from and when, such as "Slack, 14:32, 3 times".
pub fn origin(link: &Kept, calendar: &dyn Calendar) -> String {
    let source = link.decision.source().app().map(|app| app.name.clone());
    let day = calendar.day(link.came);
    let mut words: Vec<String> = source.into_iter().collect();
    if day != calendar.day(calendar.now()) {
        words.push(day);
    }
    words.push(calendar.time(link.came, false));
    if link.times > 1 {
        words.push(format!("{} times", link.times));
    }
    if let Some(place) = &link.open_in {
        words.push(format!("open in {place}"));
    }
    words.join(", ")
}

/// "1 link", "5 links".
pub fn links(count: usize) -> String {
    match count {
        1 => "1 link".to_owned(),
        _ => format!("{count} links"),
    }
}

/// How many links wait.
pub fn count(all: usize) -> String {
    match all {
        1 => "A link is waiting".to_owned(),
        all => format!("{all} links are waiting"),
    }
}

/// The list of the links, for more than one.
fn waiting(list: &List, calendar: &dyn Calendar, platform: Platform) -> Option<Waiting> {
    let all = list.asked().count();
    if all < 2 {
        return None;
    }
    let checked = list.asked().filter(|link| link.checked).count();
    let key = Key::from(WAITING);
    let lines = list.asked().map(|link| WaitingLink {
        check: Check {
            key: key.part(&link.id.to_string()),
            label: link.decision.link.to_string(),
            on: Some(link.checked),
        },
        detail: origin(link, calendar),
    });
    let discard = match checked {
        0 => "Discard".to_owned(),
        1 => "Discard 1 Link".to_owned(),
        _ => format!("Discard {checked} Links"),
    };
    let discard_keys = match platform {
        Platform::Macos => KeyName::Backspace,
        Platform::Windows | Platform::Linux => KeyName::Delete,
    };
    Some(Waiting {
        links: lines.collect(),
        all: Check {
            key,
            label: match list.asked().any(|link| link.open_in.is_some()) {
                true => links(all),
                false => count(all),
            },
            on: match checked {
                0 => Some(false),
                _ if checked == all => Some(true),
                _ => None,
            },
        },
        buttons: vec![
            Button::new(EACH, "Choose for Each…"),
            Button::new(DISCARD, discard)
                .enabled(checked > 0)
                .shortcut(Shortcut::new(&[main_modifier(platform)], discard_keys)),
        ],
    })
}

/// Which links a check box stands for.
#[derive(Debug, PartialEq)]
pub enum Checked {
    All,
    Link(u64),
}

pub fn checked(key: &Key) -> Option<Checked> {
    match key.as_str().strip_prefix(WAITING)? {
        "" => Some(Checked::All),
        id => id.strip_prefix('/')?.parse().ok().map(Checked::Link),
    }
}

/// What the picker says while the keyboard is in another window.
const QUIET: &str = "Click here to use the keys";

/// Describes the picker for the links that an answer now counts for. All that
/// are asked about are in the list. `is_awaited` is whether the user has asked
/// for the window.
pub fn describe(
    question: &Question,
    list: &List,
    is_awaited: bool,
    settings: &Settings,
    moment: Moment<'_>,
    platform: Platform,
) -> Picker {
    let calendar = moment.calendar;
    let waiting = waiting(list, calendar, platform);
    let host = host(question);
    let entries: Vec<PickerEntry> = question
        .choices
        .iter()
        .enumerate()
        .map(|(position, choice)| entry(choice, position, host, settings))
        .collect();
    let focus = moment
        .in_force(settings)
        .primary
        .and_then(|primary| choice::find(&question.choices, primary))
        .map(|choice| Key::new(place::key(&choice.place)))
        .or_else(|| Some(entries.first()?.key.clone()));
    let texts: Vec<String> = question
        .decisions
        .iter()
        .map(|decision| decision.link.to_string())
        .collect();
    let count = texts.len();
    let note = match (&waiting, count, list.put_away()) {
        (Some(_), 0, _) => Some("Check the links to open".to_owned()),
        (Some(waiting), _, _) if count < waiting.links.len() => {
            Some(format!("Opens {count} of {} links", waiting.links.len()))
        }
        (Some(_), _, _) => Some(format!("Opens all {count} links")),
        (None, _, more) => match list.asked().find_map(|link| link.open_in.as_ref()) {
            Some(place) => Some(format!("It also stays open in {place}")),
            None if more > 0 => Some(format!("{} more in the menu", links(more))),
            None => None,
        },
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
            share: Some(texts.clone()),
        });
    }
    Picker {
        label: question_for(host.filter(|_| settings.picker.link), count),
        link: (settings.picker.link && waiting.is_none())
            .then(|| texts.first().cloned())
            .flatten(),
        waiting,
        note: note.map(|text| (Tone::Secondary, text)),
        quiet: (!is_awaited).then(|| QUIET.to_owned()),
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
    /// Give the links up.
    Discard,
    /// Choose a destination for each link.
    Each,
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
    match key.as_str() {
        SHARE => return Some(Wish::Nothing),
        DISCARD => return Some(Wish::Discard),
        EACH => return Some(Wish::Each),
        _ => {}
    }
    let mut options = OpenOptions {
        background: held.contains(&main_modifier(platform)),
        new_window: false,
    };
    question.choices.iter().find_map(|choice| {
        let entry = Key::new(place::key(&choice.place));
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

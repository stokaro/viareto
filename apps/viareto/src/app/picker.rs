//! The picker for a question, and what the user's choice in it means.
//!
//! What the user types leaves only the entries with these words in their name.
//! Return opens the first of them, and the digits belong to the entries that
//! are left. A letter that the user gave to a browser opens it as long as
//! nothing has been typed.

use viareto_core::choice::{self, Choice};
use viareto_core::event::Reason;
use viareto_core::feature::Platform;
use viareto_core::link::{Link, LinkError};
use viareto_core::links::code;
use viareto_core::memory::Memory;
use viareto_core::ports::{Calendar, Place};
use viareto_core::route::Question;
use viareto_core::rules::{host_for_rule, opened_by_rule};
use viareto_core::settings::{IconSize, Layout as Arrangement, Settings};
use viareto_core::target::{OpenOptions, Target};
use viareto_core::waiting::{List, Waiting as Kept};
use viareto_ui_model::{
    Always, Button, ButtonLook, Check, Code, Command, Edit, Entry, Filter, Held, Icon, Key,
    KeyName, Layout, Modifier, Picker, PickerAction, PickerEntry, Shortcut, Sign, Size, Symbol,
    Tone, Waiting, WaitingLink,
};

use super::modes::Moment;
use super::place;

const COPY: &str = "copy";
const SHARE: &str = "share";
/// Shows the link as a code.
pub const CODE: &str = "code";
/// Shows the field with the link, and takes it away again.
pub const EDIT: &str = "edit-link";
/// The field with the link.
pub const LINK: &str = "link";
const NEW_WINDOW: &str = "new-window";
const PRIVATE: &str = "private";
const RULE: &str = "rule";
/// The check box for all links. The one of a link has its number after it.
const WAITING: &str = "waiting";
const EACH: &str = "each";
const DISCARD: &str = "discard";
/// The field that finds a browser.
pub const FILTER: &str = "filter";
/// The check box that makes a rule of the choice.
pub const ALWAYS: &str = "always";

/// What the user has done in the open picker.
#[derive(Clone, Debug, Default)]
pub struct Progress {
    /// Whether they have asked for the window.
    pub is_awaited: bool,
    /// What they have typed to find a browser.
    pub text: String,
    /// Whether the choice becomes a rule.
    pub always: bool,
    /// The link as they have changed it.
    pub edit: Option<String>,
    /// The code of the link, once they have asked for it.
    pub code: Option<Code>,
}

impl Progress {
    fn is_filtering(&self) -> bool {
        !self.text.trim().is_empty()
    }
}

/// The link in the text of the field, or why it cannot be opened.
pub fn read(text: &str) -> Result<Link, String> {
    const START: &str = "Begin with https://";
    let link = Link::parse(text).map_err(|error| match error {
        LinkError::Empty => "Type a link".to_owned(),
        LinkError::NotALink(_) if !text.contains("://") => START.to_owned(),
        LinkError::NotALink(_) => "This is not a link".to_owned(),
        LinkError::RefusedScheme(scheme) => format!("Viareto does not open {scheme}: links"),
    })?;
    // `example.com:8080` has the form of a link with a scheme.
    match link.url().scheme() {
        scheme if scheme.contains('.') || scheme == "localhost" => Err(START.to_owned()),
        _ if link.is_own() => Err("This is a command for Viareto and not a link".to_owned()),
        _ => Ok(link),
    }
}

/// What the user has to know about a link that is not encrypted.
fn sign(link: &Link) -> Option<Sign> {
    let (symbol, text) = match link.url().scheme() {
        "https" => return None,
        "http" => (Symbol::Warning, "Not encrypted"),
        "file" => (Symbol::Info, "On this computer"),
        _ => (Symbol::Info, "Not a web page"),
    };
    Some(Sign {
        symbol,
        text: text.to_owned(),
    })
}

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

/// The site of the links, and where a rule opens it already.
#[derive(Clone, Copy)]
struct Site<'a> {
    host: &'a str,
    opened_by_rule: Option<&'a Target>,
}

/// The name of a browser without the one of its maker, for the narrow place
/// below an icon.
fn short(name: &str) -> String {
    let makers = ["Google ", "Microsoft ", "Mozilla "];
    let rest = makers.iter().find_map(|maker| name.strip_prefix(maker));
    rest.unwrap_or(name).to_owned()
}

fn entry(
    choice: &Choice,
    position: usize,
    site: Option<Site<'_>>,
    settings: &Settings,
) -> PickerEntry {
    let key = Key::new(place::key(&choice.place));
    let name = match &choice.place {
        Place::Browser {
            browser,
            profile: Some(id),
        } => browser
            .profile(id)
            .map_or_else(|| choice.name.clone(), |profile| profile.name.clone()),
        Place::Private { browser } => short(&browser.name),
        Place::Browser { .. } => short(&choice.name),
        Place::App { .. } => choice.name.clone(),
    };
    let detail = match &choice.place {
        Place::Browser {
            browser,
            profile: Some(_),
        } => Some(browser.name.clone()),
        Place::Private { .. } => Some("Private window".to_owned()),
        Place::Browser { .. } | Place::App { .. } => None,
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
    if let Some(Site {
        host,
        opened_by_rule,
    }) = site
    {
        if !menu.is_empty() {
            menu.push(Entry::Separator);
        }
        let target = choice.place.target();
        let exists = opened_by_rule.is_some_and(|there| there.is_same(&target));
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
        detail,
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
    if link.decision.link.url().scheme() == "http" {
        words.push("not encrypted".to_owned());
    }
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

/// What the window says about the entries that are left.
fn found(left: usize, all: usize) -> String {
    match left {
        0 => "Nothing found".to_owned(),
        _ => format!("{left} of {all} found"),
    }
}

/// The same for a screen reader: the keyboard stays in the field, so it does
/// not read the entry that Return opens.
pub fn found_aloud(picker: &Picker) -> String {
    let (left, all) = (picker.entries.len(), picker.room());
    match picker.entries.get(picker.start()) {
        Some(first) if left < all => {
            format!("{}, Return opens {}", found(left, all), first.label)
        }
        Some(first) => format!("{all} to choose from, Return opens {}", first.label),
        None => found(left, all),
    }
}

/// What a rule does with the site already.
fn rule_in_words(question: &Question, target: &Target) -> String {
    match target {
        Target::Prompt => "A rule asks about it every time".to_owned(),
        target => format!("A rule opens it in {}", name_of(question, target)),
    }
}

/// Describes the picker for the links that an answer now counts for. All that
/// are asked about are in the list.
pub fn describe(
    question: &Question,
    list: &List,
    progress: &Progress,
    settings: &Settings,
    memory: &Memory,
    moment: Moment<'_>,
    platform: Platform,
) -> Picker {
    let calendar = moment.calendar;
    let waiting = waiting(list, calendar, platform);
    let host = host(question);
    let in_force = moment.in_force(settings);
    let site = host.map(|host| Site {
        host,
        opened_by_rule: opened_by_rule(
            &settings.rules,
            host,
            asking_rule(question),
            &in_force.mode.id,
        ),
    });
    let is_filtering = progress.is_filtering();
    let matching = is_filtering.then(|| choice::matching(&question.choices, &progress.text));
    let left = matching.as_ref().unwrap_or(&question.choices);
    let entries: Vec<PickerEntry> = left
        .iter()
        .enumerate()
        .map(|(position, choice)| entry(choice, position, site, settings))
        .collect();
    let find = |target| choice::find(&question.choices, target);
    let usual = in_force
        .primary
        .and_then(find)
        .or_else(|| question.choices.first());
    let last = host
        .filter(|_| settings.picker.last_choice)
        .and_then(|host| find(memory.chosen_for(host)?));
    let focus = if is_filtering {
        left.first()
    } else {
        last.or(usual)
    };
    let focus = focus.map(|choice| Key::new(place::key(&choice.place)));
    let count = question.decisions.len();
    // Only a link that is alone can be changed or stand in a code.
    let single = match question.decisions.as_slice() {
        [one] if waiting.is_none() => Some(&one.link),
        _ => None,
    };
    let text = progress.edit.as_deref().filter(|_| single.is_some());
    let typed = text.map(read);
    let problem = typed.as_ref().and_then(|typed| typed.as_ref().err());
    let link = match &typed {
        Some(typed) => typed.as_ref().ok(),
        None => single,
    };
    let texts: Vec<String> = match link {
        Some(link) => vec![link.to_string()],
        None => {
            let all = question.decisions.iter();
            all.map(|decision| decision.link.to_string()).collect()
        }
    };
    // Something else has the focus than usual, so the window says why.
    let last = last.filter(|last| usual.is_some_and(|usual| usual.place != last.place));
    let note = match (&waiting, count, list.put_away()) {
        (Some(_), 0, _) => Some("Check the links to open".to_owned()),
        (Some(waiting), _, _) if count < waiting.links.len() => {
            Some(format!("Opens {count} of {} links", waiting.links.len()))
        }
        (Some(_), _, _) => Some(format!("Opens all {count} links")),
        (None, _, more) => match list.asked().find_map(|link| link.open_in.as_ref()) {
            Some(place) => Some(format!("It also stays open in {place}")),
            None if more > 0 => Some(format!("{} more in the menu", links(more))),
            None => last.map(|last| format!("You chose {} here last time", last.name)),
        },
    };
    let mut held = vec![Held {
        modifier: main_modifier(platform),
        label: "Opens in the background".into(),
    }];
    if let Some(host) = host {
        held.push(Held {
            modifier: Modifier::Shift,
            label: format!("Always opens {host} there"),
        });
    }
    let is_fine = problem.is_none();
    let icon = |key: &str, label: &str, symbol: Symbol| {
        Button::new(key, label)
            .icon(Icon::Symbol(symbol))
            .look(ButtonLook::Icon)
            .enabled(is_fine)
    };
    let with_main = |key: char| Shortcut::new(&[main_modifier(platform)], KeyName::Character(key));
    let action = |button: Button| PickerAction {
        button,
        before: false,
        share: None,
    };
    let mut actions = Vec::new();
    if waiting.is_none() {
        let words = match text {
            Some(_) => "Undo the Changes",
            None => "Edit Link",
        };
        let edit = icon(EDIT, words, Symbol::Edit).shortcut(with_main('l'));
        actions.push(PickerAction {
            before: true,
            ..action(edit.enabled(true))
        });
        let is_long = link.is_some_and(|link| !code::fits(link));
        let words = match is_long {
            true => "Too Long for a QR Code",
            false => "Show as QR Code",
        };
        let keys = [main_modifier(platform), Modifier::Shift];
        let show = icon(CODE, words, Symbol::QrCode)
            .enabled(is_fine && !is_long)
            .shortcut(Shortcut::new(&keys, KeyName::Character('c')));
        actions.push(PickerAction {
            before: true,
            ..action(show)
        });
    }
    let words = if count > 1 { "Copy Links" } else { "Copy Link" };
    let copy = icon(COPY, words, Symbol::Copy).shortcut(with_main('c'));
    actions.push(action(copy));
    if platform != Platform::Linux {
        actions.push(PickerAction {
            share: Some(texts.clone()),
            ..action(icon(SHARE, "Share…", Symbol::Share))
        });
    }
    Picker {
        label: question_for(host.filter(|_| settings.picker.link), count),
        link: (settings.picker.link && waiting.is_none())
            .then(|| texts.first().cloned())
            .flatten(),
        sign: link.and_then(sign),
        edit: text.map(|text| Edit {
            key: LINK.into(),
            label: "Link".into(),
            text: text.to_owned(),
            problem: problem.cloned(),
            cancel: EDIT.into(),
        }),
        waiting,
        note: note.map(|text| (Tone::Secondary, text)),
        quiet: (!progress.is_awaited).then(|| QUIET.to_owned()),
        layout: match settings.picker.layout {
            Arrangement::Row => Layout::Row,
            Arrangement::List => Layout::List,
        },
        filter: Some(Filter {
            key: FILTER.into(),
            label: "Find a browser".into(),
            text: progress.text.clone(),
            stays: settings.picker.layout == Arrangement::List,
            all: question.choices.len(),
            found: is_filtering.then(|| found(left.len(), question.choices.len())),
        }),
        entries,
        focus,
        icon_size: match settings.picker.icon_size {
            IconSize::Small => Size::Small,
            IconSize::Medium => Size::Medium,
            IconSize::Large => Size::Large,
        },
        show_names: settings.picker.names,
        always: site.map(|site| Always {
            check: Check {
                key: ALWAYS.into(),
                label: format!("Always use my choice for {}", site.host),
                on: Some(progress.always),
            },
            detail: site
                .opened_by_rule
                .map(|target| rule_in_words(question, target)),
        }),
        held,
        actions,
        code: progress.code.clone().filter(|_| single.is_some()),
    }
}

/// The code of a link, for the time after `old`.
pub fn code_of(link: &Link, old: Option<&Code>) -> Option<Code> {
    let code = code::code(link)?;
    Some(Code {
        turn: old.map_or(0, |old| old.turn) + 1,
        beside: CODE.into(),
        side: code.side,
        dark: code.dark,
        text: link.to_string(),
    })
}

/// What the user wants with the question.
#[derive(Debug)]
pub enum Wish {
    Open {
        target: Target,
        options: OpenOptions,
        /// Also open the host there from now on, whatever the check box says.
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
            .map(|decision| decision.wanted().as_str())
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
        ..OpenOptions::default()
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
            options: options.clone(),
            always,
        })
    })
}

/// The name of a rule's destination for a message.
pub fn name_of(question: &Question, target: &Target) -> String {
    if let Some(choice) = choice::find(&question.choices, target) {
        return choice.name.clone();
    }
    // The menu of a browser offers a private window that has no entry.
    if let Target::Private(private) = target
        && let Some(name) = question
            .choices
            .iter()
            .find_map(|choice| match &choice.place {
                Place::Browser { browser, .. } if browser.id == private.app => Some(&browser.name),
                _ => None,
            })
    {
        return format!("{name} (private window)");
    }
    target.label()
}

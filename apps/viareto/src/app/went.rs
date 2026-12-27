//! Says where a link went, in a notice and in the menu. From both the user can
//! send the link to another browser as well, or change the rule that chose the
//! place.
//!
//! The notice comes after the browser was started, and nothing waits for it.
//! Links that come at the same moment share one. The menu has the last links
//! whatever the settings say about notices.

use viareto_core::event::Reason;
use viareto_core::route::{Closed, Deed, Picked};
use viareto_core::settings::{Level, Settings};
use viareto_core::went::{Kind, Trace, Went};
use viareto_ui_model::{Alert, Button, ButtonRole, Command, Entry, Key, Notice, Submenu, Tone};

use super::*;

const OPENED: &str = "links";
const PROBLEMS: &str = "link-problems";
pub const ELSEWHERE: &str = "elsewhere";
pub const ORIGIN: &str = "origin";
/// The entries of the menu for the last links.
const RECENT: &str = "recent";

const OPEN_ELSEWHERE: &str = "Open Elsewhere…";

fn notice_key(kind: Kind) -> Key {
    match kind {
        Kind::Opened => OPENED,
        Kind::Problem => PROBLEMS,
    }
    .into()
}

pub fn kind_of(notice: &Key) -> Option<Kind> {
    Kind::ALL
        .into_iter()
        .find(|kind| notice_key(*kind) == *notice)
}

/// Where the user can change what chose the place.
#[derive(Debug, Eq, PartialEq)]
enum Origin {
    Rule(String),
    /// More than one rule.
    Rules,
    /// The page Apps.
    Apps,
}

impl Origin {
    fn of(links: &[Went], settings: &Settings) -> Option<Origin> {
        let is_there = |id: &str| settings.rules.iter().any(|rule| rule.id == id);
        let mut rules: Vec<&str> = Vec::new();
        for (id, _) in links.iter().filter_map(Went::rule) {
            if !rules.contains(&id) && is_there(id) {
                rules.push(id);
            }
        }
        let is_app = |link: &Went| matches!(link.by, Reason::Service { .. });
        match rules.as_slice() {
            [one] => Some(Origin::Rule((*one).to_owned())),
            [] => links.iter().any(is_app).then_some(Origin::Apps),
            _ => Some(Origin::Rules),
        }
    }

    const fn label(&self) -> &'static str {
        match self {
            Origin::Rule(_) => "Edit Rule…",
            Origin::Rules => "Show Rules…",
            Origin::Apps => "App Settings…",
        }
    }
}

fn buttons(links: &[Went], settings: &Settings) -> Vec<Button> {
    let origin = Origin::of(links, settings);
    let origin = origin.map(|origin| Button::new(ORIGIN, origin.label()));
    let elsewhere = Button::new(ELSEWHERE, OPEN_ELSEWHERE);
    std::iter::once(elsewhere).chain(origin).collect()
}

/// What chose the place, for the end of a sentence.
fn reason(by: &Reason, platform: Platform) -> Option<String> {
    match by {
        Reason::Rule { name, .. } => Some(format!("by the rule “{name}”")),
        Reason::Service { name, .. } => Some(format!("as a link of {name}")),
        Reason::Alternative { key } => {
            let key = options::key_name(*key, platform);
            Some(format!("because {key} was held"))
        }
        Reason::Chosen => Some("as you chose".to_owned()),
        Reason::Requested => Some("as its sender asked".to_owned()),
        Reason::Primary | Reason::Extension | Reason::Fallback { .. } => None,
    }
}

/// The same, with why it was this one of several browsers.
fn full_reason(link: &Went, platform: Platform) -> Option<String> {
    let by = reason(&link.by, platform);
    let asked = |picked: &&Picked| matches!(picked, Picked::Asked { .. });
    let Some(picked) = link.picked.as_ref().filter(|picked| !asked(picked)) else {
        return by;
    };
    Some(match by {
        Some(by) if by.starts_with("because") => format!("{by} and {picked}"),
        Some(by) => format!("{by}, because {picked}"),
        None => format!("because {picked}"),
    })
}

/// Each once, in the order in which they came first, with how often it came.
fn counted<'a>(all: impl Iterator<Item = &'a str>) -> Vec<(&'a str, usize)> {
    let mut counted: Vec<(&str, usize)> = Vec::new();
    for one in all {
        match counted.iter_mut().find(|(other, _)| *other == one) {
            Some((_, count)) => *count += 1,
            None => counted.push((one, 1)),
        }
    }
    counted
}

fn with_end(sentence: &str) -> String {
    match sentence.ends_with(['.', '!', '?', '…']) {
        true => sentence.to_owned(),
        false => format!("{sentence}."),
    }
}

/// The title and the text about these links.
fn words(links: &[Went], settings: &Settings, platform: Platform) -> (String, String) {
    let full = settings.notices.full_address;
    let is_open = links.iter().any(|link| link.place.is_some());
    let mut sentences: Vec<String> = Vec::new();
    let title = match links {
        [link] => {
            let address = link.address(full);
            sentences.push(match full_reason(link, platform) {
                Some(reason) => format!("{address}, {reason}."),
                None => with_end(&address),
            });
            sentences.extend(link.problem.as_deref().map(with_end));
            match (&link.place, &link.problem) {
                (Some(place), Some(_)) => format!("Opened in {place} instead"),
                (Some(place), None) => format!("Opened in {place}"),
                (None, _) => match link.deed {
                    Some(Deed::Dropped) => "A rule kept a link closed".to_owned(),
                    Some(Deed::Copied) => "A rule copied a link".to_owned(),
                    None => "A link did not open".to_owned(),
                },
            }
        }
        _ => {
            let failed: Vec<&str> = links
                .iter()
                .filter_map(|link| link.problem.as_deref())
                .collect();
            let problems = counted(failed.iter().copied());
            sentences.extend(problems.iter().map(|(problem, _)| with_end(problem)));
            let places = counted(links.iter().filter_map(|link| link.place.as_deref()));
            let count = |deed| links.iter().filter(|link| link.deed == Some(deed)).count();
            let (dropped, copied) = (count(Deed::Dropped), count(Deed::Copied));
            for (count, what) in [(copied, "Copied"), (dropped, "Kept closed by a rule")] {
                if count > 0 {
                    sentences.push(format!("{what}: {count}."));
                }
            }
            match (places.as_slice(), problems.as_slice()) {
                _ if dropped == links.len() => format!("Your rules kept {dropped} links closed"),
                _ if copied == links.len() => format!("Your rules copied {copied} links"),
                ([(place, count)], []) if dropped + copied == 0 => {
                    format!("{count} links opened in {place}")
                }
                (places, _) => {
                    let places = places
                        .iter()
                        .map(|(place, count)| format!("{count} in {place}"));
                    let places: Vec<String> = places.collect();
                    if !places.is_empty() {
                        sentences.push(format!("Opened: {}.", places.join(", ")));
                    }
                    match (failed.len(), links.len()) {
                        (0, all) if dropped + copied == 0 => format!("{all} links opened"),
                        (0, all) => {
                            format!("{} of {all} links opened", all - dropped - copied)
                        }
                        (1, all) => format!("1 of {all} links did not go where it should"),
                        (failed, all) if failed == all => {
                            format!("{all} links did not go where they should")
                        }
                        (failed, all) => {
                            format!("{failed} of {all} links did not go where they should")
                        }
                    }
                }
            }
        }
    };
    if is_open {
        sentences.push(
            match links {
                [_] => "The link stays open there if you open it elsewhere too.",
                _ => "The links stay open there if you open them elsewhere too.",
            }
            .to_owned(),
        );
    }
    (title, sentences.join(" "))
}

fn notice(kind: Kind, links: &[Went], settings: &Settings, platform: Platform) -> Notice {
    let (title, text) = words(links, settings, platform);
    Notice {
        key: notice_key(kind),
        title,
        text,
        buttons: buttons(links, settings),
    }
}

/// The same with buttons for a user who has pressed the notice itself. Not
/// every desktop shows the buttons of a notice.
pub fn alert(links: &[Went], settings: &Settings, platform: Platform) -> Alert {
    let (title, text) = words(links, settings, platform);
    let mut buttons = buttons(links, settings);
    buttons.push(Button::new(menu::CLOSE, "Close").role(ButtonRole::Cancel));
    Alert {
        title,
        text,
        tone: match Kind::of(links) {
            Kind::Opened => Tone::Info,
            Kind::Problem => Tone::Warning,
        },
        buttons,
    }
}

/// A long address makes the whole menu wide.
fn short(text: &str) -> String {
    const MOST: usize = 60;
    if text.chars().count() <= MOST {
        return text.to_owned();
    }
    let start: String = text.chars().take(MOST - 1).collect();
    format!("{start}…")
}

/// The last links for the menu.
pub fn recent(trace: &Trace, settings: &Settings, platform: Platform) -> Option<Entry> {
    let entry = |link: &Went| {
        let key = Key::from(RECENT).part(&link.id.to_string());
        let address = short(&link.address(settings.notices.full_address));
        let label = match &link.place {
            Some(place) => format!("{address} in {place}"),
            None => match link.deed {
                Some(Deed::Dropped) => format!("{address}, kept closed"),
                Some(Deed::Copied) => format!("{address}, copied"),
                None => format!("{address}, not opened"),
            },
        };
        let what = match link.deed {
            Some(Deed::Dropped) => "Kept closed",
            Some(Deed::Copied) => "Copied",
            None => "Opened",
        };
        let why = match (&link.problem, reason(&link.by, platform)) {
            (Some(problem), _) => Some(problem.clone()),
            (None, Some(reason)) => Some(format!("{what} {reason}")),
            (None, None) => None,
        };
        let mut entries: Vec<Entry> = Vec::new();
        entries.extend(why.map(|why| Entry::Heading(short(&why))));
        let buttons = buttons(std::slice::from_ref(link), settings);
        entries.extend(
            buttons
                .into_iter()
                .map(|button| Command::new(key.part(button.key.as_str()), button.label).into()),
        );
        Entry::Submenu(Submenu {
            label,
            icon: None,
            enabled: true,
            entries,
        })
    };
    let entries: Vec<Entry> = trace.recent().iter().map(entry).collect();
    (!entries.is_empty()).then(|| {
        Entry::Submenu(Submenu {
            label: "Recent Links".to_owned(),
            icon: None,
            enabled: true,
            entries,
        })
    })
}

impl<S: Store> App<S> {
    /// Notes where the links went, and says it soon if the user wants that.
    pub(super) fn trace(&mut self, opened: Vec<Opened>, closed: Vec<Closed>, lost: Vec<Lost>) {
        let now = self.calendar.now();
        let settings = self.file.settings();
        for link in opened {
            self.trace.opened(link, settings, now);
        }
        for link in closed {
            self.trace.closed(link, settings, now);
        }
        for link in lost {
            self.trace.lost(link, settings, now);
        }
        if self.trace.is_due() && !self.gathers {
            self.gathers = true;
            self.effects.push(Effect::Gather);
        }
    }

    /// The links of one moment are there.
    pub(super) fn gathered(&mut self) {
        self.gathers = false;
        if self.leaving {
            return;
        }
        let Some(kind) = self.trace.gathered(self.calendar.now()) else {
            return;
        };
        let (trace, settings) = (&self.trace, self.file.settings());
        let notice = notice(kind, trace.told(kind), settings, self.platform);
        // The new notice has the links of one that says nothing any more.
        self.told_of.retain(|kind| {
            let is_empty = trace.told(*kind).is_empty();
            if is_empty {
                self.effects.push(Effect::Withdraw(notice_key(*kind)));
            }
            !is_empty
        });
        self.effects.push(Effect::Notify(notice));
        if !self.told_of.contains(&kind) {
            self.told_of.push(kind);
        }
    }

    /// The user pressed a notice about links.
    pub(super) fn notice_used(&mut self, kind: Kind, button: Option<&Key>) {
        // Viareto has been started again since, and the links are only in the
        // history, if at all.
        let links = self.trace.answered(kind);
        if links.is_empty() {
            return self.open_history();
        }
        match button {
            Some(button) => self.link_used(button.as_str(), &links),
            None => {
                self.front = Some(Front::Links(links));
                self.draw_tray();
            }
        }
    }

    /// A button of the alert about some links.
    pub(super) fn alert_used(&mut self, key: &Key) {
        if let Some(Front::Links(links)) = self.front.take() {
            self.link_used(key.as_str(), &links);
        }
        self.draw_tray();
    }

    /// Returns whether the entry belongs to one of the last links.
    pub(super) fn recent_used(&mut self, key: &Key) -> bool {
        let parts: Vec<&str> = key.as_str().split('/').collect();
        let [RECENT, id, command] = parts[..] else {
            return false;
        };
        let mut recent = self.trace.recent().iter();
        if let Some(link) = recent.find(|link| link.id.to_string() == id).cloned() {
            self.link_used(command, &[link]);
        }
        true
    }

    fn link_used(&mut self, command: &str, links: &[Went]) {
        self.refresh();
        match command {
            ELSEWHERE => self.ask_elsewhere(links),
            ORIGIN => match Origin::of(links, self.settings()) {
                Some(Origin::Rule(id)) => self.open_editor(Some(&id)),
                Some(Origin::Apps) => self.open_page_of_options(services::APPS),
                // The rule may be gone by now.
                Some(Origin::Rules) | None => self.open_page_of_options(rules::RULES),
            },
            _ => {}
        }
    }

    /// Takes the notices away that nobody would answer after the end.
    pub(super) fn withdraw_links(&mut self) {
        for kind in std::mem::take(&mut self.told_of) {
            self.effects.push(Effect::Withdraw(notice_key(kind)));
        }
    }
}

/// Whether there can be a notice about a link.
pub fn has_notices(settings: &Settings) -> bool {
    settings.notices.links != Level::Never
}

//! Says where a link went, in a notice and in the menu. From both the user can
//! send the link to another browser as well, or change the rule that chose the
//! place.
//!
//! The notice comes after the browser was started, and nothing waits for it.
//! Links that come at the same moment share one. The menu has the last links
//! whatever the settings say about notices.

use viareto_core::event::Reason;
use viareto_core::route::{Closed, Deed, Picked};
use viareto_core::say;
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

    fn label(&self) -> String {
        match self {
            Origin::Rule(_) => say!("notice-edit-rule"),
            Origin::Rules => say!("notice-show-rules"),
            Origin::Apps => say!("notice-app-settings"),
        }
    }
}

fn buttons(links: &[Went], settings: &Settings) -> Vec<Button> {
    let origin = Origin::of(links, settings);
    let origin = origin.map(|origin| Button::new(ORIGIN, origin.label()));
    let elsewhere = Button::new(ELSEWHERE, say!("notice-elsewhere"));
    std::iter::once(elsewhere).chain(origin).collect()
}

/// The address, with what chose the place, and why it was this one of several
/// browsers.
fn sentence(link: &Went, address: String, platform: Platform) -> String {
    let picked = link.picked.as_ref();
    let picked = picked.filter(|picked| !matches!(picked, Picked::Asked { .. }));
    let picked = picked.map(ToString::to_string);
    match (&link.by, picked) {
        (Reason::Rule { name, .. }, None) => {
            say!("notice-by-rule", address = address, rule = name)
        }
        (Reason::Rule { name, .. }, Some(picked)) => say!(
            "notice-by-rule-picked",
            address = address,
            rule = name,
            picked = picked
        ),
        (Reason::Service { name, .. }, None) => {
            say!("notice-by-service", address = address, service = name)
        }
        (Reason::Service { name, .. }, Some(picked)) => say!(
            "notice-by-service-picked",
            address = address,
            service = name,
            picked = picked
        ),
        (Reason::Alternative { key }, None) => {
            let key = options::key_name(*key, platform);
            say!("notice-by-key", address = address, key = key)
        }
        (Reason::Alternative { key }, Some(picked)) => {
            let key = options::key_name(*key, platform);
            say!(
                "notice-by-key-picked",
                address = address,
                key = key,
                picked = picked
            )
        }
        (Reason::Chosen, None) => say!("notice-by-choice", address = address),
        (Reason::Chosen, Some(picked)) => {
            say!(
                "notice-by-choice-picked",
                address = address,
                picked = picked
            )
        }
        (Reason::Requested, None) => say!("notice-by-sender", address = address),
        (Reason::Requested, Some(picked)) => {
            say!(
                "notice-by-sender-picked",
                address = address,
                picked = picked
            )
        }
        (Reason::Primary | Reason::Extension | Reason::Fallback { .. }, None) => with_end(&address),
        (Reason::Primary | Reason::Extension | Reason::Fallback { .. }, Some(picked)) => {
            say!("notice-by-picked", address = address, picked = picked)
        }
    }
}

/// What happened to a link and what chose that, for the menu.
fn heading(link: &Went, platform: Platform) -> Option<String> {
    Some(match (&link.by, link.deed) {
        // Only a rule does something else than to open a link.
        (Reason::Rule { name, .. }, Some(Deed::Dropped)) => {
            say!("recent-dropped-by-rule", rule = name)
        }
        (Reason::Rule { name, .. }, Some(Deed::Copied)) => {
            say!("recent-copied-by-rule", rule = name)
        }
        (Reason::Rule { name, .. }, None) => say!("recent-opened-by-rule", rule = name),
        (Reason::Service { name, .. }, _) => say!("recent-opened-by-service", service = name),
        (Reason::Alternative { key }, _) => {
            say!(
                "recent-opened-by-key",
                key = options::key_name(*key, platform)
            )
        }
        (Reason::Chosen, _) => say!("recent-opened-by-choice"),
        (Reason::Requested, _) => say!("recent-opened-by-sender"),
        (Reason::Primary | Reason::Extension | Reason::Fallback { .. }, _) => return None,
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
            sentences.push(sentence(link, address, platform));
            sentences.extend(link.problem.as_deref().map(with_end));
            match (&link.place, &link.problem) {
                (Some(place), Some(_)) => say!("notice-opened-instead", place = place),
                (Some(place), None) => say!("notice-opened", place = place),
                (None, _) => match link.deed {
                    Some(Deed::Dropped) => say!("notice-dropped"),
                    Some(Deed::Copied) => say!("notice-copied"),
                    None => say!("notice-failed"),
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
            if copied > 0 {
                sentences.push(say!("notice-count-copied", count = copied));
            }
            if dropped > 0 {
                sentences.push(say!("notice-count-dropped", count = dropped));
            }
            match (places.as_slice(), problems.as_slice()) {
                _ if dropped == links.len() => say!("notice-all-dropped", count = dropped),
                _ if copied == links.len() => say!("notice-all-copied", count = copied),
                ([(place, count)], []) if dropped + copied == 0 => {
                    say!("notice-all-in-one", count = *count, place = *place)
                }
                (places, _) => {
                    let places = places
                        .iter()
                        .map(|(place, count)| say!("notice-place", count = *count, place = *place));
                    let places: Vec<String> = places.collect();
                    if !places.is_empty() {
                        let places = places.join(&say!("notice-list-comma"));
                        sentences.push(say!("notice-places", places = places));
                    }
                    match (failed.len(), links.len()) {
                        (0, all) if dropped + copied == 0 => say!("notice-all-opened", count = all),
                        (0, all) => {
                            say!(
                                "notice-some-opened",
                                count = all - dropped - copied,
                                all = all
                            )
                        }
                        (failed, all) if failed == all => say!("notice-all-failed", all = all),
                        (failed, all) => {
                            say!("notice-some-failed", failed = failed, all = all)
                        }
                    }
                }
            }
        }
    };
    if is_open {
        sentences.push(match links {
            [_] => say!("notice-stays-one"),
            _ => say!("notice-stays-many"),
        });
    }
    (title, sentences.join(" "))
}

fn notice(kind: Kind, links: &[Went], settings: &Settings, platform: Platform) -> Notice {
    let (title, text) = words(links, settings, platform);
    Notice {
        action: say!("notice-show"),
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
    buttons.push(Button::new(menu::CLOSE, say!("notice-close")).role(ButtonRole::Cancel));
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
            Some(place) => say!("recent-opened", address = address, place = place),
            None => match link.deed {
                Some(Deed::Dropped) => say!("recent-dropped", address = address),
                Some(Deed::Copied) => say!("recent-copied", address = address),
                None => say!("recent-failed", address = address),
            },
        };
        let why = link.problem.clone().or_else(|| heading(link, platform));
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
            label: say!("recent-links"),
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

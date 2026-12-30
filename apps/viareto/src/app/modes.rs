//! The modes of the user: their page in the settings, the sheet that edits
//! one, and their part of the menu. Without a mode of the user there is only
//! the page, which can add the first one.

use std::time::{Duration, SystemTime};

use viareto_core::choice::Choice as Listed;
use viareto_core::feature::Platform;
use viareto_core::modes::{
    DEFAULT, InForce, Mode, Period, TimeOfDay, Weekday, Why, default_name, from_millis, millis,
    shown,
};
use viareto_core::ports::{Calendar, Zone};
use viareto_core::say;
use viareto_core::settings::Settings;
use viareto_core::target::Target;
use viareto_ui_model::{
    Alert, Button, ButtonRole, Change, Choice, Command, Control, Entry, Icon, Item, Items, Key,
    Notice, Reorder, Row, Section, Sheet, Submenu, Symbol, TextField, TextKind, Time, Tone,
};

use super::place::{self, short};
use super::several;
use crate::work::Seen;

pub const MODES: &str = "modes";
pub const LIST: &str = "mode-list";
/// The mode in force, on the page and in the menu.
const NOW: &str = "mode";
const FOLLOW: &str = "mode-follow";
const ADD: &str = "mode-add";
const EDIT: &str = "mode-edit";
const EDIT_ONE: &str = "edit";

/// The entries for a browser that opens links for a while.
const WHILE: &str = "while";
const MORE: &str = "while/more";
const END: &str = "while/end";
const PROMPT: &str = "prompt";
/// The minutes that the menu offers, and what the user reads there.
const WHILES: [u64; 2] = [30, 120];
/// What one press adds.
const MORE_MINUTES: u64 = 30;

// The sheet for one mode.
const NAME: &str = "mode-name";
const PRIMARY: &str = "mode-primary";
const ALTERNATIVE: &str = "mode-alternative";
const FOCUS_SESSION: &str = "mode-focus-session";
const PERIOD: &str = "mode-period";
const ADD_PERIOD: &str = "mode-add-period";
const DAYS: &str = "days";
const DAY: &str = "day";
const FROM: &str = "from";
const TO: &str = "to";
const REMOVE: &str = "remove";
const SAVE: &str = "mode-save";
/// The choice for the browser of the default mode.
const SAME: &str = "same";

// The question about the rules of a mode that goes.
const KEEP_RULES: &str = "mode-keep-rules";
const DELETE_RULES: &str = "mode-delete-rules";

const CANCEL: &str = super::options::CANCEL;

/// The moment that a description is for.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub at: SystemTime,
    pub calendar: &'a dyn Calendar,
    pub zone: &'a dyn Zone,
}

impl Moment<'_> {
    pub fn in_force(self, settings: &Settings) -> InForce<'_> {
        settings.in_force(self.at, self.zone)
    }

    /// A time in the next days, such as "18:00" or "Monday 09:00".
    pub(super) fn time(self, end: SystemTime) -> String {
        let time = self.calendar.time(end, false);
        let (today, _) = shown(self.at, self.zone);
        let (day, _) = shown(end, self.zone);
        let wait = end.duration_since(self.at).unwrap_or_default();
        if day == today && wait < Duration::from_secs(24 * 3600) {
            time
        } else {
            say!("mode-day-time", day = weekday(day), time = time)
        }
    }
}

/// What the user wants of the modes. The application knows the moment that
/// it needs for this.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Switch(String),
    /// The schedule decides again.
    Follow,
    /// This browser opens links for some minutes.
    Lend(Target, u64),
    /// The browser that does so stays for some minutes more.
    Extend(u64),
    /// The usual browser is back.
    End,
}

fn has_schedule(settings: &Settings) -> bool {
    settings.modes.iter().any(|mode| !mode.schedule.is_empty())
}

/// Why it is this mode, and until when. `None` when there is nothing to say.
fn reason(
    settings: &Settings,
    now: &InForce<'_>,
    moment: Moment<'_>,
    in_settings: bool,
) -> Option<String> {
    let until = now.mode.until.map(|end| moment.time(end));
    let next = || Some(settings.scheduled_mode(now.mode.until?, moment.zone));
    Some(match (now.mode.why, until) {
        (Why::Nothing, _) | (Why::Chosen, None) => return None,
        (Why::Chosen, Some(until)) if in_settings => {
            say!("mode-chosen", time = until, next = next()?)
        }
        (Why::Schedule, Some(until)) if in_settings => {
            say!("mode-schedule-until", time = until, next = next()?)
        }
        (Why::Schedule, None) if in_settings => say!("mode-scheduled"),
        (Why::Focus, _) if in_settings => say!("mode-focus"),
        (Why::Chosen, Some(until)) => say!("menu-mode-chosen", time = until, next = next()?),
        (Why::Schedule, Some(until)) => say!("menu-mode-schedule", time = until, next = next()?),
        (Why::Schedule, None) => say!("menu-mode-schedule-only"),
        (Why::Focus, _) => say!("menu-mode-focus"),
    })
}

/// How long a browser stays that opens links for a while, in minutes.
fn left(until: SystemTime, at: SystemTime) -> u64 {
    let seconds = until.duration_since(at).unwrap_or_default().as_secs();
    seconds.div_ceil(60).max(1)
}

/// The browser that opens links for a while, and until when.
pub(super) fn for_a_while(
    settings: &Settings,
    seen: &Seen,
    moment: Moment<'_>,
) -> Option<(String, SystemTime)> {
    let for_now = settings.for_now(moment.at)?;
    let name = short(&place::stored(&for_now.target, seen).name, 60);
    Some((name, from_millis(for_now.until)))
}

/// What the menu says about them, below the browsers.
pub fn entries(
    settings: &Settings,
    seen: &Seen,
    now: &InForce<'_>,
    choices: &[Listed],
    moment: Moment<'_>,
) -> Vec<Entry> {
    let mut entries = Vec::new();
    if settings.is_locked("primary") {
        // Nobody can put another browser in its place.
    } else if let Some((name, until)) = for_a_while(settings, seen, moment) {
        entries.push(Entry::Separator);
        entries.push(Entry::Heading(say!(
            "menu-while",
            browser = name,
            time = moment.time(until),
            minutes = left(until, moment.at)
        )));
        let more = say!("menu-while-more", minutes = MORE_MINUTES);
        entries.push(Command::new(MORE, more).into());
        entries.push(Command::new(END, say!("menu-while-end")).into());
    } else if !settings.modes.is_empty() {
        entries.push(submenu(
            say!("menu-for-a-while"),
            for_minutes(settings, choices),
        ));
    }
    if settings.modes.is_empty() {
        return entries;
    }
    let names = settings.mode_names().map(|(id, name)| {
        let is_now = id == now.mode.id;
        let entry = Command::new(Key::from(NOW).part(id), short(name, 60));
        entry.checked(is_now).into()
    });
    let mut modes: Vec<Entry> = names.collect();
    if let Some(reason) = reason(settings, now, moment, false) {
        modes.push(Entry::Separator);
        modes.push(Entry::Heading(reason));
    }
    if has_schedule(settings) && matches!(now.mode.why, Why::Chosen | Why::Focus) {
        modes.push(Command::new(FOLLOW, say!("menu-mode-follow")).into());
    }
    let label = say!("menu-mode", mode = short(&now.mode.name, 60));
    entries.push(Entry::Separator);
    entries.push(submenu(label, modes));
    entries
}

fn submenu(label: impl Into<String>, entries: Vec<Entry>) -> Entry {
    Entry::Submenu(Submenu {
        label: label.into(),
        icon: None,
        enabled: true,
        entries,
    })
}

fn for_minutes(settings: &Settings, choices: &[Listed]) -> Vec<Entry> {
    let each = WHILES.into_iter().map(|minutes| {
        let label = match minutes % 60 {
            0 => say!("menu-while-hours", hours = minutes / 60),
            _ => say!("menu-while-minutes", minutes = minutes),
        };
        let own = Key::from(WHILE).part(&minutes.to_string());
        let browsers = choices.iter().map(|choice| {
            let entry = Command::new(own.part(&place::key(&choice.place)), &choice.name)
                .icon(place::icon(&choice.place));
            entry
                .badge(place::chosen_badge(&choice.place, settings))
                .into()
        });
        let ask = Command::new(own.part(PROMPT), say!("menu-ask")).icon(Icon::Symbol(Symbol::Ask));
        submenu(label, browsers.chain([ask.into()]).collect())
    });
    each.collect()
}

/// What an entry of the menu means, or a control on the page.
pub fn wish(key: &Key, choices: &[Listed]) -> Option<Wish> {
    match key.as_str() {
        FOLLOW => return Some(Wish::Follow),
        MORE => return Some(Wish::Extend(MORE_MINUTES)),
        END => return Some(Wish::End),
        _ => {}
    }
    let (group, rest) = key.as_str().split_once('/')?;
    if group == NOW {
        return Some(Wish::Switch(rest.to_owned()));
    }
    let (minutes, wanted) = rest.split_once('/').filter(|_| group == WHILE)?;
    let target = match wanted {
        PROMPT => Target::Prompt,
        _ => {
            let mut choices = choices.iter();
            let choice = choices.find(|choice| place::key(&choice.place) == wanted)?;
            choice.place.target()
        }
    };
    Some(Wish::Lend(target, minutes.parse().ok()?))
}

/// What a link opens in now, when that is not the primary browser of the
/// default mode. For the end of a help text on the page Browsers.
pub fn instead(settings: &Settings, seen: &Seen, moment: Moment<'_>) -> Option<String> {
    if let Some(for_now) = settings.for_now(moment.at) {
        let until = moment.time(from_millis(for_now.until));
        let name = phrase(&for_now.target, seen);
        return Some(say!("mode-instead-until", time = until, browser = name));
    }
    if let Some(lent) = settings.lent() {
        let name = phrase(lent, seen);
        return Some(say!("mode-instead-focus", browser = name));
    }
    let now = moment.in_force(settings);
    let own = settings.mode(&now.mode.id)?;
    let (mode, name) = (short(&own.name, 60), phrase(own.primary.as_ref()?, seen));
    Some(say!("mode-instead", mode = mode, browser = name))
}

/// A destination inside a sentence.
fn phrase(target: &Target, seen: &Seen) -> String {
    if *target == Target::Prompt {
        return say!("picker-phrase");
    }
    match target.several() {
        Some((way, _)) => several::phrase(way),
        None => short(&place::stored(target, seen).name, 60),
    }
}

/// Says which mode it is now, to somebody who looks at another app.
pub fn notice(settings: &Settings, seen: &Seen, moment: Moment<'_>) -> Notice {
    let now = moment.in_force(settings);
    let text = match now.primary {
        Some(Target::Prompt) => say!("mode-notice-asks"),
        Some(target) => say!("mode-notice-opens", browser = phrase(target, seen)),
        None => String::new(),
    };
    Notice {
        action: say!("notice-show"),
        key: NOW.into(),
        title: say!("menu-mode", mode = short(&now.mode.name, 60)),
        text,
        buttons: Vec::new(),
    }
}

// The page.

fn mode_key(id: &str) -> Key {
    let id = id.replace('%', "%25").replace('/', "%2F");
    Key::new(format!("own-mode:{id}"))
}

fn find<'a>(settings: &'a Settings, key: &Key, part: Option<&str>) -> Option<&'a Mode> {
    settings.modes.iter().find(|mode| match part {
        Some(part) => mode_key(&mode.id).part(part) == *key,
        None => mode_key(&mode.id) == *key,
    })
}

pub fn describe(
    settings: &Settings,
    seen: &Seen,
    mut selected: Vec<Key>,
    platform: Platform,
    moment: Moment<'_>,
) -> Vec<Section> {
    selected.retain(|key| find(settings, key, None).is_some());
    let mut sections = Vec::new();
    if !settings.modes.is_empty() {
        sections.push(in_force(settings, moment));
    }
    let list = Row::new(
        LIST,
        say!("modes"),
        Control::Items(Items {
            items: settings
                .modes
                .iter()
                .map(|mode| line(mode, settings, seen, moment))
                .collect(),
            empty: say!("modes-none"),
            remove: Some(say!("delete")),
            reorder: Some(Reorder {
                row_buttons: false,
                up: say!("move-up"),
                down: say!("move-down"),
            }),
            buttons: vec![
                Button::new(ADD, say!("add-more")).icon(Icon::Symbol(Symbol::Add)),
                Button::new(EDIT, say!("edit"))
                    .icon(Icon::Symbol(Symbol::Edit))
                    .enabled(selected.len() == 1),
            ],
            selected,
        }),
    )
    .words(&say!("modes-search"));
    let section = Section::new(vec![list]).title(say!("modes"));
    sections.push(match settings.modes.len() {
        0 => section,
        _ => section.note(match platform {
            Platform::Macos => say!("modes-note-option", mode = default_name()),
            Platform::Windows | Platform::Linux => say!("modes-note-alt", mode = default_name()),
        }),
    });
    sections
}

fn in_force(settings: &Settings, moment: Moment<'_>) -> Section {
    let now = moment.in_force(settings);
    let options = settings.mode_names();
    let options = options.map(|(id, name)| Choice::new(Key::from(NOW).part(id), short(name, 60)));
    let control = Control::Choice {
        options: options.collect(),
        chosen: Some(Key::from(NOW).part(&now.mode.id)),
    };
    let row = Row::new(NOW, say!("mode-now"), control).words(&say!("mode-now-search"));
    let mut rows = vec![match reason(settings, &now, moment, true) {
        Some(reason) => row.help(reason),
        None => row,
    }];
    if has_schedule(settings) && matches!(now.mode.why, Why::Chosen | Why::Focus) {
        let button = Button::new(FOLLOW, say!("menu-mode-follow"));
        let control = Control::Buttons(vec![button]);
        rows.push(Row::new("mode-schedule", say!("mode-schedule"), control));
    }
    Section::new(rows)
}

fn line(mode: &Mode, settings: &Settings, seen: &Seen, moment: Moment<'_>) -> Item {
    let key = mode_key(&mode.id);
    let mut item = Item::new(key.clone(), short(&mode.name, 80));
    let target = mode.primary.as_ref().or(settings.primary.as_ref());
    let stored = target.map(|target| place::stored(target, seen));
    let mut parts = Vec::new();
    item.icon = Some(Icon::Symbol(Symbol::Mode));
    if let Some(stored) = stored {
        parts.push(short(&stored.name, 60));
        item.icon = stored.icon.or(item.icon);
        item.badge = stored.badge;
        item.problem = stored.problem.filter(|_| mode.primary.is_some());
    }
    parts.extend(mode.schedule.iter().map(|period| words(period, moment)));
    item.detail = (!parts.is_empty()).then(|| parts.join(" · "));
    item.menu = vec![Command::new(key.part(EDIT_ONE), say!("edit")).into()];
    item
}

/// A period in words, such as "Monday to Friday, 09:00 to 17:00".
fn words(period: &Period, moment: Moment<'_>) -> String {
    let time = |time: TimeOfDay| written(time, moment);
    let (from, to) = (time(period.from), time(period.to));
    say!(
        "mode-period",
        days = days(&period.days),
        from = from,
        to = to
    )
}

/// A time of day the way the user writes it. The calendar writes only real
/// moments, so this looks for one at which the clocks show this time.
pub(super) fn written(time: TimeOfDay, moment: Moment<'_>) -> String {
    let now = i64::try_from(millis(moment.at) / 1000).unwrap_or_default();
    let on = |day: i64| {
        let shown = now - now.rem_euclid(DAY_SECONDS) + day * DAY_SECONDS;
        let shown = shown + i64::from(time.minutes()) * 60;
        let nearly = shown - moment.zone.offset(now);
        let second = shown - moment.zone.offset(nearly);
        SystemTime::UNIX_EPOCH + Duration::from_secs(second.try_into().unwrap_or_default())
    };
    // On the day of a change the clocks can jump over it.
    let fits = |at: &SystemTime| shown(*at, moment.zone).1 == time;
    let at = [0, 1].map(on).into_iter().find(fits);
    at.map_or_else(|| time.to_string(), |at| moment.calendar.time(at, false))
}

const DAY_SECONDS: i64 = 24 * 60 * 60;

const WORK_DAYS: [Weekday; 5] = [
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
    Weekday::Thursday,
    Weekday::Friday,
];
const WEEKEND: [Weekday; 2] = [Weekday::Saturday, Weekday::Sunday];

/// The days that are usual together, with the key of the choice.
const USUAL: [(&str, super::Label, &[Weekday]); 3] = [
    ("work-days", || say!("days-work"), &WORK_DAYS),
    ("weekend", || say!("days-weekend"), &WEEKEND),
    ("every-day", || say!("days-all"), &Weekday::ALL),
];
const SOME_DAYS: &str = "some-days";

fn usual(days: &[Weekday]) -> Option<(&'static str, String)> {
    let has_all = |all: &[Weekday]| {
        Weekday::ALL
            .iter()
            .all(|day| all.contains(day) == days.contains(day))
    };
    let mut usual = USUAL.into_iter();
    let (key, name, _) = usual.find(|(_, _, all)| has_all(all))?;
    Some((key, name()))
}

/// Weekday::name stays the stable key of a switch.
fn weekday(day: Weekday) -> String {
    match day {
        Weekday::Monday => say!("day-monday"),
        Weekday::Tuesday => say!("day-tuesday"),
        Weekday::Wednesday => say!("day-wednesday"),
        Weekday::Thursday => say!("day-thursday"),
        Weekday::Friday => say!("day-friday"),
        Weekday::Saturday => say!("day-saturday"),
        Weekday::Sunday => say!("day-sunday"),
    }
}

fn days(days: &[Weekday]) -> String {
    if let Some((_, name)) = usual(days) {
        return name;
    }
    let names = Weekday::ALL.into_iter().filter(|day| days.contains(day));
    let names: Vec<String> = names.map(weekday).collect();
    match names.as_slice() {
        [] => say!("days-never"),
        [name] => name.clone(),
        [names @ .., last] => {
            [names.join(&say!("list-comma")).as_str(), last.as_str()].join(&say!("list-and"))
        }
    }
}

/// What the user did on the page.
pub enum Used {
    /// Opens the sheet for this mode, or for a new one.
    Edit(Box<Draft>),
    /// Asks what happens to the rules of these modes.
    Ask(Gone),
    Wish(Wish),
    Change(super::options::Edit),
}

/// `None` when the control belongs to something else.
pub fn used(key: &Key, change: &Change, selected: &[Key], settings: &Settings) -> Option<Used> {
    let edit = |mode: &Mode| Some(Used::Edit(Box::new(Draft::of(mode.clone()))));
    match change {
        Change::Pressed(_) => match key.as_str() {
            FOLLOW => Some(Used::Wish(Wish::Follow)),
            ADD => Some(Used::Edit(Box::new(Draft::of(Mode::default())))),
            EDIT => edit(find(settings, selected.first()?, None)?),
            _ => edit(find(settings, key, Some(EDIT_ONE))?),
        },
        Change::Opened(item) if key.as_str() == LIST => edit(find(settings, item, None)?),
        Change::Chosen(chosen) if key.as_str() == NOW => Some(Used::Wish(wish(chosen, &[])?)),
        Change::Removed(keys) if key.as_str() == LIST => {
            let modes = keys.iter().filter_map(|key| find(settings, key, None));
            let ids: Vec<String> = modes.map(|mode| mode.id.clone()).collect();
            let gone = Gone {
                rules: settings.rules_only_in(&ids),
                ids,
            };
            Some(match gone.rules {
                0 => Used::Change(gone.remove(true)),
                _ => Used::Ask(gone),
            })
        }
        Change::Moved { item, before } if key.as_str() == LIST => {
            let id = find(settings, item, None)?.id.clone();
            let before = before.as_ref().and_then(|key| find(settings, key, None));
            let before = before.map(|mode| mode.id.clone());
            Some(Used::Change(Box::new(move |settings| {
                settings.move_mode(&id, before.as_deref());
            })))
        }
        _ => None,
    }
}

// The question about rules.

/// Modes that the user deletes.
#[derive(Clone, Debug, PartialEq)]
pub struct Gone {
    ids: Vec<String>,
    /// How many rules no other mode has.
    rules: usize,
}

impl Gone {
    pub fn remove(self, keep_rules: bool) -> super::options::Edit {
        Box::new(move |settings| {
            for id in &self.ids {
                settings.remove_mode(id, keep_rules);
            }
        })
    }

    /// Whether the rules stay, if this is one of the answers.
    pub fn answered(key: &str) -> Option<bool> {
        match key {
            KEEP_RULES => Some(true),
            DELETE_RULES => Some(false),
            _ => None,
        }
    }

    pub fn alert(&self, settings: &Settings) -> Alert {
        let names = self.ids.iter().filter_map(|id| settings.mode_name(id));
        let names: Vec<String> = names.map(|name| short(name, 60)).collect();
        let title = match names.as_slice() {
            [one] => say!("mode-delete-title", mode = one),
            all => {
                let quoted: Vec<String> = all
                    .iter()
                    .map(|name| say!("mode-delete-name", mode = name))
                    .collect();
                say!(
                    "mode-delete-title-many",
                    modes = quoted.join(&say!("list-and"))
                )
            }
        };
        let text = match names.len() {
            1 => say!("mode-delete-text", count = self.rules),
            _ => say!("mode-delete-text-many", count = self.rules),
        };
        let keep = say!("mode-delete-keep", count = self.rules);
        let delete = say!("mode-delete-too", count = self.rules);
        Alert {
            title,
            text,
            tone: Tone::Warning,
            buttons: vec![
                Button::new(KEEP_RULES, keep).role(ButtonRole::Default),
                Button::new(DELETE_RULES, delete).role(ButtonRole::Destructive),
                Button::new(CANCEL, say!("cancel")).role(ButtonRole::Cancel),
            ],
        }
    }
}

// The sheet for one mode.

/// A mode while the user edits it. A new one has no identity yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    mode: Mode,
    /// The periods whose days the user picks one by one.
    single_days: Vec<bool>,
    /// The user has tried to save, so what is missing is a problem now.
    tried: bool,
    selected: [Vec<Key>; 2],
}

/// What the sheet wants after a change.
pub enum Edited {
    Nothing,
    Save(super::options::Edit),
}

impl Draft {
    fn of(mode: Mode) -> Draft {
        let single = |period: &Period| usual(&period.days).is_none();
        Draft {
            single_days: mode.schedule.iter().map(single).collect(),
            mode,
            tried: false,
            selected: Default::default(),
        }
    }

    /// The destinations, to look for their apps.
    pub fn targets(&self) -> impl Iterator<Item = &Target> {
        self.mode.primary.iter().chain(&self.mode.alternative)
    }

    fn name_problem(&self, settings: &Settings) -> Option<String> {
        let name = self.mode.name.trim();
        if name.is_empty() {
            return self.tried.then(|| say!("mode-name-missing"));
        }
        let same = settings.mode_named(name);
        same.filter(|id| *id != self.mode.id)
            .map(|_| say!("mode-name-taken"))
    }

    pub fn sheet(&self, settings: &Settings, seen: &Seen) -> Sheet {
        let list = seen.destinations(settings);
        let mut name = Row::new(
            NAME,
            say!("name"),
            Control::Text(TextField {
                text: self.mode.name.clone(),
                example: say!("mode-name-example"),
                kind: TextKind::Line,
            }),
        );
        name.problem = self.name_problem(settings);
        let mut rows = vec![name];
        let help = say!("primary-help");
        rows.extend(self.browser(0, say!("primary-browser"), help, &list, seen));
        if seen.access.keys_unknown.is_none() {
            let help = say!("mode-alternative-help");
            rows.extend(self.browser(1, say!("alternative-browser"), help, &list, seen));
        }
        let mut sections = vec![Section::new(rows)];
        let periods = self.mode.schedule.iter().zip(&self.single_days);
        sections.extend(periods.enumerate().map(|(at, (period, single))| {
            let section = self.period(at, period, *single);
            match at {
                0 => section.title(say!("mode-schedule")),
                _ => section,
            }
        }));
        let add = Button::new(ADD_PERIOD, say!("mode-time-add")).icon(Icon::Symbol(Symbol::Add));
        let add = Row::new(
            "mode-schedule-add",
            match self.mode.schedule.is_empty() {
                true => say!("mode-schedule"),
                false => say!("mode-time-more"),
            },
            Control::Buttons(vec![add]),
        )
        .help(say!("mode-schedule-help"));
        let mut last = vec![add];
        if seen.has_focus_sessions {
            let control = Control::Switch(self.mode.focus_session);
            last.push(
                Row::new(FOCUS_SESSION, say!("mode-focus-session"), control)
                    .help(say!("mode-focus-session-help")),
            );
        }
        sections.push(Section::new(last));
        Sheet {
            title: match self.mode.id.is_empty() {
                true => say!("mode-new"),
                false => say!("mode-edit"),
            },
            sections,
            buttons: vec![
                Button::new(CANCEL, say!("cancel")).role(ButtonRole::Cancel),
                Button::new(SAVE, say!("save")).role(ButtonRole::Default),
            ],
        }
    }

    fn target(&self, which: usize) -> Option<&Target> {
        match which {
            0 => self.mode.primary.as_ref(),
            _ => self.mode.alternative.as_ref(),
        }
    }

    fn set_target(&mut self, which: usize, target: Option<Target>) {
        match which {
            0 => self.mode.primary = target,
            _ => self.mode.alternative = target,
        }
    }

    fn browser(
        &self,
        which: usize,
        label: String,
        help: String,
        list: &[Listed],
        seen: &Seen,
    ) -> Vec<Row> {
        let target = self.target(which);
        let (mut options, chosen) = several::choices(list, target, seen);
        let same = say!("mode-same", mode = default_name());
        options.insert(0, Choice::new(SAME, same));
        let control = Control::Choice {
            options,
            chosen: chosen.or_else(|| Some(SAME.into())),
        };
        let mut row = Row::new(FIELDS[which].0, label, control).help(help);
        row.problem = target.and_then(|target| place::stored(target, seen).problem);
        let mut rows = vec![row];
        if let Some(target) = target {
            let field = field(which, target);
            rows.extend(several::rows(
                field,
                list,
                self.selected[which].clone(),
                seen,
            ));
        }
        rows
    }

    fn period(&self, at: usize, period: &Period, single: bool) -> Section {
        let own = Key::from(PERIOD).part(&at.to_string());
        let chosen = match usual(&period.days).filter(|_| !single) {
            Some((key, _)) => key,
            None => SOME_DAYS,
        };
        let mut options: Vec<Choice> = USUAL
            .iter()
            .map(|(key, name, _)| Choice::new(*key, name()))
            .collect();
        options.push(Choice::new(SOME_DAYS, say!("days-some")));
        let mut row = Row::new(
            own.part(DAYS),
            say!("days"),
            Control::Choice {
                options,
                chosen: Some(chosen.into()),
            },
        );
        if self.tried && period.days.is_empty() {
            row = row.problem(say!("days-missing"));
        }
        let mut rows = vec![row];
        if chosen == SOME_DAYS {
            rows.extend(Weekday::ALL.map(|day| {
                let control = Control::Switch(period.days.contains(&day));
                Row::new(own.part(DAY).part(day.name()), weekday(day), control)
            }));
        }
        let from = Control::Time(time(period.from));
        rows.push(Row::new(own.part(FROM), say!("time-from"), from));
        let to = Row::new(
            own.part(TO),
            say!("time-to"),
            Control::Time(time(period.to)),
        );
        rows.push(match period.to > period.from {
            true => to,
            false => to.help(say!("time-next-day")),
        });
        let button = Button::new(own.part(REMOVE), say!("remove"));
        let control = Control::Buttons(vec![button]);
        rows.push(Row::new(own.part("this"), say!("mode-time-this"), control));
        Section::new(rows)
    }

    pub fn used(&mut self, key: &Key, change: &Change, settings: &Settings, seen: &Seen) -> Edited {
        let list = seen.destinations(settings);
        for which in 0..FIELDS.len() {
            let Some(target) = self.target(which) else {
                continue;
            };
            match several::used(field(which, target), &list, key, change) {
                Some(several::Used::Selected(keys)) => self.selected[which] = keys,
                Some(several::Used::Changed(target, keys)) => {
                    self.set_target(which, Some(target));
                    self.selected[which] = keys;
                }
                None => continue,
            }
            return Edited::Nothing;
        }
        match change {
            Change::Typed(text) if key.as_str() == NAME => text.clone_into(&mut self.mode.name),
            Change::Chosen(chosen) => {
                let mut fields = FIELDS.iter();
                match fields.position(|(field, _)| *field == key.as_str()) {
                    Some(which) if chosen.as_str() == SAME => self.set_target(which, None),
                    Some(which) => {
                        let old = self.target(which);
                        if let Some(target) = several::chosen(&list, chosen, old, which == 0) {
                            self.set_target(which, Some(target));
                            self.selected[which].clear();
                        }
                    }
                    None => self.change_period(key, change),
                }
            }
            Change::Switched(on) if key.as_str() == FOCUS_SESSION => self.mode.focus_session = *on,
            Change::Pressed(_) if key.as_str() == ADD_PERIOD => {
                self.mode.schedule.push(next_period(&self.mode.schedule));
                self.single_days.push(false);
            }
            Change::Pressed(_) if key.as_str() == SAVE => return self.save(settings),
            _ => self.change_period(key, change),
        }
        Edited::Nothing
    }

    fn change_period(&mut self, key: &Key, change: &Change) {
        let parts: Vec<&str> = key.as_str().split('/').collect();
        let [PERIOD, at, field, ref rest @ ..] = parts[..] else {
            return;
        };
        let Ok(at) = at.parse::<usize>() else { return };
        let Some(period) = self.mode.schedule.get_mut(at) else {
            return;
        };
        match (field, change) {
            (REMOVE, Change::Pressed(_)) => {
                self.mode.schedule.remove(at);
                self.single_days.remove(at);
            }
            (DAYS, Change::Chosen(chosen)) => {
                let mut usual = USUAL.iter();
                let usual = usual.find(|(key, ..)| *key == chosen.as_str());
                self.single_days[at] = usual.is_none();
                if let Some((_, _, days)) = usual {
                    period.days = days.to_vec();
                }
            }
            (DAY, Change::Switched(on)) => {
                let mut days = Weekday::ALL.into_iter();
                if let Some(day) = days.find(|day| rest == [day.name()]) {
                    period.days.retain(|other| *other != day);
                    if *on {
                        period.days.push(day);
                        period.days.sort_unstable();
                    }
                }
            }
            (FROM, Change::Timed(time)) => period.from = of_day(*time).unwrap_or(period.from),
            (TO, Change::Timed(time)) => period.to = of_day(*time).unwrap_or(period.to),
            _ => {}
        }
    }

    fn save(&mut self, settings: &Settings) -> Edited {
        self.tried = true;
        let has_days = |period: &Period| !period.days.is_empty();
        if self.name_problem(settings).is_some() || !self.mode.schedule.iter().all(has_days) {
            return Edited::Nothing;
        }
        let mut mode = self.mode.clone();
        mode.name = mode.name.trim().to_owned();
        Edited::Save(Box::new(move |settings| settings.put_mode(mode)))
    }
}

/// The two destinations of a mode: the key of the choice, and the name of the
/// list below it.
const FIELDS: [(&str, super::Label); 2] = [
    (PRIMARY, || say!("primary-browsers")),
    (ALTERNATIVE, || say!("alternative-browsers")),
];

fn field(which: usize, target: &Target) -> several::Field<'_> {
    let (key, label) = FIELDS[which];
    several::Field {
        key,
        label: label(),
        target,
        is_primary: which == 0,
    }
}

fn time(time: TimeOfDay) -> Time {
    let minutes = time.minutes();
    Time {
        hour: u8::try_from(minutes / 60).unwrap_or_default(),
        minute: u8::try_from(minutes % 60).unwrap_or_default(),
    }
}

fn of_day(time: Time) -> Option<TimeOfDay> {
    TimeOfDay::new(time.hour.into(), time.minute.into())
}

/// The usual hours of an office for the first one, and the same days for
/// another one, after the last.
fn next_period(schedule: &[Period]) -> Period {
    let hour = |hour| TimeOfDay::new(hour, 0).unwrap_or(TimeOfDay::MIDNIGHT);
    match schedule.last() {
        None => Period::new(&WORK_DAYS, hour(9), hour(17)),
        Some(last) => {
            let end = (last.to.minutes() / 60 + 1) % 24;
            Period::new(&last.days, last.to, hour(end))
        }
    }
}

/// The modes that a rule is limited to, for its line in the list. `None` for
/// a rule that applies in all of them, or in none that is there.
pub fn only_in(ids: &[String], own: &[Mode]) -> Option<String> {
    let own = own.iter().map(|mode| (&*mode.id, &*mode.name));
    let names = std::iter::once((DEFAULT, default_name())).chain(own);
    let names = names.filter(|(id, _)| ids.iter().any(|one| one == id));
    let names: Vec<String> = names.map(|(_, name)| short(name, 40)).collect();
    (!names.is_empty()).then(|| names.join(&say!("list-comma")))
}

/// The rows of the rule editor. Without a mode of the user there are none.
pub fn limits(ids: &[String], settings: &Settings) -> Option<Section> {
    if settings.modes.is_empty() {
        return None;
    }
    let is_on = |id: &str| ids.is_empty() || ids.iter().any(|own| own == id);
    let count = settings.mode_names().filter(|(id, _)| is_on(id)).count();
    let rows = settings.mode_names().map(|(id, name)| {
        let row = Row::new(
            Key::from(LIMIT).part(id),
            short(name, 60),
            Control::Switch(is_on(id)),
        );
        // A rule for no mode at all would be one that is off.
        row.enabled(count > 1 || !is_on(id))
    });
    let section = Section::new(rows.collect()).title(say!("modes"));
    Some(section.note(say!("rule-modes-note")))
}

const LIMIT: &str = "in-mode";

/// The modes of the rule after the user has turned one on or off. `None` when
/// the switch belongs to something else.
pub fn limited(key: &Key, on: bool, ids: &[String], settings: &Settings) -> Option<Vec<String>> {
    let (LIMIT, wanted) = key.as_str().split_once('/')? else {
        return None;
    };
    let all: Vec<&str> = settings.mode_names().map(|(id, _)| id).collect();
    let is_on = |id: &str| ids.is_empty() || ids.iter().any(|own| own == id);
    let chosen = all.iter().copied().filter(|id| match *id == wanted {
        true => on,
        false => is_on(id),
    });
    let chosen: Vec<String> = chosen.map(str::to_owned).collect();
    // All of them is no limit, so a mode that comes later is included.
    Some(match chosen.len() == all.len() {
        true => Vec::new(),
        false => chosen,
    })
}

//! Modes such as Work and Personal. Each has its own primary and alternative
//! browser, and a rule can be limited to some of them.
//!
//! Exactly one mode is in force. The settings outside the modes belong to the
//! default one, which is always there. The user switches, or a schedule does,
//! or a focus of the system. `docs/modes.md` describes it for users.
//!
//! Nothing here keeps time: the mode is found from the settings and the
//! moment, so a link gets the right one also after a sleep or a restart.

use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::ports::Zone;
use crate::rules::Rule;
use crate::say;
use crate::settings::Settings;
use crate::shortcuts::Command;
use crate::target::{Extra, Target};

/// The identity of the mode that is always there.
pub const DEFAULT: &str = "default";
/// The name shown to the user. The identity stays `default` in every language.
pub fn default_name() -> &'static str {
    crate::word!("mode-default")
}

const MINUTE: i64 = 60;
const DAY: i64 = 24 * 60 * MINUTE;
const WEEK: i64 = 7;

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Weekday::Monday => "Monday",
            Weekday::Tuesday => "Tuesday",
            Weekday::Wednesday => "Wednesday",
            Weekday::Thursday => "Thursday",
            Weekday::Friday => "Friday",
            Weekday::Saturday => "Saturday",
            Weekday::Sunday => "Sunday",
        }
    }

    /// `day` counts from 1 January 1970, which was a Thursday.
    fn of(day: i64) -> Weekday {
        let index = usize::try_from((day + 3).rem_euclid(WEEK)).unwrap_or_default();
        Weekday::ALL[index]
    }
}

/// A time of day to the minute, written as `09:00`.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay(u16);

impl TimeOfDay {
    pub const MIDNIGHT: TimeOfDay = TimeOfDay(0);

    /// `None` when a day has no such time.
    pub const fn new(hour: u16, minute: u16) -> Option<TimeOfDay> {
        if hour < 24 && minute < 60 {
            Some(TimeOfDay(hour * 60 + minute))
        } else {
            None
        }
    }

    pub fn parse(text: &str) -> Option<TimeOfDay> {
        let (hour, minute) = text.trim().split_once(':')?;
        let number = |text: &str| {
            let is_short = matches!(text.len(), 1 | 2) && text.bytes().all(|b| b.is_ascii_digit());
            is_short.then(|| text.parse().ok()).flatten()
        };
        TimeOfDay::new(number(hour)?, number(minute)?)
    }

    /// Minutes since midnight.
    pub const fn minutes(self) -> u16 {
        self.0
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:02}:{:02}", self.0 / 60, self.0 % 60)
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> String {
        time.to_string()
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;

    fn try_from(text: String) -> Result<TimeOfDay, String> {
        TimeOfDay::parse(&text).ok_or_else(|| say!("settings-not-time", text = format!("{text:?}")))
    }
}

/// When a mode is in force by itself. A period that ends at the time of its
/// start or before it goes on until the next day.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Period {
    /// The days on which it starts.
    pub days: Vec<Weekday>,
    pub from: TimeOfDay,
    pub to: TimeOfDay,
    #[serde(flatten)]
    pub extra: Extra,
}

impl Period {
    pub fn new(days: &[Weekday], from: TimeOfDay, to: TimeOfDay) -> Period {
        Period {
            days: days.to_vec(),
            from,
            to,
            extra: Extra::new(),
        }
    }

    /// The seconds from the start to the end of the one that starts on this
    /// day, if one does.
    fn on(&self, day: i64, zone: &dyn Zone) -> Option<(i64, i64)> {
        if !self.days.contains(&Weekday::of(day)) {
            return None;
        }
        let last = if self.to > self.from { day } else { day + 1 };
        Some((
            first_second(day, self.from, zone),
            first_second(last, self.to, zone),
        ))
    }
}

/// A mode of the user.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Mode {
    pub id: String,
    pub name: String,
    /// `None` for the one of the default mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<Target>,
    /// As `primary`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alternative: Option<Target>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedule: Vec<Period>,
    /// A focus session of Windows brings this mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub focus_session: bool,
    #[serde(flatten)]
    pub extra: Extra,
}

/// The mode that the user switched to. It stays until the schedule changes
/// the mode the next time.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Switched {
    pub mode: String,
    /// In milliseconds since 1970.
    pub at: u64,
    #[serde(flatten)]
    pub extra: Extra,
}

/// A primary browser for a while, in every mode.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ForNow {
    pub target: Target,
    /// In milliseconds since 1970.
    pub until: u64,
    #[serde(flatten)]
    pub extra: Extra,
}

/// Why it is this mode.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Why {
    /// Nobody has chosen another one, and none has a schedule.
    Nothing,
    /// The user switched to it.
    Chosen,
    Schedule,
    Focus,
}

/// The mode in force.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Current {
    pub id: String,
    pub name: String,
    pub why: Why,
    /// When the schedule brings another one.
    pub until: Option<SystemTime>,
}

pub fn millis(at: SystemTime) -> u64 {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
}

/// A file that was edited by hand can have a number that is no time of this
/// system. That is long ago, so nothing waits for it.
pub fn from_millis(millis: u64) -> SystemTime {
    let time = UNIX_EPOCH.checked_add(Duration::from_millis(millis));
    time.unwrap_or(UNIX_EPOCH)
}

/// The day and the time that the clocks of the user show.
pub fn shown(at: SystemTime, zone: &dyn Zone) -> (Weekday, TimeOfDay) {
    let second = seconds(at);
    let shown = second + zone.offset(second);
    let minute = shown.rem_euclid(DAY) / MINUTE;
    let minute = u16::try_from(minute).unwrap_or_default();
    (Weekday::of(shown.div_euclid(DAY)), TimeOfDay(minute))
}

fn seconds(at: SystemTime) -> i64 {
    i64::try_from(millis(at) / 1000).unwrap_or(i64::MAX)
}

fn from_seconds(seconds: i64) -> SystemTime {
    let seconds: u64 = seconds.try_into().unwrap_or_default();
    from_millis(seconds.saturating_mul(1000))
}

/// The first second at which the clocks of the user show this time of this
/// day or a later one. When clocks go back, the time comes twice. When they
/// go forward, they may never show it, and it is the second of the jump.
fn first_second(day: i64, time: TimeOfDay, zone: &dyn Zone) -> i64 {
    let shown = day * DAY + i64::from(time.0) * MINUTE;
    // The clocks do not change twice within two days.
    let (before, after) = (zone.offset(shown - DAY), zone.offset(shown + DAY));
    let (early, late) = (shown - before.max(after), shown - before.min(after));
    for second in [early, late] {
        if second + zone.offset(second) == shown {
            return second;
        }
    }
    let (mut from, mut to) = (early, late);
    while to - from > 1 {
        let middle = from.midpoint(to);
        if zone.offset(middle) == after {
            to = middle;
        } else {
            from = middle;
        }
    }
    to
}

/// The mode that the schedule wants at this second. The first one in the order
/// of the user wins.
fn scheduled<'a>(modes: &'a [Mode], second: i64, zone: &dyn Zone) -> Option<&'a Mode> {
    let today = (second + zone.offset(second)).div_euclid(DAY);
    let is_on = |period: &Period| {
        // The one of yesterday can last until today.
        [today - 1, today].into_iter().any(|day| {
            let period = period.on(day, zone);
            period.is_some_and(|(from, to)| (from..to).contains(&second))
        })
    };
    modes.iter().find(|mode| mode.schedule.iter().any(is_on))
}

/// When the schedule wants another mode than at this second.
fn next_change(modes: &[Mode], second: i64, zone: &dyn Zone) -> Option<i64> {
    let today = (second + zone.offset(second)).div_euclid(DAY);
    let mut edges: Vec<i64> = modes
        .iter()
        .flat_map(|mode| &mode.schedule)
        .flat_map(|period| (today - 1..=today + WEEK + 1).filter_map(|day| period.on(day, zone)))
        .flat_map(|(from, to)| [from, to])
        .filter(|edge| *edge > second)
        .collect();
    edges.sort_unstable();
    let id = |second| scheduled(modes, second, zone).map(|mode| &mode.id);
    let now = id(second);
    edges.into_iter().find(|edge| id(*edge) != now)
}

/// An identity that no other mode has.
pub fn fresh_id(modes: &[Mode]) -> String {
    (1..)
        .map(|number| format!("mode-{number}"))
        .find(|id| modes.iter().all(|mode| mode.id != *id))
        .unwrap_or_default()
}

/// Gives a mode another identity when one before it has the same, as it
/// happens when a file is edited by hand.
pub(crate) fn tell_apart(modes: &mut [Mode]) {
    for index in 0..modes.len() {
        let id = &modes[index].id;
        let is_taken = id.is_empty() || id == DEFAULT;
        if is_taken || modes[..index].iter().any(|mode| mode.id == *id) {
            modes[index].id = fresh_id(modes);
        }
    }
}

/// What a focus of the system has lent, until it ends.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Focus {
    /// A primary browser in place of the one of the mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary: Option<Target>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<String>,
    #[serde(flatten)]
    pub extra: Extra,
}

/// What counts at one moment. The browsers are those of the mode in force,
/// or the ones that a focus or the user has put in their place for a while.
#[derive(Clone, Debug, PartialEq)]
pub struct InForce<'a> {
    pub mode: Current,
    /// The primary browser of the mode itself.
    pub own: Option<&'a Target>,
    /// `None` until the user or the first run chose one.
    pub primary: Option<&'a Target>,
    pub alternative: &'a Target,
}

impl Settings {
    pub fn mode(&self, id: &str) -> Option<&Mode> {
        self.modes.iter().find(|mode| mode.id == id)
    }

    /// Whether there is a mode with this identity.
    pub fn has_mode(&self, id: &str) -> bool {
        id == DEFAULT || self.mode(id).is_some()
    }

    /// The identities and the names of all modes, the default one first.
    pub fn mode_names(&self) -> impl Iterator<Item = (&str, &str)> {
        let own = self.modes.iter();
        let own = own.map(|mode| (mode.id.as_str(), mode.name.as_str()));
        std::iter::once((DEFAULT, default_name())).chain(own)
    }

    pub fn mode_name(&self, id: &str) -> Option<&str> {
        let mut names = self.mode_names();
        names.find(|(own, _)| *own == id).map(|(_, name)| name)
    }

    /// The mode with this identity or name. Capital letters do not count in a
    /// name.
    pub fn find_mode(&self, wanted: &str) -> Option<&str> {
        let by_id = self.mode_names().find(|(id, _)| *id == wanted);
        by_id.map_or_else(|| self.mode_named(wanted), |(id, _)| Some(id))
    }

    /// The mode with this name.
    pub fn mode_named(&self, wanted: &str) -> Option<&str> {
        let wanted = wanted.trim().to_lowercase();
        let mut names = self.mode_names();
        let found = names.find(|(_, name)| name.trim().to_lowercase() == wanted);
        found.map(|(id, _)| id)
    }

    /// The mode that follows this one, and the first one after the last.
    pub fn mode_after(&self, id: &str) -> &str {
        let mut names = self.mode_names().skip_while(|(own, _)| *own != id);
        names.nth(1).map_or(DEFAULT, |(next, _)| next)
    }

    /// The mode in force at this moment.
    pub fn current_mode(&self, at: SystemTime, zone: &dyn Zone) -> Current {
        let current = |id: &str, why, until: Option<i64>| Current {
            id: id.to_owned(),
            name: self.mode_name(id).unwrap_or(default_name()).to_owned(),
            why,
            until: until.map(from_seconds),
        };
        let focus = self.focus.as_ref().and_then(|focus| focus.mode.as_deref());
        if let Some(id) = focus.filter(|id| self.has_mode(id)) {
            return current(id, Why::Focus, None);
        }
        let now = seconds(at);
        if let Some(switched) = &self.switched
            && self.has_mode(&switched.mode)
        {
            let since = i64::try_from(switched.at / 1000).unwrap_or(i64::MAX);
            // The clock of the computer can go back.
            let end = next_change(&self.modes, since.min(now), zone);
            if end.is_none_or(|end| now < end) {
                return current(&switched.mode, Why::Chosen, end);
            }
        }
        let id = scheduled(&self.modes, now, zone).map_or(DEFAULT, |mode| &mode.id);
        let why = match self.modes.iter().any(|mode| !mode.schedule.is_empty()) {
            true => Why::Schedule,
            false => Why::Nothing,
        };
        current(id, why, next_change(&self.modes, now, zone))
    }

    /// The name of the mode that the schedule wants at this moment.
    pub fn scheduled_mode(&self, at: SystemTime, zone: &dyn Zone) -> &str {
        scheduled(&self.modes, seconds(at), zone).map_or(default_name(), |mode| &mode.name)
    }

    /// The primary browser for a while, unless its time is over.
    pub fn for_now(&self, at: SystemTime) -> Option<&ForNow> {
        let for_now = self.for_now.as_ref();
        for_now.filter(|for_now| at < from_millis(for_now.until))
    }

    /// Makes this the primary browser in every mode until this moment.
    pub fn lend(&mut self, target: Target, until: SystemTime) {
        self.for_now = Some(ForNow {
            target,
            until: millis(until),
            extra: Extra::new(),
        });
    }

    /// When the mode or the primary browser changes without the user.
    pub fn next_change(&self, at: SystemTime, zone: &dyn Zone) -> Option<SystemTime> {
        let over = self.for_now(at).map(|for_now| from_millis(for_now.until));
        let mode = next_change(&self.modes, seconds(at), zone).map(from_seconds);
        over.into_iter().chain(mode).min()
    }

    /// The mode and the browsers that count at this moment.
    pub fn in_force(&self, at: SystemTime, zone: &dyn Zone) -> InForce<'_> {
        let mode = self.current_mode(at, zone);
        let own = self.mode(&mode.id);
        let for_now = self.for_now(at).map(|for_now| &for_now.target);
        let primary = own.and_then(|own| own.primary.as_ref());
        let primary = primary.or(self.primary.as_ref());
        let alternative = own.and_then(|own| own.alternative.as_ref());
        // What the organization has set counts in every mode.
        let [is_free, is_alternative_free] =
            ["primary", "alternative"].map(|option| !self.is_locked(option));
        let primary = primary.filter(|_| is_free).or(self.primary.as_ref());
        let lent = for_now.or(self.lent()).filter(|_| is_free);
        InForce {
            own: primary,
            primary: lent.or(primary),
            alternative: alternative
                .filter(|_| is_alternative_free)
                .unwrap_or(&self.alternative),
            mode,
        }
    }

    /// The primary browser that a focus of the system has lent.
    pub fn lent(&self) -> Option<&Target> {
        self.focus.as_ref()?.primary.as_ref()
    }

    /// The mode for a focus session of the system. The first one in the list
    /// counts, as it does for the schedule.
    pub fn session_mode(&self) -> Option<&str> {
        let mode = self.modes.iter().find(|mode| mode.focus_session)?;
        Some(&mode.id)
    }

    /// Lends a primary browser, a mode or both until [`Settings::end_focus`].
    /// It replaces what the focus before it has lent.
    pub fn begin_focus(&mut self, primary: Option<Target>, mode: Option<String>) {
        self.focus = Some(Focus {
            primary,
            mode: mode.filter(|mode| self.has_mode(mode)),
            extra: Extra::new(),
        });
        self.drop_empty_focus();
    }

    pub fn end_focus(&mut self) {
        self.focus = None;
    }

    fn drop_empty_focus(&mut self) {
        self.focus
            .take_if(|focus| focus.primary.is_none() && focus.mode.is_none());
    }

    /// Leaves the mode to the schedule again.
    pub fn follow_schedule(&mut self) {
        self.switched = None;
        if let Some(focus) = &mut self.focus {
            focus.mode = None;
        }
        self.drop_empty_focus();
    }

    /// Switches the mode until the schedule changes it the next time. Nothing
    /// happens when there is no such mode.
    pub fn switch_mode(&mut self, id: &str, at: SystemTime, zone: &dyn Zone) {
        if !self.has_mode(id) {
            return;
        }
        // What the user does counts more than the focus.
        self.follow_schedule();
        if self.current_mode(at, zone).id != id {
            self.switched = Some(Switched {
                mode: id.to_owned(),
                at: millis(at),
                extra: Extra::new(),
            });
        }
    }

    /// Makes this the primary browser of the mode in force, and ends what has
    /// lent another one.
    pub fn choose_primary(&mut self, target: Target, at: SystemTime, zone: &dyn Zone) {
        self.for_now = None;
        if let Some(focus) = &mut self.focus {
            focus.primary = None;
        }
        self.drop_empty_focus();
        let id = self.current_mode(at, zone).id;
        match self.modes.iter_mut().find(|mode| mode.id == id) {
            Some(mode) => mode.primary = Some(target),
            None => self.primary = Some(target),
        }
    }

    pub fn choose_alternative(&mut self, target: Target, at: SystemTime, zone: &dyn Zone) {
        let id = self.current_mode(at, zone).id;
        match self.modes.iter_mut().find(|mode| mode.id == id) {
            Some(mode) => mode.alternative = Some(target),
            None => self.alternative = target,
        }
    }

    /// Adds a mode, or replaces the one with the same identity. A mode without
    /// an identity gets one.
    pub fn put_mode(&mut self, mut mode: Mode) {
        if mode.id.is_empty() {
            mode.id = fresh_id(&self.modes);
        }
        match self.modes.iter_mut().find(|other| other.id == mode.id) {
            Some(other) => *other = mode,
            None => self.modes.push(mode),
        }
    }

    /// Puts a mode before another one, or at the end.
    pub fn move_mode(&mut self, id: &str, before: Option<&str>) {
        let position = |modes: &[Mode], id: &str| modes.iter().position(|mode| mode.id == id);
        if before == Some(id) {
            return;
        }
        let Some(from) = position(&self.modes, id) else {
            return;
        };
        let mode = self.modes.remove(from);
        let to = before.and_then(|before| position(&self.modes, before));
        self.modes.insert(to.unwrap_or(self.modes.len()), mode);
    }

    /// Takes a mode away. A rule that was limited to it and to others keeps
    /// the others. What happens to one that has no other is the choice of the
    /// user: it applies in every mode, or it goes too.
    pub fn remove_mode(&mut self, id: &str, keep_rules: bool) {
        self.modes.retain(|mode| mode.id != id);
        self.rules.retain_mut(|rule| {
            let was_limited = !rule.modes.is_empty();
            rule.modes.retain(|mode| mode != id);
            keep_rules || !was_limited || !rule.modes.is_empty()
        });
        self.switched.take_if(|switched| switched.mode == id);
        if let Some(focus) = &mut self.focus {
            focus.mode.take_if(|mode| mode == id);
        }
        self.drop_empty_focus();
        if self.modes.is_empty() {
            self.shortcuts.set(Command::NextMode, None);
        }
    }

    /// How many rules have no mode beside these.
    pub fn rules_only_in(&self, ids: &[String]) -> usize {
        let is_only_there =
            |rule: &&Rule| !rule.modes.is_empty() && rule.modes.iter().all(|id| ids.contains(id));
        self.rules.iter().filter(is_only_there).count()
    }
}

#[cfg(test)]
mod tests;

//! The window that asks which browser opens a link.

use crate::{Badge, Button, Entry, Icon, Key, Modifier, Size, Symbol, Tone};

/// The picker. Return and Space choose the entry with the focus, the arrow
/// keys move it, and Escape dismisses the window. These keys are the same on
/// every platform, so they are not part of the description.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picker {
    /// The question, as the name of the window for a screen reader.
    pub label: String,
    /// The link, when the user wants to see it and no other one waits. It
    /// stands below the entries, see [`Picker::link_text`].
    pub link: Option<String>,
    /// What the user has to know about the kind of the link, with a sign: that
    /// it is not encrypted. It stands before the link.
    pub sign: Option<Sign>,
    /// The link in a field, while the user changes it. It takes the place of
    /// the link.
    pub edit: Option<Edit>,
    /// The links to answer, when there are several. They stand below the
    /// browsers, so that a further link moves no browser away from under the
    /// pointer.
    pub waiting: Option<Waiting>,
    /// What else there is to say, such as the number of links.
    pub note: Option<(Tone, String)>,
    /// Nobody asked for this window, and the user may be typing in another
    /// one. So it opens without the keyboard, and says this in the place of
    /// the note until the user goes into it. Where the system gives the
    /// keyboard to every new window, no key chooses anything until the user
    /// has stopped typing or has clicked in the window.
    pub quiet: Option<String>,
    pub layout: Layout,
    /// The field that leaves only the entries with the typed text.
    pub filter: Option<Filter>,
    pub entries: Vec<PickerEntry>,
    /// The entry that has the focus first, and the one that Return chooses
    /// after each change of the filter.
    pub focus: Option<Key>,
    pub icon_size: Size,
    /// Show the names below the icons. A list has them in any case.
    pub show_names: bool,
    /// The check box that makes a rule of the choice.
    pub always: Option<Always>,
    /// What the held keys do.
    pub held: Vec<Held>,
    pub actions: Vec<PickerAction>,
    /// What the user has asked to see, in a popover of the platform.
    pub code: Option<Code>,
}

/// A sign with a word, so that nobody has to know a color.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sign {
    pub symbol: Symbol,
    pub text: String,
}

/// The field with the link. It gets the keyboard when it comes, with the
/// cursor at the end. What the user types there chooses nothing. Return opens
/// the entry for Return, and Escape presses the button `cancel`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edit {
    pub key: Key,
    /// Its name for a screen reader.
    pub label: String,
    pub text: String,
    /// Why the text cannot be opened. No entry can be chosen then.
    pub problem: Option<String>,
    /// When present, show this action and Cancel next to the field. Apply
    /// keeps a valid address in the picker without opening a browser.
    pub apply: Option<Key>,
    /// The action that takes the field away and brings the link back.
    pub cancel: Key,
}

/// How the entries stand.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Layout {
    /// Side by side, an icon above its name. Entries that do not fit go into
    /// further rows.
    Row,
    /// Below each other: the icon, the name, the detail and the keys. It
    /// scrolls when the screen has no room for all of them.
    List,
}

/// A field that finds an entry by a part of its name. Typing goes into it from
/// anywhere in the window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Filter {
    pub key: Key,
    /// Its name for a screen reader, and what the empty field says.
    pub label: String,
    pub text: String,
    /// The field is there all the time. Otherwise it is there while it has the
    /// keyboard or a text.
    pub stays: bool,
    /// How many entries there are without a text. The window keeps the room
    /// for them, so that it does not jump with every letter.
    pub all: usize,
    /// What the text has found, in the place of the note and the link.
    pub found: Option<String>,
}

/// Always open the links of this site at the place that the user chooses now.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Always {
    pub check: Check,
    /// What a rule does with these links already.
    pub detail: Option<String>,
}

/// The links that wait. An answer counts for those with a check mark.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Waiting {
    /// The check box for all of them, with their number as its label.
    pub all: Check,
    pub links: Vec<WaitingLink>,
    /// What else can be done with them, such as giving the checked ones up.
    pub buttons: Vec<Button>,
}

/// A check box.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Check {
    pub key: Key,
    pub label: String,
    /// `None` when it stands for several things that differ. A press then
    /// checks all of them.
    pub on: Option<bool>,
}

/// A link that waits, with a check box.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WaitingLink {
    /// The label is the link.
    pub check: Check,
    /// Where it came from and when.
    pub detail: String,
}

/// A browser, a profile, a private window or an app to choose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PickerEntry {
    pub key: Key,
    /// The text below the icon.
    pub name: String,
    /// What a list has after the name, such as the browser of a profile.
    pub detail: Option<String>,
    /// The whole name, for a screen reader and the tooltip: the browser and
    /// the profile.
    pub label: String,
    pub icon: Icon,
    pub badge: Option<Badge>,
    /// The digit that chooses it, by its position.
    pub digit: Option<char>,
    /// The letter the user gave it.
    pub letter: Option<char>,
    pub menu: Vec<Entry>,
}

impl PickerEntry {
    /// The keys that choose it, as the user sees them on the keyboard. The
    /// shell shows them below the name, and a screen reader says them after
    /// it.
    pub fn keys(&self) -> Vec<String> {
        let keys = self.digit.into_iter().chain(self.letter);
        keys.map(|key| key.to_uppercase().to_string()).collect()
    }
}

/// What a click or a key means while a modifier is held.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Held {
    pub modifier: Modifier,
    /// The explanation to show while the key is held.
    pub label: String,
}

/// Something to do with the link other than opening it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PickerAction {
    pub button: Button,
    /// It stands before the line, and the others after it. So there is about
    /// the same at both sides, and the line is in the middle.
    pub before: bool,
    /// The links for the system's share menu. The shell opens that menu
    /// itself, and reports the press as well.
    pub share: Option<Vec<String>>,
}

/// A code of squares that the camera of a phone reads. It is black on white
/// with a white edge of four squares, in a dark window too.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Code {
    /// Another number opens the popover once more. The user can have closed it
    /// without a word to the application.
    pub turn: u32,
    /// The action that it belongs to. The popover is beside it.
    pub beside: Key,
    /// How many squares stand side by side.
    pub side: usize,
    /// Whether each square is black, row by row.
    pub dark: Vec<bool>,
    /// What the code says, below it and for a screen reader.
    pub text: String,
}

impl Code {
    /// The white edge, in squares.
    pub const EDGE: usize = 4;

    /// The size of a square in the picture, for a side of about `wanted`.
    pub fn square(&self, wanted: usize) -> usize {
        (wanted / (self.side + 2 * Code::EDGE)).max(2)
    }

    /// The picture with this size of a square: its side, and whether each
    /// point is black.
    pub fn points(&self, square: usize) -> (usize, Vec<bool>) {
        let side = (self.side + 2 * Code::EDGE) * square;
        let at = |place: usize| (place / square).checked_sub(Code::EDGE);
        let is_dark = |row: usize, column: usize| {
            let (Some(row), Some(column)) = (at(row), at(column)) else {
                return false;
            };
            column < self.side && self.dark.get(row * self.side + column) == Some(&true)
        };
        let points = (0..side * side).map(|index| is_dark(index / side, index % side));
        (side, points.collect())
    }
}

/// Where the keyboard is in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Spot {
    Entry(usize),
    /// The field that finds an entry.
    Filter,
    /// The field with the link.
    Link,
    /// The check box that makes a rule.
    Always,
    /// A check box. The one for all links comes first.
    Check(usize),
    /// A button below the list.
    Button(usize),
}

/// A key that moves the focus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
    /// Tab.
    Next,
    /// Shift and Tab.
    Previous,
}

impl Picker {
    fn checks(&self) -> usize {
        let waiting = self.waiting.as_ref();
        waiting.map_or(0, |waiting| waiting.links.len() + 1)
    }

    fn buttons(&self) -> &[Button] {
        let waiting = self.waiting.as_ref();
        waiting.map_or(&[], |waiting| &waiting.buttons)
    }

    /// Whether the field is there while the keyboard is not in it.
    fn has_field(&self) -> bool {
        let filter = self.filter.as_ref();
        filter.is_some_and(|filter| filter.stays || !filter.text.is_empty())
    }

    /// Whether a letter belongs to the text of the filter. Otherwise it is the
    /// letter that the user gave to an entry, if one has it. `typed` is what
    /// the field has now, which can be newer than this description.
    pub fn is_filtering(&self, focus: Spot, typed: &str) -> bool {
        let is_typing = focus == Spot::Filter || !typed.is_empty();
        self.filter.is_some() && focus != Spot::Link && is_typing
    }

    /// Whether the entries are those for this text. The answer to a key takes
    /// a moment, and Return means the entry that comes then.
    pub fn has_found(&self, typed: &str) -> bool {
        let filter = self.filter.as_ref();
        filter.is_none_or(|filter| filter.text == typed)
    }

    /// The code that this description brings, and the place of its button.
    pub fn new_code(&self, old: Option<&Picker>) -> Option<(&Code, usize)> {
        let code = self.code.as_ref()?;
        let shown = old.and_then(|old| old.code.as_ref());
        if shown.is_some_and(|shown| shown.turn == code.turn) {
            return None;
        }
        let mut actions = self.actions.iter();
        let at = actions.position(|action| action.button.key == code.beside)?;
        Some((code, at))
    }

    /// Whether no entry can be chosen, because the link is none.
    pub fn is_blocked(&self) -> bool {
        self.problem().is_some()
    }

    fn problem(&self) -> Option<&str> {
        self.edit.as_ref()?.problem.as_deref()
    }

    /// The link as the window shows it: without the scheme that nearly all
    /// have. The whole one belongs into the tooltip.
    pub fn link_text(&self) -> Option<&str> {
        let link = self.link.as_deref()?;
        let short = link.strip_prefix("https://").unwrap_or(link);
        // Nothing but a host.
        let host = short.strip_suffix('/').filter(|host| !host.contains('/'));
        Some(host.unwrap_or(short))
    }

    /// What the tooltip of an entry says. The window opens with an entry under
    /// the pointer, so there is one only for a name that nobody can read there:
    /// a hidden one, and one that may be cut off.
    pub fn tooltip<'a>(&self, entry: &'a PickerEntry) -> Option<&'a str> {
        let fitting = match self.layout {
            Layout::Row if !self.show_names => 0,
            Layout::Row => 10,
            Layout::List => 30,
        };
        (entry.name.chars().count() > fitting).then_some(&entry.label)
    }

    /// Whether the link has a line of its own. It has one when the other line
    /// says something that stays there, and when it is more than a text. The
    /// line has the sign, and after it the field or the link.
    pub fn has_link_line(&self) -> bool {
        let is_more = self.sign.is_some() || self.edit.is_some();
        is_more || self.link.is_some() && (self.note.is_some() || self.quiet.is_some())
    }

    /// The line below the entries. `is_quiet` says that the window has opened
    /// without the keyboard and still has none.
    pub fn line(&self, held: &[Modifier], is_quiet: bool) -> (Tone, &str) {
        let mut all = self.held.iter();
        let active = all.find(|description| held.contains(&description.modifier));
        let quiet = self.quiet.as_deref().filter(|_| is_quiet);
        let filter = self.filter.as_ref();
        let found = filter.and_then(|filter| filter.found.as_deref());
        let second = |words| (Tone::Secondary, words);
        let note = || {
            let note = self.note.as_ref();
            note.map(|(tone, note)| (*tone, note.as_str()))
        };
        let link = || self.link_text().filter(|_| !self.has_link_line());
        if let Some(problem) = self.problem() {
            return (Tone::Error, problem);
        }
        active
            .map(|active| active.label.as_str())
            .or(quiet)
            .or(found)
            .map(second)
            .or_else(note)
            .or_else(|| link().map(second))
            .unwrap_or((Tone::Secondary, ""))
    }

    /// Everything that can come into this line, for a window that keeps its
    /// size. The link is not among it, because it can be long.
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        let held = self.held.iter().map(|held| held.label.as_str());
        let note = self.note.as_ref().map(|(_, note)| note.as_str());
        let filter = self.filter.as_ref();
        let found = filter.and_then(|filter| filter.found.as_deref());
        let rest = self.quiet.as_deref().into_iter().chain(self.problem());
        held.chain(note).chain(rest).chain(found)
    }

    /// Whether Return opens the marked entry while the focus is here.
    pub fn is_for_return(&self, focus: Spot) -> bool {
        !matches!(focus, Spot::Button(_)) && !self.is_blocked()
    }

    /// How many entries the window has room for.
    pub fn room(&self) -> usize {
        let all = self.filter.as_ref().map_or(0, |filter| filter.all);
        all.max(self.entries.len())
    }

    /// The next group of controls for Tab, or the one before. The entries are
    /// one group, and `home` is the one of them that has the focus then.
    fn tab(&self, from: Spot, is_back: bool, home: usize) -> Spot {
        let groups = [
            (!self.entries.is_empty()).then_some(Spot::Entry(home)),
            self.edit.as_ref().map(|_| Spot::Link),
            self.always.as_ref().map(|_| Spot::Always),
            (self.checks() > 0).then_some(Spot::Check(0)),
            (!self.buttons().is_empty()).then_some(Spot::Button(0)),
            self.has_field().then_some(Spot::Filter),
        ];
        let at = match from {
            Spot::Entry(_) => 0,
            Spot::Link => 1,
            Spot::Always => 2,
            Spot::Check(_) => 3,
            Spot::Button(_) => 4,
            Spot::Filter => 5,
        };
        let count = groups.len();
        let by = if is_back { count - 1 } else { 1 };
        let mut others = (1..count).filter_map(|times| groups[(at + times * by) % count]);
        others.next().unwrap_or(from)
    }

    /// Where the focus goes from here. `in_row` is how many entries stand
    /// side by side, and `home` the entry that had the focus last: an answer
    /// with Return goes there.
    pub fn step(&self, from: Spot, step: Step, in_row: usize, home: usize) -> Spot {
        let (entries, checks) = (self.entries.len(), self.checks());
        let buttons = self.buttons().len().max(1);
        let last = entries.saturating_sub(1);
        let home = home.min(last);
        let entry = (entries > 0).then_some(Spot::Entry(home));
        let always = self.always.as_ref().map(|_| Spot::Always);
        let list = (checks > 0).then_some(Spot::Check(0));
        // The field with the link stands between the entries and the rest.
        let link = self.edit.as_ref().map(|_| Spot::Link);
        match (from, step) {
            (Spot::Entry(at), Step::Right) if at < last => Spot::Entry(at + 1),
            (Spot::Entry(_), Step::Right) => Spot::Entry(0),
            (Spot::Entry(at), Step::Left) => Spot::Entry(at.checked_sub(1).unwrap_or(last)),
            (Spot::Entry(at), Step::Up) => Spot::Entry(at.checked_sub(in_row).unwrap_or(at)),
            (Spot::Entry(at), Step::Down) if at + in_row < entries => Spot::Entry(at + in_row),
            (Spot::Entry(_), Step::Down) => link.or(always).or(list).unwrap_or(from),
            // Without a list of links Tab goes through the entries.
            (Spot::Entry(at), Step::Next) if checks == 0 && at < last => Spot::Entry(at + 1),
            (Spot::Entry(at), Step::Previous) if checks == 0 && at > 0 => Spot::Entry(at - 1),
            (Spot::Entry(_), Step::Next | Step::Previous) => {
                let is_back = step == Step::Previous;
                match self.tab(from, is_back, home) {
                    // There is nothing else in the window.
                    to if to == from => Spot::Entry(if is_back { last } else { 0 }),
                    to => to,
                }
            }
            // The entry for Return is marked while the user types, and the
            // arrows go on from there.
            (Spot::Filter, Step::Up | Step::Down | Step::Left | Step::Right) if entries > 0 => {
                self.step(Spot::Entry(home), step, in_row, home)
            }
            (Spot::Filter, Step::Down) => link.or(always).or(list).unwrap_or(from),
            (Spot::Link, Step::Up) => entry.unwrap_or(from),
            (Spot::Link, Step::Down) => always.or(list).unwrap_or(from),
            (Spot::Always, Step::Up) => link.or(entry).unwrap_or(from),
            (Spot::Always, Step::Down) => list.unwrap_or(from),
            (Spot::Always, Step::Previous) if link.is_some() => Spot::Link,
            (Spot::Link | Spot::Always, Step::Previous) if checks == 0 && entries > 0 => {
                Spot::Entry(last)
            }
            (Spot::Check(0), Step::Up) => always.or(link).or(entry).unwrap_or(from),
            (Spot::Check(at), Step::Up) => Spot::Check(at - 1),
            (Spot::Check(at), Step::Down) => Spot::Check((at + 1).min(checks.max(1) - 1)),
            (Spot::Button(at), Step::Right) => Spot::Button((at + 1) % buttons),
            (Spot::Button(at), Step::Left) => Spot::Button((at + buttons - 1) % buttons),
            (Spot::Button(_), Step::Up) => Spot::Check(checks.max(1) - 1),
            (_, Step::Next) => self.tab(from, false, home),
            (_, Step::Previous) => self.tab(from, true, home),
            (Spot::Filter | Spot::Link | Spot::Always | Spot::Check(_) | Spot::Button(_), _) => {
                from
            }
        }
    }

    /// Where the focus is after an update of the open picker, and the entry
    /// for Return: where the user put them. Only another text in the filter
    /// starts again with its first find, and a field for the link that has just
    /// come has the focus. `focus` is `None` when nothing in the window had it.
    pub fn after(&self, old: &Picker, focus: Option<Spot>, home: usize) -> (Spot, usize) {
        let text = |picker: &Picker| {
            let filter = picker.filter.as_ref();
            filter.map(|filter| filter.text.clone()).unwrap_or_default()
        };
        let place = |spot| self.find(old.key_at(spot)?);
        let entry = |spot| match spot {
            Some(Spot::Entry(at)) => Some(at),
            _ => None,
        };
        let had_home = (text(old) == text(self)).then(|| place(Spot::Entry(home)));
        let home = entry(had_home.flatten()).unwrap_or_else(|| self.start());
        if self.edit.is_some() && old.edit.is_none() {
            return (Spot::Link, home);
        }
        let focus = focus.and_then(place).filter(|spot| {
            // The entry with the focus is the one for Return.
            !matches!(spot, Spot::Entry(_))
        });
        (focus.unwrap_or(Spot::Entry(home)), home)
    }

    /// The entry with the focus in a new window.
    pub fn start(&self) -> usize {
        let focus = self.focus.as_ref();
        match focus.and_then(|key| self.find(key)) {
            Some(Spot::Entry(at)) => at,
            _ => 0,
        }
    }

    /// The key of what stands at a spot.
    pub fn key_at(&self, spot: Spot) -> Option<&Key> {
        match spot {
            Spot::Entry(at) => self.entries.get(at).map(|entry| &entry.key),
            Spot::Filter => self.filter.as_ref().map(|filter| &filter.key),
            Spot::Link => self.edit.as_ref().map(|edit| &edit.key),
            Spot::Always => self.always.as_ref().map(|always| &always.check.key),
            Spot::Check(at) => self.check_at(at).map(|check| &check.key),
            Spot::Button(at) => self.buttons().get(at).map(|button| &button.key),
        }
    }

    /// A check box by its place, the one for all links first.
    pub fn check_at(&self, at: usize) -> Option<&Check> {
        let waiting = self.waiting.as_ref()?;
        match at.checked_sub(1) {
            None => Some(&waiting.all),
            Some(at) => waiting.links.get(at).map(|link| &link.check),
        }
    }

    /// Where the control with this key stands.
    pub fn find(&self, key: &Key) -> Option<Spot> {
        let entry = self.entries.iter().position(|entry| entry.key == *key);
        let check =
            || (0..self.checks()).find(|at| self.check_at(*at).is_some_and(|it| it.key == *key));
        let button = || self.buttons().iter().position(|button| button.key == *key);
        let single = |spot| (self.key_at(spot) == Some(key)).then_some(spot);
        entry
            .map(Spot::Entry)
            .or_else(|| single(Spot::Filter))
            .or_else(|| single(Spot::Link))
            .or_else(|| single(Spot::Always))
            .or_else(|| check().map(Spot::Check))
            .or_else(|| button().map(Spot::Button))
    }
}

#[cfg(all(test, feature = "samples"))]
mod tests {
    use super::*;
    use crate::samples;

    /// As it was before there was a check box for a rule.
    fn bare(mut picker: Picker) -> Picker {
        picker.always = None;
        picker.filter = None;
        picker
    }

    #[test]
    fn the_focus_goes_through_the_browsers_and_the_links() {
        let picker = bare(samples::waiting());
        let (entries, last) = (picker.entries.len(), picker.checks() - 1);
        let step = |from, step| picker.step(from, step, entries, 1);
        assert_eq!(step(Spot::Entry(entries - 1), Step::Right), Spot::Entry(0));
        assert_eq!(step(Spot::Entry(0), Step::Left), Spot::Entry(entries - 1));
        assert_eq!(step(Spot::Entry(1), Step::Down), Spot::Check(0));
        assert_eq!(step(Spot::Check(0), Step::Up), Spot::Entry(1));
        assert_eq!(step(Spot::Check(last), Step::Down), Spot::Check(last));
        assert_eq!(step(Spot::Check(2), Step::Up), Spot::Check(1));
        // Tab goes around over the three groups, in both directions.
        for (forth, back) in [
            (Spot::Entry(1), Spot::Check(0)),
            (Spot::Check(0), Spot::Button(0)),
            (Spot::Button(0), Spot::Entry(1)),
        ] {
            assert_eq!(step(forth, Step::Next), back);
            assert_eq!(step(back, Step::Previous), forth);
        }
        assert_eq!(step(Spot::Button(0), Step::Right), Spot::Button(1));
        assert_eq!(step(Spot::Button(1), Step::Right), Spot::Button(0));
        assert_eq!(step(Spot::Button(1), Step::Up), Spot::Check(last));
    }

    #[test]
    fn the_line_says_one_thing_at_a_time() {
        let mut picker = bare(samples::filtered());
        picker.link = Some("https://links.example/".into());
        picker.note = None;
        assert_eq!(picker.line(&[], false), (Tone::Secondary, "links.example"));
        assert!(!picker.has_link_line());
        let shift = [Modifier::Shift];
        let rule = "Also creates a rule for links.example";
        assert_eq!(picker.line(&shift, false).1, rule);

        // A note that stays gives the link a line of its own.
        picker.note = Some((Tone::Plain, "2 links".into()));
        assert_eq!(picker.line(&[], false), (Tone::Plain, "2 links"));
        assert!(picker.has_link_line());
        picker.quiet = Some("Click here".into());
        assert_eq!(picker.line(&[], true).1, "Click here");
        assert_eq!(picker.line(&[], false).1, "2 links");

        // What the text has found goes away with it, so the link keeps its
        // place.
        let mut found = samples::filtered();
        found.note = None;
        assert_eq!(found.line(&[], false).1, "2 of 18 found");
        assert!(!found.has_link_line());
        assert!(found.lines().any(|line| line == "2 of 18 found"));
    }

    #[test]
    fn a_name_that_can_be_read_needs_no_tooltip() {
        let mut picker = samples::list();
        let entry = |name: &str| PickerEntry {
            name: name.into(),
            label: format!("Chrome, profile {name}"),
            ..samples::list().entries[1].clone()
        };
        let (short, long) = (entry("Work"), entry("Northwind Traders"));
        assert_eq!(picker.tooltip(&long), None);
        picker.layout = Layout::Row;
        assert_eq!(picker.tooltip(&short), None);
        assert_eq!(picker.tooltip(&long), Some(&*long.label));
        picker.show_names = false;
        assert_eq!(picker.tooltip(&short), Some(&*short.label));
    }

    #[test]
    fn only_the_common_scheme_is_left_out() {
        let mut picker = samples::list();
        for (link, shown) in [
            ("https://links.example/page?id=1", "links.example/page?id=1"),
            ("https://links.example/a/", "links.example/a/"),
            ("http://links.example/", "http://links.example/"),
            ("slack://open", "slack://open"),
        ] {
            picker.link = Some(link.into());
            assert_eq!(picker.link_text(), Some(shown));
        }
    }

    #[test]
    fn without_a_list_the_focus_stays_with_the_browsers() {
        let mut picker = bare(samples::waiting());
        picker.waiting = None;
        let entries = picker.entries.len();
        let step = |from, step| picker.step(from, step, entries, 0);
        assert_eq!(step(Spot::Entry(0), Step::Next), Spot::Entry(1));
        assert_eq!(step(Spot::Entry(entries - 1), Step::Next), Spot::Entry(0));
        assert_eq!(
            step(Spot::Entry(0), Step::Previous),
            Spot::Entry(entries - 1)
        );
        assert_eq!(step(Spot::Entry(0), Step::Down), Spot::Entry(0));
        assert_eq!(step(Spot::Entry(0), Step::Up), Spot::Entry(0));
        // In two rows the arrows go up and down.
        assert_eq!(
            picker.step(Spot::Entry(0), Step::Down, 1, 0),
            Spot::Entry(1)
        );
        assert_eq!(picker.step(Spot::Entry(1), Step::Up, 1, 0), Spot::Entry(0));
    }

    #[test]
    fn a_list_goes_down_to_the_check_box_and_around_with_tab() {
        let picker = samples::list();
        let last = picker.entries.len() - 1;
        let step = |from, step| picker.step(from, step, 1, 2);
        assert_eq!(step(Spot::Entry(0), Step::Down), Spot::Entry(1));
        assert_eq!(step(Spot::Entry(last), Step::Down), Spot::Always);
        assert_eq!(step(Spot::Always, Step::Up), Spot::Entry(2));
        assert_eq!(step(Spot::Always, Step::Down), Spot::Always);
        // The field of a list is always there.
        assert_eq!(step(Spot::Entry(last), Step::Next), Spot::Always);
        assert_eq!(step(Spot::Always, Step::Next), Spot::Filter);
        assert_eq!(step(Spot::Filter, Step::Next), Spot::Entry(2));
        assert_eq!(step(Spot::Entry(0), Step::Previous), Spot::Filter);
        assert_eq!(step(Spot::Filter, Step::Previous), Spot::Always);
        assert_eq!(step(Spot::Always, Step::Previous), Spot::Entry(last));
        // While the user types, the arrows start at the entry for Return.
        assert_eq!(step(Spot::Filter, Step::Down), Spot::Entry(3));
        assert_eq!(step(Spot::Filter, Step::Up), Spot::Entry(1));
    }

    #[test]
    fn a_text_without_a_find_leaves_the_rest_in_reach() {
        let mut picker = samples::list();
        picker.entries.clear();
        for (from, step, to) in [
            (Spot::Filter, Step::Down, Spot::Always),
            (Spot::Filter, Step::Right, Spot::Filter),
            (Spot::Filter, Step::Next, Spot::Always),
            (Spot::Always, Step::Up, Spot::Always),
            (Spot::Always, Step::Next, Spot::Filter),
        ] {
            assert_eq!(picker.step(from, step, 1, 0), to);
        }
    }

    #[test]
    fn a_letter_belongs_to_the_filter_once_it_has_begun() {
        let mut picker = samples::list();
        let first = Spot::Entry(0);
        assert!(!picker.is_filtering(first, ""));
        assert!(picker.is_filtering(first, "f"));
        assert!(picker.is_filtering(Spot::Filter, ""));
        // The answer to a letter is on its way.
        assert!(picker.has_found("") && !picker.has_found("f"));
        picker.filter = None;
        assert!(!picker.is_filtering(first, ""));
        assert!(picker.has_found("f"));
    }

    #[test]
    fn an_update_keeps_the_focus_and_a_new_text_starts_at_the_first_find() {
        let old = samples::list();
        // A further link changes the entries around the one with the focus.
        let mut new = old.clone();
        new.entries.remove(0);
        assert_eq!(
            new.after(&old, Some(Spot::Entry(3)), 3),
            (Spot::Entry(2), 2)
        );
        assert_eq!(new.after(&old, Some(Spot::Always), 3), (Spot::Always, 2));
        assert_eq!(new.after(&old, None, 0), (Spot::Entry(0), 0));

        let mut found = old.clone();
        found.entries = vec![old.entries[4].clone(), old.entries[1].clone()];
        found.filter.as_mut().unwrap().text = "wo".into();
        found.focus = Some(old.entries[4].key.clone());
        assert_eq!(found.after(&old, Some(Spot::Filter), 1), (Spot::Filter, 0));
        assert_eq!(found.room(), old.entries.len());
        // Without a text the usual entry has the focus again.
        let start = old.start();
        assert_eq!(
            old.after(&found, Some(Spot::Filter), 1),
            (Spot::Filter, start)
        );
    }

    #[test]
    fn every_control_is_found_again() {
        let mut picker = samples::waiting();
        picker.always = samples::list().always;
        let spots = (0..picker.entries.len()).map(Spot::Entry);
        let spots = spots.chain([Spot::Filter, Spot::Always]);
        let spots = spots.chain((0..picker.checks()).map(Spot::Check));
        for spot in spots.chain((0..picker.buttons().len()).map(Spot::Button)) {
            assert_eq!(picker.find(picker.key_at(spot).unwrap()), Some(spot));
        }
        assert_eq!(picker.find(&"nowhere".into()), None);
    }
}

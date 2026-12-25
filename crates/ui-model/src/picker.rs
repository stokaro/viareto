//! The window that asks which browser opens a link.

use crate::{Badge, Button, Entry, Icon, Key, Modifier, Size, Tone};

/// The picker. Return and Space choose the entry with the focus, the arrow
/// keys move it, and Escape dismisses the window. These keys are the same on
/// every platform, so they are not part of the description.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picker {
    /// The question, as the name of the window for a screen reader.
    pub label: String,
    /// The link, when the user wants to see it and no other one waits.
    pub link: Option<String>,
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
    pub entries: Vec<PickerEntry>,
    /// The entry that has the focus first.
    pub focus: Option<Key>,
    pub icon_size: Size,
    /// Show the names below the icons.
    pub show_names: bool,
    /// What the held keys do.
    pub held: Vec<Held>,
    pub actions: Vec<PickerAction>,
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
    /// Show the actions only while this key is held.
    pub shows_actions: bool,
}

/// Something to do with the link other than opening it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PickerAction {
    pub button: Button,
    /// The links for the system's share menu. The shell opens that menu
    /// itself, and reports the press as well.
    pub share: Option<Vec<String>>,
}

/// Where the keyboard is in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Spot {
    Entry(usize),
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

    /// Where the focus goes from here. `in_row` is how many entries stand
    /// side by side, and `home` the entry that had the focus last: an answer
    /// with Return goes there.
    pub fn step(&self, from: Spot, step: Step, in_row: usize, home: usize) -> Spot {
        let (entries, checks) = (self.entries.len(), self.checks());
        let buttons = self.buttons().len();
        let around = |at: usize| Spot::Entry(at % entries.max(1));
        let home = Spot::Entry(home.min(entries.saturating_sub(1)));
        match (from, step) {
            (Spot::Entry(at), Step::Right) => around(at + 1),
            (Spot::Entry(at), Step::Left) => around(at + entries.max(1) - 1),
            (Spot::Entry(at), Step::Up) => Spot::Entry(at.checked_sub(in_row).unwrap_or(at)),
            (Spot::Entry(at), Step::Down) if at + in_row < entries => Spot::Entry(at + in_row),
            (Spot::Entry(at), Step::Down) if checks == 0 => Spot::Entry(at),
            (Spot::Entry(_), Step::Down) => Spot::Check(0),
            // Without a list Tab goes through the entries.
            (Spot::Entry(at), Step::Next) if checks == 0 => around(at + 1),
            (Spot::Entry(at), Step::Previous) if checks == 0 => around(at + entries.max(1) - 1),
            (Spot::Entry(_), Step::Next) => Spot::Check(0),
            (Spot::Entry(_), Step::Previous) if buttons == 0 => Spot::Check(0),
            (Spot::Entry(_), Step::Previous) => Spot::Button(0),
            (Spot::Check(0), Step::Up) => home,
            (Spot::Check(at), Step::Up) => Spot::Check(at - 1),
            (Spot::Check(at), Step::Down) => Spot::Check((at + 1).min(checks.max(1) - 1)),
            (Spot::Check(at), Step::Left | Step::Right) => Spot::Check(at),
            (Spot::Check(_), Step::Next) if buttons > 0 => Spot::Button(0),
            (Spot::Check(_) | Spot::Button(_), Step::Next) => home,
            (Spot::Check(_), Step::Previous) => home,
            (Spot::Button(at), Step::Right) => Spot::Button((at + 1) % buttons.max(1)),
            (Spot::Button(at), Step::Left) => {
                Spot::Button((at + buttons.max(1) - 1) % buttons.max(1))
            }
            (Spot::Button(_), Step::Up) => Spot::Check(checks.max(1) - 1),
            (Spot::Button(_), Step::Previous) => Spot::Check(0),
            (Spot::Button(at), Step::Down) => Spot::Button(at),
        }
    }

    /// The key of what stands at a spot.
    pub fn key_at(&self, spot: Spot) -> Option<&Key> {
        match spot {
            Spot::Entry(at) => self.entries.get(at).map(|entry| &entry.key),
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
        entry
            .map(Spot::Entry)
            .or_else(|| check().map(Spot::Check))
            .or_else(|| button().map(Spot::Button))
    }
}

#[cfg(all(test, feature = "samples"))]
mod tests {
    use super::*;
    use crate::samples;

    #[test]
    fn the_focus_goes_through_the_browsers_and_the_links() {
        let picker = samples::waiting();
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
    fn without_a_list_the_focus_stays_with_the_browsers() {
        let mut picker = samples::waiting();
        picker.waiting = None;
        let entries = picker.entries.len();
        let step = |from, step| picker.step(from, step, entries, 0);
        assert_eq!(step(Spot::Entry(0), Step::Next), Spot::Entry(1));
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
    fn every_control_is_found_again() {
        let picker = samples::waiting();
        let spots = (0..picker.entries.len()).map(Spot::Entry);
        let spots = spots.chain((0..picker.checks()).map(Spot::Check));
        for spot in spots.chain((0..picker.buttons().len()).map(Spot::Button)) {
            assert_eq!(picker.find(picker.key_at(spot).unwrap()), Some(spot));
        }
        assert_eq!(picker.find(&"nowhere".into()), None);
    }
}

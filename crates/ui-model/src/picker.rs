//! The window that asks which browser opens a link.

use crate::{Badge, Button, Entry, Icon, Key, Modifier, Size, Tone};

/// The picker. Return and Space choose the entry with the focus, the arrow
/// keys move it, and Escape dismisses the window. These keys are the same on
/// every platform, so they are not part of the description.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Picker {
    /// The question, as the name of the window for a screen reader.
    pub label: String,
    /// The link, when the user wants to see it.
    pub link: Option<String>,
    /// What else there is to say, such as the number of links.
    pub note: Option<(Tone, String)>,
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

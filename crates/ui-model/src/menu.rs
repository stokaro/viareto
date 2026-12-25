//! Menus: the one of the tray icon, and the context menus of the others.

use crate::{Badge, Icon, Key, Modifier, Shortcut, Tone};

/// The icon in the menu bar or the tray, and its menu. Where a desktop has no
/// tray, the shell shows the same entries in a window.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tray {
    pub icon: Icon,
    /// A small mark on the icon, because something is wrong. The menu says
    /// what it is.
    pub is_marked: bool,
    /// The tooltip, and the name for a screen reader.
    pub label: String,
    /// The user can hide the icon.
    pub visible: bool,
    pub entries: Vec<Entry>,
}

/// The dot on the icon of a [`Tray`] that is marked, in parts of the side of
/// the picture. Around it the picture is empty, so that the dot stays apart in
/// one color too.
pub struct Mark {
    /// The middle, from the left and from the top.
    pub middle: (f64, f64),
    pub radius: f64,
    /// The radius of the empty part.
    pub free: f64,
}

pub const MARK: Mark = Mark {
    middle: (0.825, 0.7875),
    radius: 0.1625,
    free: 0.225,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Entry {
    Command(Command),
    Submenu(Submenu),
    /// A title above the entries that follow.
    Heading(String),
    Separator,
}

/// An entry the user can choose.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Command {
    pub key: Key,
    pub label: String,
    pub icon: Option<Icon>,
    /// Stands on the icon, so there is none without one.
    pub badge: Option<Badge>,
    /// `None` for an entry that is never checked.
    pub checked: Option<bool>,
    pub shortcut: Option<Shortcut>,
    pub tone: Tone,
    pub enabled: bool,
    /// What the entry does instead while a key is held.
    pub alternate: Option<Alternate>,
}

/// The other meaning of an entry. The event names the held keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Alternate {
    pub modifier: Modifier,
    pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Submenu {
    pub label: String,
    pub icon: Option<Icon>,
    pub enabled: bool,
    pub entries: Vec<Entry>,
}

impl Command {
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Command {
        Command {
            key: key.into(),
            label: label.into(),
            icon: None,
            badge: None,
            checked: None,
            shortcut: None,
            tone: Tone::Plain,
            enabled: true,
            alternate: None,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Command {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: Option<Badge>) -> Command {
        self.badge = badge;
        self
    }

    pub fn checked(mut self, checked: bool) -> Command {
        self.checked = Some(checked);
        self
    }

    pub fn shortcut(mut self, shortcut: Shortcut) -> Command {
        self.shortcut = Some(shortcut);
        self
    }

    pub fn tone(mut self, tone: Tone) -> Command {
        self.tone = tone;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Command {
        self.enabled = enabled;
        self
    }

    pub fn alternate(mut self, modifier: Modifier, label: impl Into<String>) -> Command {
        self.alternate = Some(Alternate {
            modifier,
            label: label.into(),
        });
        self
    }
}

impl From<Command> for Entry {
    fn from(command: Command) -> Entry {
        Entry::Command(command)
    }
}

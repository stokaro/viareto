//! Windows with a list to read: the history and the log.

use crate::{Button, Entry, Icon, Key, Row, Tone};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Table {
    pub title: String,
    /// The key of the list itself, for its selection.
    pub key: Key,
    /// The name of the list for a screen reader.
    pub label: String,
    /// Search, filters and buttons above the list.
    pub tools: Vec<Row>,
    /// What there is to say about the whole list.
    pub notes: Vec<Row>,
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub selected: Vec<Key>,
    /// The text while the list is empty.
    pub empty: String,
    /// Keep the newest line in view while the user has not scrolled away.
    pub follows: bool,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Column {
    pub label: String,
    /// This column takes the space that is left.
    pub wide: bool,
}

/// Lines that belong together, such as the events of one link.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Group {
    pub label: Option<String>,
    pub records: Vec<Record>,
}

/// A line of the list, with one cell per column.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub key: Key,
    /// The whole line for a screen reader.
    pub label: String,
    pub cells: Vec<Cell>,
    pub menu: Vec<Entry>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Cell {
    pub text: String,
    pub icon: Option<Icon>,
    pub tone: Tone,
}

impl Cell {
    pub fn new(text: impl Into<String>) -> Cell {
        Cell {
            text: text.into(),
            icon: None,
            tone: Tone::Plain,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Cell {
        self.icon = Some(icon);
        self
    }

    pub fn tone(mut self, tone: Tone) -> Cell {
        self.tone = tone;
        self
    }
}

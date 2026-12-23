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
    /// What there is to say about the whole list. A note has at most one
    /// button.
    pub notes: Vec<Row>,
    pub columns: Vec<Column>,
    pub groups: Vec<Group>,
    pub selected: Vec<Key>,
    /// The Delete key removes the selected lines.
    pub removes: bool,
    /// The text while the list is empty.
    pub empty: String,
    /// Lines come while the user works in the window. The newest one stays in
    /// view while the user has not scrolled away, and an event counts also
    /// when a line has come since.
    pub follows: bool,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Column {
    pub label: String,
    pub room: Room,
}

/// How wide a column is until the user changes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Room {
    /// This text fits, which is an example of a long one.
    For(String),
    /// The columns of this kind share what the others leave.
    Rest,
}

impl Column {
    pub fn new(label: impl Into<String>, room: Room) -> Column {
        Column {
            label: label.into(),
            room,
        }
    }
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

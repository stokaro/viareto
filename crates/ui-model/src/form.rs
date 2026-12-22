//! Windows with settings: pages, sections and rows with a control.

use crate::{Badge, Button, Entry, Icon, Key, Shortcut, Size, Tone};

/// A window made of rows. One page needs no navigation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Form {
    pub title: String,
    pub pages: Vec<Page>,
    /// The page that is shown.
    pub page: Key,
    /// The buttons at the end of the window, for an editor.
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    pub key: Key,
    pub label: String,
    pub icon: Option<Icon>,
    pub sections: Vec<Section>,
}

/// Rows that belong together.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Section {
    pub title: Option<String>,
    /// An explanation of the whole section.
    pub note: Option<String>,
    pub rows: Vec<Row>,
}

/// A label with its control.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    pub key: Key,
    pub label: String,
    /// An explanation below the control.
    pub help: Option<String>,
    /// Other words a search finds this row by.
    pub words: Vec<String>,
    /// What is wrong with the value.
    pub problem: Option<String>,
    pub enabled: bool,
    pub control: Control,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Control {
    Switch(bool),
    /// One of several. The shell takes a pop-up button or the like.
    Choice {
        options: Vec<Choice>,
        chosen: Option<Key>,
    },
    Text(TextField),
    /// Text to read and copy.
    Value {
        text: String,
        tone: Tone,
        /// Several lines in a font with fixed widths.
        code: bool,
    },
    Buttons(Vec<Button>),
    Shortcut(Recorder),
    Items(Items),
    /// An installed app, chosen from a list or named by its identity.
    App {
        apps: Vec<Choice>,
        chosen: Option<Key>,
        /// The label of the field for an identity, when one can be typed.
        manual: Option<String>,
    },
    /// Information or a warning. The label is its first line.
    Note {
        tone: Tone,
        text: String,
        buttons: Vec<Button>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Choice {
    pub key: Key,
    pub label: String,
    pub icon: Option<Icon>,
    pub badge: Option<Badge>,
    /// The title above the first choice of a group.
    pub group: Option<String>,
    pub enabled: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TextField {
    pub text: String,
    /// An example, shown while the field is empty.
    pub example: String,
    pub kind: TextKind,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum TextKind {
    #[default]
    Line,
    /// A single character.
    Letter,
    Search,
    Lines(Size),
    /// Several lines in a font with fixed widths, without automatic changes
    /// such as curly quotes.
    Code(Size),
}

/// A field that takes the next combination of keys.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recorder {
    pub shortcut: Option<Shortcut>,
    /// The text while the field is empty.
    pub empty: String,
    /// The text while the field waits for keys.
    pub waiting: String,
    /// The label of the button that empties the field.
    pub clear: String,
}

/// A list that the user edits.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Items {
    pub items: Vec<Item>,
    pub selected: Vec<Key>,
    /// The text while the list is empty.
    pub empty: String,
    /// The label for removing the selected items, if that is possible.
    pub remove: Option<String>,
    pub reorder: Option<Reorder>,
    /// Add, edit, duplicate and the like.
    pub buttons: Vec<Button>,
}

/// The items can be dragged. The labels are for the same by keyboard.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reorder {
    pub up: String,
    pub down: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Item {
    pub key: Key,
    pub label: String,
    pub detail: Option<String>,
    pub icon: Option<Icon>,
    pub badge: Option<Badge>,
    pub problem: Option<String>,
    /// Small controls in the line of the item, without lists of their own.
    pub rows: Vec<Row>,
    pub menu: Vec<Entry>,
}

impl Page {
    pub fn new(key: impl Into<Key>, label: impl Into<String>, sections: Vec<Section>) -> Page {
        Page {
            key: key.into(),
            label: label.into(),
            icon: None,
            sections,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Page {
        self.icon = Some(icon);
        self
    }
}

impl Section {
    pub fn new(rows: Vec<Row>) -> Section {
        Section {
            title: None,
            note: None,
            rows,
        }
    }

    pub fn title(mut self, title: impl Into<String>) -> Section {
        self.title = Some(title.into());
        self
    }

    pub fn note(mut self, note: impl Into<String>) -> Section {
        self.note = Some(note.into());
        self
    }
}

impl Row {
    pub fn new(key: impl Into<Key>, label: impl Into<String>, control: Control) -> Row {
        Row {
            key: key.into(),
            label: label.into(),
            help: None,
            words: Vec::new(),
            problem: None,
            enabled: true,
            control,
        }
    }

    pub fn help(mut self, help: impl Into<String>) -> Row {
        self.help = Some(help.into());
        self
    }

    pub fn words(mut self, words: &[&str]) -> Row {
        self.words = words.iter().map(|&word| word.to_owned()).collect();
        self
    }

    pub fn problem(mut self, problem: impl Into<String>) -> Row {
        self.problem = Some(problem.into());
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Row {
        self.enabled = enabled;
        self
    }
}

impl Choice {
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Choice {
        Choice {
            key: key.into(),
            label: label.into(),
            icon: None,
            badge: None,
            group: None,
            enabled: true,
        }
    }

    pub fn icon(mut self, icon: Icon) -> Choice {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, badge: Badge) -> Choice {
        self.badge = Some(badge);
        self
    }

    pub fn group(mut self, group: impl Into<String>) -> Choice {
        self.group = Some(group.into());
        self
    }
}

impl Item {
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Item {
        Item {
            key: key.into(),
            label: label.into(),
            detail: None,
            icon: None,
            badge: None,
            problem: None,
            rows: Vec::new(),
            menu: Vec::new(),
        }
    }
}

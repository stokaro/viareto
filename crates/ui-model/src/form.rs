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
    /// The search for a row, where the settings of the platform have one.
    pub search: Option<Search>,
    /// The rows with the answer to what the user just did.
    pub reveal: Option<Reveal>,
}

/// Rows that a shell brings into view when this changes. The keyboard stays
/// where it is, and the page does not move when they are there already.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reveal {
    /// From the top to the bottom. The first ones count when the window has no
    /// room for all of them.
    pub rows: Vec<Key>,
    /// Another number asks again for the same rows.
    pub turn: usize,
}

/// The field that finds a row on any page, see [`Form::find`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Search {
    pub label: String,
    /// The text while no row has the words.
    pub empty: String,
}

/// A row that the search has found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Found<'a> {
    pub page: &'a Page,
    pub row: &'a Row,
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
    /// The label is something of the user, such as a link. A shell adds
    /// nothing to it, not even the colon that a platform has after a label.
    pub is_verbatim: bool,
    /// An explanation below the control.
    pub help: Option<String>,
    /// Other words a search finds this row by.
    pub words: Vec<String>,
    /// What is wrong with the value.
    pub problem: Option<String>,
    pub enabled: bool,
    /// The organization has set it. The row has the sign that the platform has
    /// for this, and `help` says who it is.
    pub is_managed: bool,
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
    /// A time of day. The shell writes it the way the user does.
    Time(Time),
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
    /// Information or a warning. The label is its first line.
    Note {
        tone: Tone,
        /// What a screen reader says for the sign. None if the text says it all.
        spoken: Option<String>,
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Time {
    /// From 0 to 23.
    pub hour: u8,
    /// From 0 to 59.
    pub minute: u8,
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

/// The labels for moving a row without dragging it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Reorder {
    /// Put up and down buttons on each row instead of below the list.
    pub row_buttons: bool,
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

impl Form {
    /// The rows to bring into view when this form follows on `old`.
    pub fn reveals(&self, old: &Form) -> &[Key] {
        match &self.reveal {
            Some(reveal) if self.reveal != old.reveal => &reveal.rows,
            _ => &[],
        }
    }

    /// The list in the row with this key.
    pub fn items(&self, key: &Key) -> Option<&Items> {
        let sections = self.pages.iter().flat_map(|page| &page.sections);
        let row = sections
            .flat_map(|section| &section.rows)
            .find(|row| row.key == *key)?;
        match &row.control {
            Control::Items(items) => Some(items),
            _ => None,
        }
    }

    /// The rows that have every word of the text, in any order and also as a
    /// part of a longer word. Those with all of them in the label come first.
    /// The other places are the words of the row, the title of its section and
    /// the name of its page.
    pub fn find(&self, text: &str) -> Vec<Found<'_>> {
        let text = text.to_lowercase();
        let wanted: Vec<&str> = text.split_whitespace().collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        let has_all = |text: &str| wanted.iter().all(|word| text.contains(word));
        let mut found: Vec<(bool, Found<'_>)> = Vec::new();
        for page in &self.pages {
            for section in &page.sections {
                for row in &section.rows {
                    // It comes and goes, and is no setting.
                    if matches!(row.control, Control::Note { .. }) {
                        continue;
                    }
                    let mut all = vec![row.label.as_str(), page.label.as_str()];
                    all.extend(section.title.as_deref());
                    all.extend(row.words.iter().map(String::as_str));
                    if has_all(&all.join("\n").to_lowercase()) {
                        let is_label = has_all(&row.label.to_lowercase());
                        found.push((!is_label, Found { page, row }));
                    }
                }
            }
        }
        found.sort_by_key(|(is_other, _)| *is_other);
        found.into_iter().map(|(_, found)| found).collect()
    }
}

impl Search {
    pub fn new(label: impl Into<String>, empty: impl Into<String>) -> Search {
        Search {
            label: label.into(),
            empty: empty.into(),
        }
    }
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

    /// Whether the label of this row has to stand above it. A list has no
    /// other place for it. The title of the section or of the page says what
    /// a list is that comes first, and no title is there twice.
    pub fn has_label_above(&self, at: usize) -> bool {
        self.rows.get(at).is_some_and(|row| {
            at > 0
                && matches!(row.control, Control::Items(_))
                && self.title.as_ref() != Some(&row.label)
        })
    }
}

impl Row {
    pub fn new(key: impl Into<Key>, label: impl Into<String>, control: Control) -> Row {
        Row {
            key: key.into(),
            label: label.into(),
            is_verbatim: false,
            help: None,
            words: Vec::new(),
            problem: None,
            enabled: true,
            is_managed: false,
            control,
        }
    }

    pub fn help(mut self, help: impl Into<String>) -> Row {
        self.help = Some(help.into());
        self
    }

    pub fn verbatim(mut self) -> Row {
        self.is_verbatim = true;
        self
    }

    /// Other words for the search, one list in the language of the row.
    pub fn words(mut self, words: &str) -> Row {
        self.words = words
            .split(',')
            .map(str::trim)
            .filter(|word| !word.is_empty())
            .map(str::to_owned)
            .collect();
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

    /// The user cannot change it, and these words say who can.
    pub fn manage(&mut self, words: impl Into<String>) {
        self.enabled = false;
        self.is_managed = true;
        self.help = Some(words.into());
    }

    /// The words of a note, with the problem on a line of its own below them.
    /// `None` for any other row.
    pub fn note(&self) -> Option<String> {
        let Control::Note { text, .. } = &self.control else {
            return None;
        };
        let problem = self.problem.iter().map(String::as_str);
        let lines: Vec<&str> = [text.as_str()].into_iter().chain(problem).collect();
        Some(lines.join("\n"))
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

    pub fn enabled(mut self, enabled: bool) -> Choice {
        self.enabled = enabled;
        self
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_keeps_its_words_when_something_is_wrong() {
        let note = Control::Note {
            spoken: Some("Warning".into()),
            tone: Tone::Warning,
            text: "It is not the default.".into(),
            buttons: Vec::new(),
        };
        let row = Row::new("note", "Note", note);
        assert_eq!(row.note().as_deref(), Some("It is not the default."));
        let row = row.problem("The system said no.");
        let words = "It is not the default.\nThe system said no.";
        assert_eq!(row.note().as_deref(), Some(words));
        assert_eq!(Row::new("on", "On", Control::Switch(true)).note(), None);
    }

    #[test]
    fn a_row_is_found_by_its_label_first_and_by_other_words() {
        let switch = |key: &str, label: &str| Row::new(key, label, Control::Switch(false));
        let note = Control::Note {
            spoken: None,
            tone: Tone::Plain,
            text: String::new(),
            buttons: Vec::new(),
        };
        let form = Form {
            title: "Settings".into(),
            page: "a".into(),
            pages: vec![
                Page::new(
                    "a",
                    "General",
                    vec![
                        Section::new(vec![
                            Row::new("note", "Show the Icon", note),
                            switch("icon", "Show the icon").words("tray, Menu bar"),
                        ]),
                        Section::new(vec![switch("on", "Mark it")]).title("Tray"),
                    ],
                ),
                Page::new(
                    "b",
                    "Links",
                    vec![Section::new(vec![
                        switch("menu", "Icons in the menu bar"),
                        switch("übung", "Übung"),
                    ])],
                ),
            ],
            search: Some(Search::new("Find a setting", "Nothing")),
            buttons: Vec::new(),
            reveal: None,
        };
        let find = |text: &str| -> Vec<(&str, &str)> {
            let found = form.find(text).into_iter();
            found
                .map(|found| (found.page.key.as_str(), found.row.key.as_str()))
                .collect()
        };
        assert_eq!(find("ICON"), [("a", "icon"), ("b", "menu")]);
        assert_eq!(find("icon show"), [("a", "icon")]);
        assert_eq!(find("menu bar"), [("b", "menu"), ("a", "icon")]);
        assert_eq!(find("tray"), [("a", "icon"), ("a", "on")]);
        assert_eq!(find("tray mark"), [("a", "on")]);
        assert_eq!(find("general tray icon"), [("a", "icon")]);
        assert_eq!(find("üBUNG"), [("b", "übung")]);
        assert_eq!(find("nothing"), []);
        assert_eq!(find("  "), []);
    }
}

//! The check of a description before a shell gets it.

use std::collections::HashSet;
use std::fmt;

use crate::{
    Accepts, Button, ButtonRole, Choice, Content, Control, Dialog, Entry, Frame, Key, Picker, Row,
    Section, Table, Tone,
};

/// What is wrong with a description. Each one is a mistake of the program,
/// not of the user.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Problem {
    /// A control without a key. The text is its label.
    NoKey(String),
    KeyTwice(Key),
    /// A screen reader has nothing to say. The text names the place.
    NoLabel(String),
    /// A choice, a selection or a page that is not there.
    NotThere {
        at: Key,
        key: Key,
    },
    /// A list inside the line of a list.
    NestedList(Key),
    /// More than one button for the same key of the keyboard.
    RoleTwice(Key),
    /// Two entries of the picker with one digit or letter.
    HintTwice(char),
    /// A line has more or fewer cells than there are columns.
    Cells(Key),
    /// What is said about a list has something else than a text with at most
    /// one button.
    Note(Key),
}

impl fmt::Display for Problem {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::NoKey(label) => write!(formatter, "the control {label:?} has no key"),
            Problem::KeyTwice(key) => write!(formatter, "the key {key} is used twice"),
            Problem::NoLabel(place) => write!(formatter, "{place} has no label"),
            Problem::NotThere { at, key } => {
                write!(formatter, "{at} names {key}, which is not there")
            }
            Problem::NestedList(key) => write!(formatter, "{key} is a list inside a list"),
            Problem::RoleTwice(key) => {
                write!(formatter, "{key} has the role of a button before it")
            }
            Problem::HintTwice(hint) => write!(formatter, "{hint:?} chooses two entries"),
            Problem::Cells(key) => write!(formatter, "{key} does not fit the columns"),
            Problem::Note(key) => write!(formatter, "{key} does not fit above a list"),
        }
    }
}

/// Everything that is wrong with a frame.
pub fn audit(frame: &Frame) -> Vec<Problem> {
    let mut audit = Audit::default();
    let mut keys = HashSet::new();
    for part in frame.parts() {
        if part.key.as_str().is_empty() {
            audit.found(Problem::NoKey(part.label.to_owned()));
        } else if !keys.insert(part.key) {
            audit.found(Problem::KeyTwice(part.key.clone()));
        }
        audit.label(part.label, part.key);
        if let Accepts::Choice(options) = part.accepts {
            audit.options(part.key, options);
        }
    }
    match &frame.content {
        Content::Tray(tray) => {
            audit.label(&tray.label, "the tray icon");
            audit.menu(&tray.entries);
        }
        Content::Picker(picker) => audit.picker(picker),
        Content::Form(form) => {
            audit.label(&form.title, "the window");
            if !form.pages.iter().any(|page| page.key == form.page) {
                audit.found(Problem::NotThere {
                    at: "page".into(),
                    key: form.page.clone(),
                });
            }
            for page in &form.pages {
                audit.sections(&page.sections);
            }
            audit.roles(&form.buttons);
            if let Some(search) = &form.search {
                audit.label(&search.label, "the search");
                audit.label(&search.empty, "a search without a result");
            }
        }
        Content::Table(table) => audit.table(table),
    }
    match &frame.dialog {
        Some(Dialog::Alert(alert)) => {
            audit.label(&alert.title, "the alert");
            audit.roles(&alert.buttons);
        }
        Some(Dialog::Sheet(sheet)) => {
            audit.label(&sheet.title, "the sheet");
            audit.sections(&sheet.sections);
            audit.roles(&sheet.buttons);
        }
        Some(Dialog::File(file)) => audit.label(&file.accept, "the button of the file panel"),
        None => {}
    }
    audit.problems
}

#[derive(Default)]
struct Audit {
    problems: Vec<Problem>,
}

impl Audit {
    fn found(&mut self, problem: Problem) {
        self.problems.push(problem);
    }

    fn label(&mut self, label: &str, place: impl fmt::Display) {
        if label.trim().is_empty() {
            self.found(Problem::NoLabel(place.to_string()));
        }
    }

    /// Each key must be one of those that are there.
    fn known<'a>(
        &mut self,
        at: &Key,
        keys: impl IntoIterator<Item = &'a Key>,
        is_there: impl Fn(&Key) -> bool,
    ) {
        for key in keys {
            if !is_there(key) {
                self.found(Problem::NotThere {
                    at: at.clone(),
                    key: key.clone(),
                });
            }
        }
    }

    fn options(&mut self, at: &Key, options: &[Choice]) {
        let mut keys = HashSet::new();
        for option in options {
            if option.key.as_str().is_empty() {
                self.found(Problem::NoKey(option.label.clone()));
            } else if !keys.insert(&option.key) {
                self.found(Problem::KeyTwice(option.key.clone()));
            }
            self.label(&option.label, format!("the choice {} of {at}", option.key));
        }
    }

    fn roles(&mut self, buttons: &[Button]) {
        for role in [ButtonRole::Default, ButtonRole::Cancel] {
            for button in buttons.iter().filter(|button| button.role == role).skip(1) {
                self.found(Problem::RoleTwice(button.key.clone()));
            }
        }
    }

    fn menu(&mut self, entries: &[Entry]) {
        for entry in entries {
            match entry {
                Entry::Command(command) => {
                    if let Some(alternate) = &command.alternate {
                        self.label(
                            &alternate.label,
                            format!("the alternate of {}", command.key),
                        );
                    }
                }
                Entry::Submenu(submenu) => {
                    self.label(&submenu.label, "a submenu");
                    self.menu(&submenu.entries);
                }
                Entry::Heading(text) => self.label(text, "a heading"),
                Entry::Separator => {}
            }
        }
    }

    fn picker(&mut self, picker: &Picker) {
        self.label(&picker.label, "the picker");
        self.known(&"picker".into(), &picker.focus, |key| {
            picker.entries.iter().any(|entry| entry.key == *key)
        });
        let mut hints = HashSet::new();
        for entry in &picker.entries {
            for hint in entry.digit.into_iter().chain(entry.letter) {
                if !hints.insert(hint.to_lowercase().to_string()) {
                    self.found(Problem::HintTwice(hint));
                }
            }
            self.menu(&entry.menu);
        }
        if let Some(filter) = &picker.filter {
            self.label(&filter.label, "the field that finds a browser");
        }
        if let Some(always) = &picker.always {
            self.label(&always.check.label, "the check box for a rule");
        }
        for held in &picker.held {
            self.label(&held.label, format!("the held key {:?}", held.modifier));
        }
        if let Some(sign) = &picker.sign {
            self.label(&sign.text, "the sign at the link");
        }
        if let Some(edit) = &picker.edit {
            self.label(&edit.label, "the field with the link");
            for key in edit.apply.iter().chain([&edit.cancel]) {
                if !picker
                    .actions
                    .iter()
                    .any(|action| &action.button.key == key)
                {
                    self.found(Problem::NotThere {
                        at: edit.key.clone(),
                        key: key.clone(),
                    });
                }
            }
        }
        for action in &picker.actions {
            self.label(
                &action.button.label,
                format!("the action {}", action.button.key),
            );
        }
        if let Some(code) = &picker.code {
            self.label(&code.text, "the code");
            self.known(&"code".into(), &Some(code.beside.clone()), |key| {
                picker.actions.iter().any(|it| it.button.key == *key)
            });
        }
    }

    fn sections(&mut self, sections: &[Section]) {
        for section in sections {
            self.rows(&section.rows, false);
        }
    }

    fn rows(&mut self, rows: &[Row], in_item: bool) {
        for row in rows {
            match &row.control {
                Control::Choice { options, chosen } => {
                    self.known(&row.key, chosen, |key| {
                        options.iter().any(|option| option.key == *key)
                    });
                }
                Control::Note {
                    tone: Tone::Success | Tone::Warning | Tone::Error,
                    spoken,
                    ..
                } => {
                    self.label(
                        spoken.as_deref().unwrap_or_default(),
                        format!("the sign of {}", row.key),
                    );
                }
                Control::Shortcut(recorder) => {
                    for text in [&recorder.empty, &recorder.waiting, &recorder.clear] {
                        self.label(text, format!("a state of {}", row.key));
                    }
                }
                Control::Items(items) => {
                    if in_item {
                        self.found(Problem::NestedList(row.key.clone()));
                    }
                    self.known(&row.key, &items.selected, |key| {
                        items.items.iter().any(|item| item.key == *key)
                    });
                    for item in &items.items {
                        self.rows(&item.rows, true);
                        self.menu(&item.menu);
                    }
                    if let Some(remove) = &items.remove {
                        self.label(remove, format!("the removal in {}", row.key));
                    }
                    if let Some(reorder) = &items.reorder {
                        self.label(&reorder.up, format!("the way up in {}", row.key));
                        self.label(&reorder.down, format!("the way down in {}", row.key));
                    }
                }
                _ => {}
            }
        }
    }

    fn table(&mut self, table: &Table) {
        self.label(&table.title, "the window");
        self.rows(&table.tools, false);
        self.rows(&table.notes, false);
        for note in &table.notes {
            if !matches!(&note.control, Control::Note { buttons, .. } if buttons.len() <= 1) {
                self.found(Problem::Note(note.key.clone()));
            }
        }
        self.roles(&table.buttons);
        for column in &table.columns {
            self.label(&column.label, "a column");
        }
        let records = || table.groups.iter().flat_map(|group| &group.records);
        self.known(&table.key, &table.selected, |key| {
            records().any(|record| record.key == *key)
        });
        for record in records() {
            if record.cells.len() != table.columns.len() {
                self.found(Problem::Cells(record.key.clone()));
            }
            self.menu(&record.menu);
        }
    }
}

//! The walk through a description: every control, in reading order.

use crate::{
    Button, Choice, Content, Control, Dialog, Entry, Form, Frame, Item, Items, Key, PickerEntry,
    Record, Row, Section, Table,
};

/// A control as the walk finds it.
#[derive(Clone, Copy, Debug)]
pub struct Part<'a> {
    pub key: &'a Key,
    /// What a screen reader says.
    pub label: &'a str,
    pub enabled: bool,
    /// The control is in the dialog in front of the window.
    pub in_dialog: bool,
    pub accepts: Accepts<'a>,
}

/// What the user can do with a control.
#[derive(Clone, Copy, Debug)]
pub enum Accepts<'a> {
    /// Text to read.
    Nothing,
    Press,
    Switch,
    Text,
    Time,
    Choice(&'a [Choice]),
    Shortcut,
    Items(&'a Items),
    /// A list to read, with its lines.
    Records(&'a Table),
    Files,
}

impl Frame {
    /// Every control of the window and of the dialog in front of it.
    pub fn parts(&self) -> Vec<Part<'_>> {
        let mut walk = Walk {
            parts: Vec::new(),
            in_dialog: false,
        };
        match &self.content {
            Content::Tray(tray) => walk.menu(&tray.entries, true),
            Content::Picker(picker) => {
                if let Some(filter) = &picker.filter {
                    walk.add(&filter.key, &filter.label, true, Accepts::Text);
                }
                let can_choose = !picker.is_blocked();
                for entry in &picker.entries {
                    walk.entry(entry, can_choose);
                }
                if let Some(edit) = &picker.edit {
                    walk.add(&edit.key, &edit.label, true, Accepts::Text);
                }
                if let Some(always) = &picker.always {
                    let check = &always.check;
                    walk.add(&check.key, &check.label, true, Accepts::Switch);
                }
                if let Some(waiting) = &picker.waiting {
                    let links = waiting.links.iter().map(|link| &link.check);
                    for check in std::iter::once(&waiting.all).chain(links) {
                        walk.add(&check.key, &check.label, true, Accepts::Switch);
                    }
                    walk.buttons(&waiting.buttons, true);
                }
                for action in &picker.actions {
                    walk.button(&action.button, true);
                }
            }
            Content::Form(form) => walk.form(form),
            Content::Table(table) => {
                walk.rows(&table.tools, true);
                walk.rows(&table.notes, true);
                walk.add(&table.key, &table.label, true, Accepts::Records(table));
                for record in table.groups.iter().flat_map(|group| &group.records) {
                    walk.record(record);
                }
                walk.buttons(&table.buttons, true);
            }
        }
        walk.in_dialog = true;
        match &self.dialog {
            Some(Dialog::Alert(alert)) => walk.buttons(&alert.buttons, true),
            Some(Dialog::Sheet(sheet)) => {
                walk.sections(&sheet.sections);
                walk.buttons(&sheet.buttons, true);
            }
            Some(Dialog::File(file)) => walk.add(&file.key, &file.title, true, Accepts::Files),
            None => {}
        }
        walk.parts
    }
}

struct Walk<'a> {
    parts: Vec<Part<'a>>,
    in_dialog: bool,
}

impl<'a> Walk<'a> {
    fn add(&mut self, key: &'a Key, label: &'a str, enabled: bool, accepts: Accepts<'a>) {
        self.parts.push(Part {
            key,
            label,
            enabled,
            in_dialog: self.in_dialog,
            accepts,
        });
    }

    fn button(&mut self, button: &'a Button, enabled: bool) {
        self.add(
            &button.key,
            &button.label,
            enabled && button.enabled,
            Accepts::Press,
        );
    }

    fn buttons(&mut self, buttons: &'a [Button], enabled: bool) {
        for button in buttons {
            self.button(button, enabled);
        }
    }

    fn menu(&mut self, entries: &'a [Entry], enabled: bool) {
        for entry in entries {
            match entry {
                Entry::Command(command) => self.add(
                    &command.key,
                    &command.label,
                    enabled && command.enabled,
                    Accepts::Press,
                ),
                Entry::Submenu(submenu) => self.menu(&submenu.entries, enabled && submenu.enabled),
                Entry::Heading(_) | Entry::Separator => {}
            }
        }
    }

    fn entry(&mut self, entry: &'a PickerEntry, enabled: bool) {
        self.add(&entry.key, &entry.label, enabled, Accepts::Press);
        self.menu(&entry.menu, enabled);
    }

    fn form(&mut self, form: &'a Form) {
        for page in &form.pages {
            self.add(&page.key, &page.label, true, Accepts::Press);
            self.sections(&page.sections);
        }
        self.buttons(&form.buttons, true);
    }

    fn sections(&mut self, sections: &'a [Section]) {
        for section in sections {
            self.rows(&section.rows, true);
        }
    }

    fn rows(&mut self, rows: &'a [Row], enabled: bool) {
        for row in rows {
            let enabled = enabled && row.enabled;
            let accepts = match &row.control {
                Control::Switch(_) => Accepts::Switch,
                Control::Choice { options, .. } => Accepts::Choice(options),
                Control::Text(_) => Accepts::Text,
                Control::Time(_) => Accepts::Time,
                Control::Value { .. } | Control::Buttons(_) | Control::Note { .. } => {
                    Accepts::Nothing
                }
                Control::Shortcut(_) => Accepts::Shortcut,
                Control::Items(items) => Accepts::Items(items),
            };
            self.add(&row.key, &row.label, enabled, accepts);
            match &row.control {
                Control::Buttons(buttons) | Control::Note { buttons, .. } => {
                    self.buttons(buttons, enabled);
                }
                Control::Items(items) => {
                    items.items.iter().for_each(|item| self.item(item, enabled));
                    self.buttons(&items.buttons, enabled);
                }
                _ => {}
            }
        }
    }

    /// The item itself takes no event: its list does.
    fn item(&mut self, item: &'a Item, enabled: bool) {
        self.add(&item.key, &item.label, enabled, Accepts::Nothing);
        self.rows(&item.rows, enabled);
        self.menu(&item.menu, enabled);
    }

    fn record(&mut self, record: &'a Record) {
        self.add(&record.key, &record.label, true, Accepts::Nothing);
        self.menu(&record.menu, true);
    }
}

//! What a surface shows now, and which events still belong to it.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{
    Accepts, Choice, Content, Dialog, Items, Key, Modifier, Shortcut, Surface, Table, Time,
};

/// The number of one description. No two descriptions of a running program
/// have the same one, not even those of a window that closed and opened again.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Serial(u64);

impl Serial {
    fn next() -> Serial {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Serial(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// What a shell draws.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Frame {
    pub surface: Surface,
    /// The reading direction of the interface. Data such as an address
    /// keeps its own direction.
    pub is_rtl: bool,
    pub serial: Serial,
    pub content: Content,
    pub dialog: Option<Dialog>,
}

/// What the user did.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Event {
    pub surface: Surface,
    /// The serial number of the frame the user saw.
    pub serial: Serial,
    pub action: Action,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action {
    /// The user closed the dialog in front, or the window if there is none.
    Dismissed,
    /// Another window took the keyboard from the picker. No link was canceled.
    FocusLost,
    /// The user used the control with this key.
    Used(Key, Change),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    /// A button, a menu entry, an entry of the picker or the name of a page,
    /// with the keys held at that moment.
    Pressed(Vec<Modifier>),
    Switched(bool),
    Chosen(Key),
    /// The whole text of a field.
    Typed(String),
    /// The time of day in a field for one.
    Timed(Time),
    /// `None` when the user emptied the field.
    Recorded(Option<Shortcut>),
    /// The selected items of a list.
    Selected(Vec<Key>),
    /// An item was opened, by a double click or by Return.
    Opened(Key),
    Removed(Vec<Key>),
    /// The user copied these lines of a list, with the usual shortcut.
    Copied(Vec<Key>),
    /// The item goes before another one, or to the end.
    Moved {
        item: Key,
        before: Option<Key>,
    },
    /// The files from the panel, or the bundle, the program or the desktop
    /// entry of an app.
    Files(Vec<crate::SelectedPath>),
}

/// Why an event does not count.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    /// The surface shows something newer than what the user saw.
    Late,
    /// The event belongs to another surface.
    OtherSurface,
    UnknownKey(Key),
    Disabled(Key),
    /// A dialog is in front of the control.
    Covered(Key),
    /// The control cannot do this.
    Unfit(Key),
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refused::Late => formatter.write_str("the window has changed since"),
            Refused::OtherSurface => formatter.write_str("the event is for another window"),
            Refused::UnknownKey(key) => write!(formatter, "there is no control {key}"),
            Refused::Disabled(key) => write!(formatter, "the control {key} is disabled"),
            Refused::Covered(key) => write!(formatter, "a dialog is in front of {key}"),
            Refused::Unfit(key) => write!(formatter, "the control {key} cannot do this"),
        }
    }
}

impl std::error::Error for Refused {}

/// One open surface, held by the application.
#[derive(Clone, Debug)]
pub struct Screen {
    frame: Frame,
    /// The number of the first frame.
    opened: Serial,
}

impl Screen {
    /// `None` when this surface is described by another kind of content.
    pub fn new(surface: Surface, content: Content) -> Option<Screen> {
        let opened = Serial::next();
        surface.shows(&content).then_some(Screen {
            frame: Frame {
                surface,
                serial: opened,
                is_rtl: false,
                content,
                dialog: None,
            },
            opened,
        })
    }

    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Takes a new state and returns the frame to draw. `None` means that
    /// there is nothing to draw: the state is the same, or it belongs to
    /// another kind of surface.
    pub fn update(&mut self, content: Content, dialog: Option<Dialog>) -> Option<&Frame> {
        let is_same = self.frame.content == content && self.frame.dialog == dialog;
        if is_same || !self.frame.surface.shows(&content) {
            return None;
        }
        self.frame.serial = Serial::next();
        self.frame.content = content;
        self.frame.dialog = dialog;
        Some(&self.frame)
    }

    /// Checks an event. Only one that this returns `Ok` for may be applied.
    pub fn check(&self, event: &Event) -> Result<(), Refused> {
        if event.surface != self.frame.surface
            || (event.action == Action::FocusLost && event.surface != Surface::Picker)
        {
            return Err(Refused::OtherSurface);
        }
        // The keys of such a list never get another meaning, so an event for
        // an earlier frame of this window is as good as one for the last. In
        // the picker and among the waiting links another link can come at the
        // moment of the answer.
        let is_live = match &self.frame.content {
            Content::Table(table) => table.follows,
            _ => matches!(self.frame.surface, Surface::Picker | Surface::Waiting),
        };
        let is_ours = is_live && (self.opened..=self.frame.serial).contains(&event.serial);
        if event.serial != self.frame.serial && !is_ours {
            return Err(Refused::Late);
        }
        let Action::Used(key, change) = &event.action else {
            return Ok(());
        };
        let parts = self.frame.parts();
        let part = parts
            .iter()
            .find(|part| part.key == key)
            .ok_or_else(|| Refused::UnknownKey(key.clone()))?;
        if self.frame.dialog.is_some() && !part.in_dialog {
            return Err(Refused::Covered(key.clone()));
        }
        if !part.enabled {
            return Err(Refused::Disabled(key.clone()));
        }
        if fits(part.accepts, change) {
            Ok(())
        } else {
            Err(Refused::Unfit(key.clone()))
        }
    }
}

fn fits(accepts: Accepts<'_>, change: &Change) -> bool {
    let offers = |options: &[Choice], key: &Key| {
        options
            .iter()
            .any(|option| option.key == *key && option.enabled)
    };
    match (accepts, change) {
        (Accepts::Press, Change::Pressed(_))
        | (Accepts::Switch, Change::Switched(_))
        | (Accepts::Text, Change::Typed(_))
        | (Accepts::Shortcut, Change::Recorded(_)) => true,
        (Accepts::Time, Change::Timed(time)) => time.hour < 24 && time.minute < 60,
        (Accepts::Choice(options), Change::Chosen(key)) => offers(options, key),
        (Accepts::Files, Change::Files(files)) => !files.is_empty(),
        (Accepts::Items(items), change) => fits_items(items, change),
        (Accepts::Records(table), change) => fits_records(table, change),
        _ => false,
    }
}

fn fits_items(items: &Items, change: &Change) -> bool {
    let has = |key: &Key| items.items.iter().any(|item| item.key == *key);
    match change {
        Change::Selected(keys) => keys.iter().all(has),
        Change::Opened(key) => has(key),
        Change::Removed(keys) => items.remove.is_some() && !keys.is_empty() && keys.iter().all(has),
        Change::Moved { item, before } => {
            items.reorder.is_some() && has(item) && before.as_ref().is_none_or(has)
        }
        _ => false,
    }
}

fn fits_records(table: &Table, change: &Change) -> bool {
    let has = |key: &Key| {
        table
            .groups
            .iter()
            .flat_map(|group| &group.records)
            .any(|record| record.key == *key)
    };
    match change {
        Change::Selected(keys) => keys.iter().all(has),
        Change::Opened(key) => has(key),
        Change::Copied(keys) => !keys.is_empty() && keys.iter().all(has),
        Change::Removed(keys) => table.removes && !keys.is_empty() && keys.iter().all(has),
        _ => false,
    }
}

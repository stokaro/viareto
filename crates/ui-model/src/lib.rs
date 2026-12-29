//! What Viareto shows, without a toolkit.
//!
//! Viareto has no window of its own design. Every surface is drawn with the
//! platform's controls: AppKit on macOS, the Windows shell on Windows,
//! GTK and libadwaita on Linux. This crate describes a surface as data, and a
//! shell reports what the user did as an event. The application applies the
//! event and answers with a new description, so a window keeps no state of
//! its own and all three shells behave the same.
//!
//! The parts:
//!
//! - [`Content`] is what a surface shows: a [`Tray`], a [`Picker`], a [`Form`]
//!   or a [`Table`].
//! - [`Screen`] holds what one surface shows now and refuses events that do
//!   not belong to it.
//! - [`Frame`] is what a shell gets to draw, [`Event`] is what it reports.
//! - [`Shell`] is the way from the application to the windows, [`Signal`] the
//!   way back.
//! - [`audit`] finds what a shell could not draw or a screen reader could not
//!   read.
//! - `samples`, behind the feature of the same name, has one filled
//!   description per surface for tests and for trying a shell.
//!
//! Every text arrives in the user's language and ready to show. The crate has
//! no dependencies. The shells know neither the core nor each other.
//! `docs/interface.md` has the contract of a shell, `docs/architecture.md`
//! the boundary rules.

mod audit;
mod base;
mod dialog;
mod form;
pub mod linux_keys;
mod menu;
mod part;
mod picker;
mod place;
#[cfg(feature = "samples")]
pub mod samples;
mod screen;
mod shell;
mod table;

pub use audit::{Problem, audit};
pub use base::{
    Badge, Button, ButtonLook, ButtonRole, Icon, Key, KeyName, Modifier, Shortcut, Size, Symbol,
    Tone, is_light,
};
pub use dialog::{Alert, Dialog, FileDialog, FileKind, FileUse, SelectedPath, Sheet};
pub use form::{
    Choice, Control, Form, Found, Item, Items, Page, Recorder, Reorder, Reveal, Row, Search,
    Section, TextField, TextKind, Time,
};
pub use menu::{Alternate, Command, Entry, MARK, Mark, Submenu, Tray};
pub use part::{Accepts, Part};
pub use picker::{
    Always, Check, Code, Edit, Filter, Held, Layout, Picker, PickerAction, PickerEntry, Sign, Spot,
    Step, Waiting, WaitingLink,
};
pub use place::{Area, Opening, Point};
pub use screen::{Action, Change, Event, Frame, Refused, Screen, Serial};
pub use shell::{
    Arrived, Extent, Listened, Notice, Origin, Piece, Selected, Sender, Shell, ShellProblem,
    Signal, Taken,
};
pub use table::{Cell, Column, Group, Record, Room, Table};

/// A surface a shell draws.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Surface {
    /// The menu of the menu bar or tray icon.
    TrayMenu,
    /// The browser picker that appears for a link.
    Picker,
    /// The window where each waiting link gets a destination of its own.
    Waiting,
    /// The settings window, with its pages.
    Settings,
    /// The editor of one rule, with its test field.
    RuleEditor,
    /// The editor of a link transformation script, with its test run.
    ScriptEditor,
    /// The list of the last opened links.
    History,
    /// The live log of what happened to each link.
    Log,
    /// The first-run window that asks to become the default browser.
    Welcome,
}

impl Surface {
    pub const ALL: [Surface; 9] = [
        Surface::TrayMenu,
        Surface::Picker,
        Surface::Waiting,
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::History,
        Surface::Log,
        Surface::Welcome,
    ];

    /// The name in documents and diagnostics.
    pub const fn name(self) -> &'static str {
        match self {
            Surface::TrayMenu => "tray menu",
            Surface::Picker => "browser picker",
            Surface::Waiting => "waiting links",
            Surface::Settings => "settings",
            Surface::RuleEditor => "rule editor",
            Surface::ScriptEditor => "script editor",
            Surface::History => "history",
            Surface::Log => "log",
            Surface::Welcome => "welcome",
        }
    }

    /// Whether this surface is described by this kind of content.
    pub const fn shows(self, content: &Content) -> bool {
        match self {
            Surface::TrayMenu => matches!(content, Content::Tray(_)),
            Surface::Picker => matches!(content, Content::Picker(_)),
            Surface::Waiting
            | Surface::Settings
            | Surface::RuleEditor
            | Surface::ScriptEditor
            | Surface::Welcome => matches!(content, Content::Form(_)),
            Surface::History | Surface::Log => matches!(content, Content::Table(_)),
        }
    }
}

/// What a surface shows.
#[derive(Clone, Debug, Eq, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "a surface has one content, so nothing keeps many of them"
)]
pub enum Content {
    Tray(Tray),
    Picker(Picker),
    Form(Form),
    Table(Table),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_has_its_own_name() {
        for (index, surface) in Surface::ALL.iter().enumerate() {
            assert!(!surface.name().is_empty());
            assert!(
                Surface::ALL[..index]
                    .iter()
                    .all(|other| other.name() != surface.name())
            );
        }
    }
}

//! Viareto's shell on Linux desktops.
//!
//! The picker, the settings, the editors, the lists, the welcome window and
//! the dialogs use GTK 4 and libadwaita, driven by the descriptions in
//! `viareto-ui-model`. The panel of the desktop draws the tray icon and its
//! menu. A Qt shell for KDE Plasma is a separate decision, see
//! `docs/decisions/ui-toolkit.md`.
//!
//! License: MIT, like the core, so a distribution can build and package the
//! whole Linux application.
//!
//! On the other systems the crate is empty, so that the whole workspace
//! builds everywhere.
#![cfg(target_os = "linux")]

use gtk::gio as desktop_io;

#[path = "../../../shared/linux/bus.rs"]
mod bus;
mod calendar;
mod choices;
#[path = "../../../shared/linux/calendar.rs"]
mod dates;
mod dialog;
mod field;
mod form;
mod front;
mod images;
mod keys;
mod layer;
mod link;
mod list;
mod menu;
mod native;
#[path = "../../../shared/linux/notices.rs"]
mod notices;
#[path = "../../../shared/linux/panel.rs"]
mod panel;
mod picker;
#[cfg(feature = "probe")]
pub mod probe;
mod search;
mod shell;
#[path = "../../../shared/linux/shortcuts.rs"]
mod shortcuts;
#[path = "../../../shared/linux/signs.rs"]
mod signs;
mod table;
mod tray;
mod tray_menu;
use tray::post as post_panel;
mod waiting;
mod window;
mod x11;

use tray_menu::close as close_menu;

fn x_display() -> Option<String> {
    gtk::gdk::Display::default().and_then(|display| x11::name(&display))
}

use std::fmt;

use viareto_ui_model::{Extent, Frame, Key, Notice, Shell, Shortcut, Signal, Surface};

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "GTK 4 and libadwaita";

pub use calendar::{day, time};

/// The surfaces this shell draws today. It grows as each one is built.
pub const fn surfaces() -> &'static [Surface] {
    &[
        Surface::TrayMenu,
        Surface::Picker,
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::History,
        Surface::Log,
        Surface::Welcome,
        Surface::Waiting,
    ]
}

/// The way to the windows, from any thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct LinuxShell;

impl Shell for LinuxShell {
    fn show(&self, frame: &Frame) {
        let frame = frame.clone();
        shell::on_main(move || shell::show(frame));
    }

    fn hide(&self, surface: Surface) {
        shell::on_main(move || shell::hide(surface));
    }

    fn size(&self, sizes: &[(Surface, Extent)]) {
        let sizes = sizes.to_vec();
        shell::on_main(move || shell::with(|state| state.sizes = sizes));
    }

    fn pass(&self, token: &str) {
        let token = token.to_owned();
        shell::on_main(move || shell::pass(token));
    }

    fn ask_for_notices(&self) {
        shell::on_main(notices::ask);
    }

    fn notify(&self, notice: &Notice) {
        let notice = notice.clone();
        shell::on_main(move || notices::show(notice));
    }

    fn withdraw(&self, notice: &Key) {
        let notice = notice.clone();
        shell::on_main(move || notices::withdraw(notice));
    }

    fn listen(&self, shortcuts: &[(Key, Shortcut)]) {
        let wanted = shortcuts.to_vec();
        shell::on_main(move || shortcuts::listen(wanted));
    }

    fn open_menu(&self) {
        shell::on_main(|| tray_menu::open(shell::with(|state| state.token.take())));
    }

    fn say(&self, surface: Surface, words: &str) {
        let words = words.to_owned();
        shell::on_main(move || window::say(surface, &words));
    }

    fn close(&self) {
        shell::on_main(shell::close);
    }

    fn quit(&self) {
        shell::on_main(shell::quit);
    }
}

/// There is no desktop to draw on.
#[derive(Clone, Debug)]
pub struct NoDisplay(String);

impl fmt::Display for NoDisplay {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the windows need a desktop: {}", self.0)
    }
}

impl std::error::Error for NoDisplay {}

/// Whether there is a desktop to draw on. Call it on the thread that will run
/// the shell.
pub fn look_for_display() -> Result<(), NoDisplay> {
    shell::look_for_display()
}

/// Runs the shell until the program ends. `report` gets the signals on the
/// thread that called this, so it must not wait for anything.
pub fn run(report: impl Fn(Signal) + 'static) -> Result<(), NoDisplay> {
    shell::run(report)
}

/// Takes the calls of the desktop over the session bus for an application that
/// cannot take them itself. It needs no display, and returns when no call came
/// for a while.
pub fn stand_in(report: impl Fn(Signal) + 'static) -> Result<(), impl fmt::Display> {
    shell::stand_in(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_built_surfaces_are_claimed() {
        assert_eq!(surfaces().len(), Surface::ALL.len());
        assert!(!TOOLKIT.is_empty());
    }
}

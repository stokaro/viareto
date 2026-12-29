//! Viareto's shell on Windows.
//!
//! The windows are WinUI 3, driven by the descriptions in `viareto-ui-model`.
//! WinUI is not a part of Windows: `cargo xtask windows-runtime` brings its
//! files, and they lie beside the program. `docs/decisions/ui-toolkit.md` has
//! the reasons.
//!
//! The calls into Windows and WinUI that need unsafe code are in the private
//! module `native`. Calls the command-line program also needs go to
//! `viareto-system`.
//!
//! License: PolyForm Strict 1.0.0, see `LICENSE` in this folder and
//! `docs/decisions/licensing.md`.
//!
//! On the other systems the crate is empty, so that the whole workspace
//! builds everywhere.
#![cfg(windows)]

mod choices;
mod dialog;
mod field;
mod form;
mod images;
mod keys;
mod link;
mod list;
mod menu;
mod native;
mod notices;
mod picker;
#[cfg(feature = "probe")]
pub mod probe;
mod search;
mod shell;
mod shortcuts;
mod table;
mod tray;
mod ui;
mod waiting;
mod window;

use std::fmt;
use std::path::Path;
use std::time::Duration;

use viareto_ui_model::{Alert, Extent, Frame, Key, Notice, Shell, Shortcut, Signal, Surface};

pub use native::receive::{has_share_target, receive_share};

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "WinUI 3";

/// The surfaces this shell draws today.
pub const fn surfaces() -> &'static [Surface] {
    &Surface::ALL
}

/// The shell on the thread of the windows. It can be used from any thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct WindowsShell;

impl Shell for WindowsShell {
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

    fn ask_for_notices(&self) {
        shell::on_main(notices::ask);
    }

    fn notify(&self, notice: &Notice) {
        let notice = notice.clone();
        shell::on_main(move || notices::show(&notice));
    }

    fn withdraw(&self, notice: &Key) {
        let notice = notice.clone();
        shell::on_main(move || notices::withdraw(&notice));
    }

    fn listen(&self, shortcuts: &[(Key, Shortcut)]) {
        let shortcuts = shortcuts.to_vec();
        shell::on_main(move || shortcuts::listen(shortcuts));
    }

    fn open_menu(&self) {
        shell::on_main(tray::open_menu);
    }

    fn say(&self, surface: Surface, words: &str) {
        let words = words.to_owned();
        shell::on_main(move || ui::failed(window::say(surface, &words)));
    }

    fn quit(&self) {
        // Windows may wait for this on the thread of the shell.
        native::tray::done();
        shell::on_main(shell::quit);
    }
}

/// The windows cannot be drawn.
#[derive(Clone, Debug)]
pub struct NoWindows(String);

impl fmt::Display for NoWindows {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "the windows cannot be drawn: {}", self.0)
    }
}

impl std::error::Error for NoWindows {}

/// Whether this process can show windows. It needs a desktop that somebody
/// can see, and the files of WinUI beside the program.
pub fn look_for_display() -> Result<(), NoWindows> {
    shell::look_for_display()
}

/// Runs the shell until the program ends. `report` gets the signals on the
/// thread that called this, so it must not wait for anything. A process can
/// do this once.
pub fn run(report: impl Fn(Signal) + 'static) -> Result<(), NoWindows> {
    shell::run(report)
}

/// Asks a question without any other window, and waits for the answer. Returns
/// the key of the button, or nothing when the user closed the question or it
/// could not be shown.
pub fn ask(alert: &Alert) -> Option<Key> {
    let message = tray::message(window::PROGRAM, alert);
    let at = native::message::ask_here(&message).ok()??;
    alert.buttons.get(at).map(|button| button.key.clone())
}

/// Ends the application that runs from this file or is starting, and waits for
/// that. Returns whether none runs any more.
pub fn end_running(program: &Path, limit: Duration) -> bool {
    native::running::end(program, limit)
}

/// Lets an installer that has to end the application start it again, with
/// these arguments.
pub fn come_back_after_update(arguments: &str) {
    native::tray::come_back_after_update(arguments);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_is_drawn() {
        assert_eq!(surfaces(), Surface::ALL);
        assert!(!TOOLKIT.is_empty());
    }
}

//! Viareto's shell on macOS.
//!
//! The menu bar item, the browser picker and the windows are AppKit objects,
//! driven by the descriptions in `viareto-ui-model`. Links from Launch
//! Services enter the application here.
//!
//! This crate is the only place for Objective-C interoperation of the
//! window. It is confined to the private module `native`, which documents its
//! safety contract; the rest of the workspace forbids unsafe code. Calls the
//! command-line program also needs go to `viareto-system`.
//!
//! License: PolyForm Strict 1.0.0, see `LICENSE` in this folder and
//! `docs/decisions/licensing.md`.
//!
//! On the other systems the crate is empty, so that the whole workspace
//! builds everywhere.
#![cfg(target_os = "macos")]

mod native;
pub mod share;
#[cfg(feature = "billing")]
pub mod store;
#[cfg(feature = "updates")]
pub mod updates;

use std::fmt;
use std::path::Path;

use objc2::MainThreadMarker;
use viareto_ui_model::{Frame, Key, Notice, Picker, Shell, Shortcut, Signal, Surface};

/// Drives the shell without anything on the screen, for the tests.
#[cfg(feature = "probe")]
pub use native::probe;

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "AppKit";

/// The surfaces this shell draws today: all of them.
pub const fn surfaces() -> &'static [Surface] {
    &Surface::ALL
}

/// The way to the windows, from any thread.
#[derive(Clone, Copy, Debug, Default)]
pub struct MacShell;

impl Shell for MacShell {
    fn show(&self, frame: &Frame) {
        let frame = frame.clone();
        native::on_main(move |mtm| native::show(frame, mtm));
    }

    fn hide(&self, surface: Surface) {
        native::on_main(move |mtm| native::hide(surface, mtm));
    }

    fn prepare(&self, picker: &Picker) {
        let picker = picker.clone();
        native::on_main(move |mtm| native::prepare(&picker, mtm));
    }

    fn claim_links(&self) -> bool {
        native::on_main(native::claim_links);
        true
    }

    fn give_links_to(&self, app: &Path) -> bool {
        let app = app.to_owned();
        native::on_main(move |mtm| native::give_links_to(&app, mtm));
        true
    }

    fn ask_for_notices(&self) {
        native::on_main(native::ask_for_notices);
    }

    fn notify(&self, notice: &Notice) {
        let notice = notice.clone();
        native::on_main(move |mtm| native::notify(notice, mtm));
    }

    fn withdraw(&self, notice: &Key) {
        let notice = notice.clone();
        native::on_main(move |mtm| native::withdraw(&notice, mtm));
    }

    fn listen(&self, shortcuts: &[(Key, Shortcut)]) {
        let shortcuts = shortcuts.to_vec();
        native::on_main(move |mtm| native::listen(shortcuts, mtm));
    }

    fn open_menu(&self) {
        native::on_main(native::open_menu);
    }

    fn say(&self, _: Surface, words: &str) {
        let words = words.to_owned();
        native::on_main(move |mtm| native::say(&words, mtm));
    }

    fn quit(&self) {
        native::on_main(native::quit);
    }
}

/// AppKit runs only on the thread that started the program.
#[derive(Clone, Copy, Debug)]
pub struct NotMainThread;

impl fmt::Display for NotMainThread {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the windows of macOS need the main thread")
    }
}

impl std::error::Error for NotMainThread {}

/// Runs the shell until the program ends. `report` gets the signals on the
/// main thread, so it must not wait for anything.
pub fn run(report: impl Fn(Signal) + 'static) -> Result<(), NotMainThread> {
    let mtm = MainThreadMarker::new().ok_or(NotMainThread)?;
    native::run(report, mtm);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_built_surfaces_are_claimed() {
        assert_eq!(surfaces(), Surface::ALL);
        assert!(!TOOLKIT.is_empty());
    }

    #[test]
    fn another_thread_cannot_run_the_windows() {
        let result = std::thread::spawn(|| run(|_| {}).is_err()).join();
        assert!(result.unwrap());
    }
}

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

mod dialog;
mod field;
mod form;
mod images;
mod keys;
mod list;
mod menu;
mod native;
mod picker;
#[cfg(feature = "probe")]
pub mod probe;
mod shell;
mod table;
mod ui;
mod window;

use std::fmt;

use viareto_ui_model::{Frame, Shell, Signal, Surface};

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "WinUI 3";

/// The surfaces this shell draws today. It grows as each one is built.
pub const fn surfaces() -> &'static [Surface] {
    &[
        Surface::Settings,
        Surface::RuleEditor,
        Surface::ScriptEditor,
        Surface::Welcome,
        Surface::Picker,
        Surface::History,
        Surface::Log,
    ]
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

    fn quit(&self) {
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

/// Runs the shell until the program ends. `report` gets the signals on the
/// thread that called this, so it must not wait for anything. A process can
/// do this once.
pub fn run(report: impl Fn(Signal) + 'static) -> Result<(), NoWindows> {
    shell::run(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_built_surfaces_are_claimed() {
        assert_eq!(surfaces().len(), 7);
        assert!(!TOOLKIT.is_empty());
    }
}

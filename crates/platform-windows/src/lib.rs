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

mod native;
mod shell;

use std::fmt;

use viareto_ui_model::{Signal, Surface};

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "WinUI 3";

/// The surfaces this shell draws today. It grows as each one is built.
pub const fn surfaces() -> &'static [Surface] {
    &[]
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

/// Ends the shell, from any thread.
pub fn quit() {
    shell::on_main(shell::quit);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_surface_is_claimed_before_it_is_built() {
        assert!(surfaces().is_empty());
        assert!(!TOOLKIT.is_empty());
    }
}

//! Viareto's shell on Windows.
//!
//! The notification area icon and its menu, the browser picker window, the
//! settings window and the task dialogs are Windows controls, driven by the
//! descriptions in `viareto-ui-model`.
//!
//! This crate is the only place for Win32 and WinRT calls of the window. Keep
//! them in a private module with a recorded audit; the rest of the workspace
//! forbids unsafe code. Calls the command-line program also needs go to
//! `viareto-system`.
//!
//! License: PolyForm Strict 1.0.0, see `LICENSE` in this folder and
//! `docs/decisions/licensing.md`.

use viareto_ui_model::Surface;

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "Windows shell controls";

/// The surfaces this shell draws today. It grows as each one is built.
pub const fn surfaces() -> &'static [Surface] {
    &[]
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

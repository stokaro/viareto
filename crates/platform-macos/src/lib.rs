//! Viareto's shell on macOS.
//!
//! The menu bar item, the browser picker panel, the settings window and the
//! alerts are AppKit objects, driven by the descriptions in
//! `viareto-ui-model`. Link events from Launch Services, Handoff, the Services
//! menu and the extensions enter the application here.
//!
//! This crate is the only place for Objective-C interoperation of the
//! window. Keep it in a private module with a documented safety contract; the
//! rest of the workspace forbids unsafe code. Calls the command-line program
//! also needs go to `viareto-system`.
//!
//! License: PolyForm Strict 1.0.0, see `LICENSE` in this folder and
//! `docs/decisions/licensing.md`.

use viareto_ui_model::Surface;

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "AppKit";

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

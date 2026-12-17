//! Viareto's shell on Linux desktops.
//!
//! The status notifier item and its menu, the browser picker, the settings
//! window and the dialogs use GTK 4 and libadwaita, driven by the
//! descriptions in `viareto-ui-model`. Desktop services are reached over
//! D-Bus and the XDG portals. A Qt shell for KDE Plasma is a separate
//! decision, see `docs/decisions/ui-toolkit.md`.
//!
//! License: MIT, like the core, so a distribution can build and package the
//! whole Linux application.

use viareto_ui_model::Surface;

/// The toolkit this shell draws with, for diagnostics.
pub const TOOLKIT: &str = "GTK 4 and libadwaita";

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

//! What Viareto shows, without a toolkit.
//!
//! Viareto has no window of its own design. Every surface is drawn with the
//! platform's controls: AppKit on macOS, the Windows shell on Windows,
//! GTK and libadwaita on Linux. This crate describes a surface as data, and a
//! shell reports what the user did as an event. The application applies the
//! event and answers with a new description, so a window keeps no state of
//! its own and all three shells behave the same.
//!
//! The crate has no dependencies. The shells know neither the core nor each
//! other. `docs/architecture.md` has the boundary rules.

/// A surface a shell draws.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Surface {
    /// The menu of the menu bar or tray icon.
    TrayMenu,
    /// The browser picker that appears for a link.
    Picker,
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
    pub const ALL: [Surface; 8] = [
        Surface::TrayMenu,
        Surface::Picker,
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
            Surface::Settings => "settings",
            Surface::RuleEditor => "rule editor",
            Surface::ScriptEditor => "script editor",
            Surface::History => "history",
            Surface::Log => "log",
            Surface::Welcome => "welcome",
        }
    }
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

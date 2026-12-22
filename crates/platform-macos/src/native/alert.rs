//! The system's alert.

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSAlertStyle, NSModalResponse};
use viareto_ui_model::{Alert, ButtonRole, Key, Tone};

use super::text;

pub fn describe(wanted: &Alert, mtm: MainThreadMarker) -> Retained<NSAlert> {
    let alert = NSAlert::new(mtm);
    alert.setMessageText(&text(&wanted.title));
    alert.setInformativeText(&text(&wanted.text));
    alert.setAlertStyle(match wanted.tone {
        Tone::Error => NSAlertStyle::Critical,
        Tone::Warning => NSAlertStyle::Warning,
        _ => NSAlertStyle::Informational,
    });
    for button in &wanted.buttons {
        let view = alert.addButtonWithTitle(&text(&button.label));
        view.setEnabled(button.enabled);
        // The system gives Return to the first button, which may be the one
        // that deletes something.
        view.setKeyEquivalent(&text(match button.role {
            ButtonRole::Default => "\r",
            ButtonRole::Cancel => "\u{1b}",
            ButtonRole::Destructive | ButtonRole::Normal => "",
        }));
        view.setHasDestructiveAction(button.role == ButtonRole::Destructive);
    }
    alert
}

/// The button behind an answer. An alert that the application closed itself
/// has none.
pub fn pressed(wanted: &Alert, answer: NSModalResponse) -> Option<&Key> {
    usize::try_from(answer - NSAlertFirstButtonReturn)
        .ok()
        .and_then(|index| wanted.buttons.get(index))
        .map(|button| &button.key)
}

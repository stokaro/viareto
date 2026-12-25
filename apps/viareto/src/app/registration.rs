//! Whether Viareto is the default browser, and the way there. The settings
//! and the welcome window show the same rows.

use viareto_core::feature::Platform;
use viareto_ui_model::{Button, Control, Row, Tone};

use crate::work::Seen;

pub const BECOME_DEFAULT: &str = "become-default";

/// What came of the last time the user asked for it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum Attempt {
    #[default]
    None,
    /// The system's settings are open, and the user chooses there.
    InSettings,
    /// The user has to run this command.
    Command(String),
    Failed(String),
}

pub fn rows(seen: &Seen, attempt: &Attempt, platform: Platform) -> Vec<Row> {
    let row = match seen.standing.is_viareto {
        Some(true) => Row::new(
            "is-default",
            "Viareto is the default browser",
            Control::Note {
                tone: Tone::Success,
                text: "The links you click in other apps come to it.".to_owned(),
                buttons: Vec::new(),
            },
        ),
        Some(false) => Row::new(
            "not-default",
            "Viareto is not the default browser",
            Control::Note {
                tone: Tone::Warning,
                text: explanation(attempt, platform).to_owned(),
                buttons: vec![Button::new(BECOME_DEFAULT, "Make Default…")],
            },
        ),
        None => Row::new(
            "default-unknown",
            "Default browser",
            Control::Value {
                text: "The system does not say which browser is the default one.".to_owned(),
                tone: Tone::Secondary,
                code: false,
            },
        ),
    };
    let mut row = row.words(&["default", "links"]);
    let mut rows = Vec::new();
    if seen.standing.is_viareto != Some(true) {
        match attempt {
            Attempt::Failed(problem) => row.problem = Some(problem.clone()),
            Attempt::Command(command) => rows.push(
                Row::new(
                    "default-command",
                    "Command",
                    Control::Value {
                        text: command.clone(),
                        tone: Tone::Plain,
                        code: true,
                    },
                )
                .words(&["terminal", "xdg-settings"]),
            ),
            Attempt::None | Attempt::InSettings => {}
        }
    }
    rows.insert(0, row);
    rows
}

/// What the user has to do, after the last attempt.
pub fn explanation(attempt: &Attempt, platform: Platform) -> &'static str {
    match (attempt, platform) {
        (Attempt::Command(_), _) => {
            "This desktop does not let an app change it. Run the command below in a terminal."
        }
        // The button opens Viareto's own page on Windows 11, and the list of
        // default apps on Windows 10.
        (Attempt::InSettings, _) => {
            "On Windows 11, choose Set default at the top of the page that opened. On Windows 10, \
             choose Viareto under Web browser."
        }
        (_, Platform::Macos) => {
            "The links you click do not reach it. macOS asks you to confirm the change."
        }
        (_, Platform::Windows) => {
            "The links you click do not reach it. Windows lets you choose it in Settings."
        }
        (_, Platform::Linux) => "The links you click do not reach it.",
    }
}

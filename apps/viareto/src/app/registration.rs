//! Whether Viareto is the default browser, and the way there. The settings
//! and the welcome window show the same rows.

use viareto_core::feature::Platform;
use viareto_ui_model::{Button, Control, Notice, Row, Tone};

use crate::work::{Seen, Standing};

pub const BECOME_DEFAULT: &str = "become-default";

/// The notice that another app has taken links, and its second button.
pub const NOTICE: &str = "default-browser";
pub const DO_NOT_WARN: &str = "do-not-warn";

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
    let row = match seen.standing.is_viareto() {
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
                text: [
                    seen.standing.others.as_deref(),
                    Some(explanation(attempt, platform)),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" "),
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
    if seen.standing.is_viareto() != Some(true) {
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
        (_, Platform::Macos) => "macOS asks you to confirm a change.",
        (_, Platform::Windows) => "Windows lets you change it in Settings.",
        (_, Platform::Linux) => "One press changes it.",
    }
}

/// Says that another app has taken links. The way back is the same as in the
/// settings, and only the user goes it.
pub fn notice(standing: &Standing) -> Notice {
    let title = if standing.has_links() {
        "Some links do not come to Viareto any more"
    } else {
        "Viareto is no longer the default browser"
    };
    Notice {
        key: NOTICE.into(),
        title: title.to_owned(),
        text: standing.others.clone().unwrap_or_default(),
        buttons: vec![
            Button::new(BECOME_DEFAULT, "Make Default…"),
            Button::new(DO_NOT_WARN, "Do Not Warn Me"),
        ],
    }
}

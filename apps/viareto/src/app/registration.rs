//! Whether Viareto is the default browser, and the way there. The settings
//! and the welcome window show the same rows.

use viareto_core::feature::Platform;
use viareto_core::say;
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
            say!("default-is"),
            super::shell::note(Tone::Success, say!("default-is-text"), Vec::new()),
        ),
        Some(false) => Row::new(
            "not-default",
            say!("default-is-not"),
            super::shell::note(
                Tone::Warning,
                match &seen.standing.others {
                    Some(who) => say!(
                        "default-warning",
                        status = who.describe(),
                        action = explanation(attempt, platform),
                    ),
                    None => explanation(attempt, platform),
                },
                vec![Button::new(BECOME_DEFAULT, say!("default-make"))],
            ),
        ),
        None => Row::new(
            "default-unknown",
            say!("default-unknown"),
            Control::Value {
                text: say!("default-unknown-text"),
                tone: Tone::Secondary,
                code: false,
            },
        ),
    };
    let mut row = row.words(&say!("default-search"));
    let mut rows = Vec::new();
    if seen.standing.is_viareto() != Some(true) {
        match attempt {
            Attempt::Failed(problem) => row.problem = Some(problem.clone()),
            Attempt::Command(command) => rows.push(
                Row::new(
                    "default-command",
                    say!("default-command"),
                    Control::Value {
                        text: command.clone(),
                        tone: Tone::Plain,
                        code: true,
                    },
                )
                .words(&say!("default-command-search")),
            ),
            Attempt::None | Attempt::InSettings => {}
        }
    }
    rows.insert(0, row);
    rows
}

/// What the user has to do, after the last attempt.
pub fn explanation(attempt: &Attempt, platform: Platform) -> String {
    match (attempt, platform) {
        (Attempt::Command(_), _) => say!("default-how-command"),
        // The button opens Viareto's own page on Windows 11, and the list of
        // default apps on Windows 10.
        (Attempt::InSettings, _) => say!("default-how-settings"),
        (_, Platform::Macos) => say!("default-how-macos"),
        (_, Platform::Windows) => say!("default-how-windows"),
        (_, Platform::Linux) => say!("default-how-linux"),
    }
}

/// Says that another app has taken links. The way back is the same as in the
/// settings, and only the user goes it.
pub fn notice(standing: &Standing) -> Notice {
    let title = if standing.has_links() {
        say!("default-some-lost")
    } else {
        say!("default-lost")
    };
    Notice {
        action: say!("notice-show"),
        key: NOTICE.into(),
        title,
        text: standing
            .others
            .as_ref()
            .map(|who| who.describe())
            .unwrap_or_default(),
        buttons: vec![
            Button::new(BECOME_DEFAULT, say!("default-make")),
            Button::new(DO_NOT_WARN, say!("default-do-not-warn")),
        ],
    }
}

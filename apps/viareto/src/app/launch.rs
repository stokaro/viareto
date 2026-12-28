//! The arguments that a browser gets from a rule or from the list of browsers.

use viareto_core::say;
use viareto_core::target::{LINK, Launch};
use viareto_ui_model::{Control, Row, Size, TextField, TextKind};

/// The field with the arguments.
pub const ARGUMENTS: &str = "launch-arguments";
pub const ALLOW: &str = "allow-arguments";

/// What came from a file with these arguments.
#[derive(Clone, Copy, Debug)]
pub enum Whose {
    /// The rule in the editor.
    Rule,
    /// The arguments alone.
    Several,
}

/// The field, and the switch that allows arguments from a file.
pub fn rows(launch: &Launch, needs_consent: bool, whose: Whose) -> Vec<Row> {
    let field = Row::new(
        ARGUMENTS,
        say!("arguments"),
        Control::Text(TextField {
            text: launch.arguments.join("\n"),
            example: "--start-maximized".to_owned(),
            kind: TextKind::Lines(Size::Small),
        }),
    )
    .help(say!("arguments-help", link = LINK))
    .words(&say!("arguments-search"));
    let mut rows = vec![field];
    if needs_consent && !launch.arguments.is_empty() {
        rows.push(
            Row::new(
                ALLOW,
                say!("arguments-allow"),
                Control::Switch(launch.confirmed),
            )
            // Empty lines can hide what is below them.
            .help(match whose {
                Whose::Rule => say!("arguments-allow-rule", count = launch.arguments.len()),
                Whose::Several => say!("arguments-allow-several", count = launch.arguments.len()),
            }),
        );
    }
    rows
}

/// Takes the text of the field. What the user types needs no question, but a
/// change of what came from a file does.
pub fn typed(launch: &mut Launch, text: &str, needs_consent: bool) {
    launch.arguments = super::automation::split(text);
    launch.confirmed |= !needs_consent;
}

/// The arguments without the lines that have nothing.
pub fn finished(launch: &Launch) -> Launch {
    let mut launch = launch.clone();
    launch.arguments.retain(|line| !line.trim().is_empty());
    if launch.arguments.is_empty() {
        launch.confirmed = false;
    }
    launch
}

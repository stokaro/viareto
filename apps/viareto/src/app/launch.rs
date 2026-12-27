//! The arguments that a browser gets from a rule or from the list of browsers.

use viareto_core::target::{LINK, Launch};
use viareto_ui_model::{Control, Row, Size, TextField, TextKind};

/// The field with the arguments.
pub const ARGUMENTS: &str = "launch-arguments";
pub const ALLOW: &str = "allow-arguments";

/// The field, and the switch that allows arguments from a file.
pub fn rows(launch: &Launch, needs_consent: bool, whose: &str) -> Vec<Row> {
    let field = Row::new(
        ARGUMENTS,
        "Launch arguments",
        Control::Text(TextField {
            text: launch.arguments.join("\n"),
            example: "--start-maximized".to_owned(),
            kind: TextKind::Lines(Size::Small),
        }),
    )
    .help(format!(
        "One on each line. {LINK} stands for the link, and without it the link comes last. A \
         browser that runs already may leave some of them out."
    ))
    .words(&["command line", "switch", "option", "flag", "parameter"]);
    let mut rows = vec![field];
    if needs_consent && !launch.arguments.is_empty() {
        rows.push(
            Row::new(
                ALLOW,
                "Allow these arguments",
                Control::Switch(launch.confirmed),
            )
            // Empty lines can hide what is below them.
            .help(format!(
                "{whose} from a file, and an argument can make a browser run a program. Read \
                 {} before you allow {}.",
                match launch.arguments.len() {
                    1 => "it".to_owned(),
                    count => format!("all {count}"),
                },
                match launch.arguments.len() {
                    1 => "it",
                    _ => "them",
                }
            )),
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

//! The part of the rule editor for a rule that runs something: a shortcut on
//! macOS, a program elsewhere.

use viareto_core::automation::PLACEHOLDER;
use viareto_core::feature::Platform;
use viareto_core::ports::Availability;
use viareto_core::say;
use viareto_core::target::{AutomationTarget, Extra};
use viareto_ui_model::{
    Button, Choice, Control, Icon, Key, Row, Size, Symbol, TextField, TextKind, Tone,
};

use super::place::short;

/// The choice in the list of destinations.
pub const CHOICE: &str = "automation";
/// The shortcut or the program.
pub const RUN: &str = "target-automation";
pub const ARGUMENTS: &str = "automation-arguments";
pub const ALLOW: &str = "allow-automation";
pub const LOOK_AGAIN: &str = "look-for-shortcuts";
/// The choice for a shortcut that is set and not in the list.
const GONE: &str = "gone";

/// The user's shortcuts. `None` while Viareto looks for them.
pub type Shortcuts = Option<Availability<Vec<String>>>;

pub fn choice(platform: Platform) -> Choice {
    let label = match platform {
        Platform::Macos => say!("target-shortcut"),
        Platform::Windows | Platform::Linux => say!("target-program"),
    };
    Choice::new(CHOICE, label).icon(Icon::Symbol(Symbol::Script))
}

/// An automation that the user is about to describe. Nobody has to ask
/// whether they want it.
pub fn new(platform: Platform) -> AutomationTarget {
    AutomationTarget {
        run: String::new(),
        arguments: match platform {
            Platform::Macos => Vec::new(),
            Platform::Windows | Platform::Linux => vec![PLACEHOLDER.to_owned()],
        },
        confirmed: true,
        extra: Extra::new(),
    }
}

/// The rows below the destination. `tried` says that the user wanted to save
/// already.
pub fn rows(
    automation: &AutomationTarget,
    shortcuts: &Shortcuts,
    needs_consent: bool,
    tried: bool,
    platform: Platform,
) -> Vec<Row> {
    let mut rows = match platform {
        Platform::Macos => of_shortcut(automation, shortcuts, tried),
        Platform::Windows => of_program(automation, r"C:\Scripts\save-link.cmd", tried),
        Platform::Linux => of_program(automation, "/home/me/bin/save-link", tried),
    };
    if needs_consent {
        rows.push(
            Row::new(
                ALLOW,
                say!("automation-allow"),
                Control::Switch(automation.confirmed),
            )
            .help(consent(automation, platform)),
        );
    }
    rows
}

/// The field shows a few lines, so the number of arguments tells whether there
/// are more below.
fn consent(automation: &AutomationTarget, platform: Platform) -> String {
    match platform {
        Platform::Macos => say!("automation-consent-shortcut"),
        Platform::Windows | Platform::Linux => {
            say!("automation-consent", count = automation.arguments.len())
        }
    }
}

fn of_shortcut(automation: &AutomationTarget, shortcuts: &Shortcuts, tried: bool) -> Vec<Row> {
    let run = automation.run.as_str();
    let names = match shortcuts {
        Some(Availability::Available(names)) => names.as_slice(),
        _ => &[],
    };
    let mut options: Vec<Choice> = names
        .iter()
        .enumerate()
        .map(|(index, name)| Choice::new(key(index), short(name, 80)))
        .collect();
    let chosen = names.iter().position(|name| name == run);
    let is_gone = !run.is_empty() && chosen.is_none();
    if is_gone {
        let name = short(run, 80);
        let is_missing = matches!(shortcuts, Some(Availability::Available(_)));
        let label = if is_missing {
            say!("automation-gone", name = name)
        } else {
            name
        };
        options.push(Choice::new(GONE, label));
    }
    let has_options = !options.is_empty();
    let mut row = Row::new(
        RUN,
        say!("automation-shortcut"),
        Control::Choice {
            options,
            chosen: chosen.map(key).or_else(|| is_gone.then(|| Key::from(GONE))),
        },
    )
    .enabled(has_options)
    .help(say!("automation-shortcut-help"));
    if tried && run.trim().is_empty() {
        row = row.problem(say!("automation-shortcut-missing"));
    }
    let mut rows = vec![row];
    let again = |label: String, tone: Tone, text: String| {
        Row::new(
            "shortcuts-note",
            label,
            super::shell::note(
                tone,
                text,
                vec![Button::new(LOOK_AGAIN, say!("browser-menu-look"))],
            ),
        )
    };
    match shortcuts {
        Some(Availability::Unavailable(why)) => rows.push(again(
            say!("automation-list-failed"),
            Tone::Error,
            super::editor::sentence(why),
        )),
        Some(Availability::Available(names)) if names.is_empty() => rows.push(again(
            say!("automation-list-empty"),
            Tone::Info,
            say!("automation-list-empty-text"),
        )),
        Some(Availability::Available(_)) if is_gone => rows.push(again(
            say!("automation-gone-label"),
            Tone::Warning,
            say!("automation-gone-text"),
        )),
        _ => {}
    }
    rows
}

fn of_program(automation: &AutomationTarget, example: &str, tried: bool) -> Vec<Row> {
    let field = |text: String, example: &str, kind| {
        Control::Text(TextField {
            text,
            example: example.to_owned(),
            kind,
        })
    };
    let mut program = Row::new(
        RUN,
        say!("automation-program"),
        field(automation.run.clone(), example, TextKind::Line),
    )
    .help(say!("automation-program-help"));
    if tried && automation.run.trim().is_empty() {
        program = program.problem(say!("automation-program-missing"));
    }
    let arguments = Row::new(
        ARGUMENTS,
        say!("automation-arguments"),
        field(
            automation.arguments.join("\n"),
            PLACEHOLDER,
            TextKind::Lines(Size::Medium),
        ),
    )
    .help(say!("automation-arguments-help", file = PLACEHOLDER));
    vec![program, arguments]
}

fn key(index: usize) -> Key {
    Key::from("shortcut").part(&index.to_string())
}

/// The shortcut behind a choice. `None` for the one that is set already.
pub fn chosen<'a>(shortcuts: &'a Shortcuts, chosen: &Key) -> Option<&'a String> {
    let Some(Availability::Available(names)) = shortcuts else {
        return None;
    };
    let index = names
        .iter()
        .enumerate()
        .find(|(index, _)| key(*index) == *chosen);
    index.map(|(_, name)| name)
}

/// The arguments in the text of the field, also while the user types a line.
pub fn split(text: &str) -> Vec<String> {
    let lines = text.split('\n');
    lines
        .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
        .collect()
}

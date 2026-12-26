//! The command table: what the program understands, checks and explains.
//!
//! Help is made from the same table the parser uses, so an option without
//! help cannot exist.

use std::fmt::Write as _;

/// An option of a command.
pub struct Opt {
    pub name: &'static str,
    /// The name of its value in the help, for an option that takes one.
    pub value: Option<&'static str>,
    pub about: &'static str,
}

/// How many values without an option a command takes.
pub enum Operands {
    None,
    One(&'static str),
    /// One of these words.
    OneOf(&'static str, &'static [&'static str]),
    Many(&'static str),
    /// The same, and none too.
    Any(&'static str),
}

pub struct Command {
    /// One or two words.
    pub name: &'static str,
    pub about: &'static str,
    /// More for the help of the command itself.
    pub details: &'static str,
    pub operands: Operands,
    pub options: &'static [Opt],
    pub run: fn(&Parsed) -> Outcome,
}

/// The text for standard output, or the failure.
pub type Outcome = Result<String, Failure>;

#[derive(Debug, Eq, PartialEq)]
pub enum Failure {
    /// The program does not understand the command line.
    Usage(String),
    /// A browser, a profile or an app is not there.
    NotFound(String),
    Failed(String),
    /// A part of the work was done, and the output says which.
    Incomplete {
        output: String,
        why: String,
    },
}

/// The options and operands of one call.
#[derive(Debug, Default)]
pub struct Parsed {
    options: Vec<(&'static str, String)>,
    pub operands: Vec<String>,
}

impl Parsed {
    pub fn has(&self, name: &str) -> bool {
        self.options.iter().any(|(known, _)| *known == name)
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.options
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Finds the command and the rest of its arguments. A name of two words wins
/// over its first word.
pub fn find<'a, 'b>(
    commands: &'a [Command],
    arguments: &'b [String],
) -> Option<(&'a Command, &'b [String])> {
    (1..=2)
        .rev()
        .filter(|&count| count <= arguments.len())
        .find_map(|count| {
            let name = arguments[..count].join(" ");
            let command = commands.iter().find(|command| command.name == name)?;
            Some((command, &arguments[count..]))
        })
}

pub fn parse(command: &Command, arguments: &[String]) -> Result<Parsed, Failure> {
    let mut parsed = Parsed::default();
    let mut arguments = arguments.iter();
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            parsed.operands.extend(arguments.by_ref().cloned());
            break;
        }
        if !argument.starts_with('-') || argument == "-" {
            parsed.operands.push(argument.clone());
            continue;
        }
        let (name, attached) = match argument.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (argument.as_str(), None),
        };
        let Some(option) = command.options.iter().find(|option| option.name == name) else {
            return Err(Failure::Usage(format!("{name} is not an option")));
        };
        if parsed.has(option.name) {
            return Err(Failure::Usage(format!("{name} is there twice")));
        }
        let value = match (option.value, attached) {
            (None, None) => String::new(),
            (None, Some(_)) => return Err(Failure::Usage(format!("{name} takes no value"))),
            (Some(_), Some(value)) => value,
            (Some(value), None) => arguments
                .next()
                .cloned()
                .ok_or_else(|| Failure::Usage(format!("{name} needs {value}")))?,
        };
        parsed.options.push((option.name, value));
    }
    match (&command.operands, parsed.operands.as_slice()) {
        (Operands::OneOf(name, choices), [one]) if !choices.contains(&one.as_str()) => Err(
            Failure::Usage(format!("{name} is one of {}", choices.join(", "))),
        ),
        (Operands::None, [])
        | (Operands::One(_) | Operands::OneOf(..), [_])
        | (Operands::Many(_), [_, ..])
        | (Operands::Any(_), _) => Ok(parsed),
        (Operands::None, [extra, ..])
        | (Operands::One(_) | Operands::OneOf(..), [_, extra, ..]) => {
            Err(Failure::Usage(format!("{extra} is one argument too many")))
        }
        (Operands::One(name) | Operands::OneOf(name, _) | Operands::Many(name), []) => {
            Err(Failure::Usage(format!("{name} is missing")))
        }
    }
}

fn usage(command: &Command) -> String {
    let mut text = command.name.to_owned();
    match command.operands {
        Operands::None => {}
        Operands::One(name) | Operands::OneOf(name, _) => {
            let _ = write!(text, " {name}");
        }
        Operands::Many(name) => {
            let _ = write!(text, " {name}...");
        }
        Operands::Any(name) => {
            let _ = write!(text, " [{name}...]");
        }
    }
    text
}

/// Two columns: `names` and what they mean.
fn columns(rows: &[(String, &str)]) -> String {
    let width = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    rows.iter().fold(String::new(), |mut text, (name, about)| {
        let _ = writeln!(text, "  {name:width$}  {about}");
        text
    })
}

/// The help of the whole program.
pub fn overview(commands: &[Command]) -> String {
    let rows: Vec<(String, &str)> = commands
        .iter()
        .map(|command| (usage(command), command.about))
        .chain([
            ("--version".to_owned(), "Print the version"),
            ("--help".to_owned(), "Print this help"),
        ])
        .collect();
    format!(
        "Viareto command-line program\n\nUsage: viareto-cli <command> [options]\n\n{}\n\
         viareto-cli <command> --help explains a command and its options.",
        columns(&rows)
    )
}

/// The help of one command.
pub fn help(command: &Command) -> String {
    let mut text = format!(
        "{}\n\nUsage: viareto-cli {}{}\n",
        command.about,
        usage(command),
        if command.options.is_empty() {
            ""
        } else {
            " [options]"
        }
    );
    if !command.details.is_empty() {
        let _ = write!(text, "\n{}\n", command.details);
    }
    if !command.options.is_empty() {
        let rows: Vec<(String, &str)> = command
            .options
            .iter()
            .map(|option| {
                let name = match option.value {
                    Some(value) => format!("{} {value}", option.name),
                    None => option.name.to_owned(),
                };
                (name, option.about)
            })
            .collect();
        let _ = write!(text, "\n{}", columns(&rows));
    }
    text.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMANDS: &[Command] = &[
        Command {
            name: "send",
            about: "Send",
            details: "",
            operands: Operands::Many("LINK"),
            options: &[
                Opt {
                    name: "--to",
                    value: Some("APP"),
                    about: "Where",
                },
                Opt {
                    name: "--json",
                    value: None,
                    about: "As JSON",
                },
            ],
            run: |_| Ok(String::new()),
        },
        Command {
            name: "send as",
            about: "Choose",
            details: "",
            operands: Operands::OneOf("KIND", &["text", "page"]),
            options: &[],
            run: |_| Ok(String::new()),
        },
        Command {
            name: "send test",
            about: "Try",
            details: "",
            operands: Operands::One("LINK"),
            options: &[],
            run: |_| Ok(String::new()),
        },
    ];

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    fn parse(text: &str) -> Result<Parsed, Failure> {
        let arguments = words(text);
        let (command, rest) = find(COMMANDS, &arguments).expect("a command");
        super::parse(command, rest)
    }

    #[test]
    fn options_and_operands_come_in_any_order() {
        let parsed = parse("send a --to x --json b").unwrap();
        assert_eq!(parsed.operands, ["a", "b"]);
        assert_eq!(parsed.value("--to"), Some("x"));
        assert!(parsed.has("--json"));
        assert_eq!(parse("send --to=x=y a").unwrap().value("--to"), Some("x=y"));
        assert_eq!(parse("send -- --to").unwrap().operands, ["--to"]);
    }

    #[test]
    fn the_longer_name_wins() {
        let arguments = words("send test a");
        let (command, rest) = find(COMMANDS, &arguments).unwrap();
        assert_eq!((command.name, rest.len()), ("send test", 1));
        assert!(find(COMMANDS, &words("other")).is_none());
        assert!(find(COMMANDS, &[]).is_none());
    }

    #[test]
    fn a_wrong_command_line_says_what_is_wrong() {
        for (line, why) in [
            ("send", "LINK is missing"),
            ("send a --other", "--other is not an option"),
            ("send a --to", "--to needs APP"),
            ("send a --json=1", "--json takes no value"),
            ("send a --json --json", "--json is there twice"),
            ("send test a b", "b is one argument too many"),
            ("send as", "KIND is missing"),
            ("send as sound", "KIND is one of text, page"),
            ("send as text page", "page is one argument too many"),
        ] {
            assert_eq!(
                parse(line).unwrap_err(),
                Failure::Usage(why.to_owned()),
                "{line}"
            );
        }
    }

    #[test]
    fn help_lists_operands_and_options() {
        let text = help(&COMMANDS[0]);
        assert!(text.contains("viareto-cli send LINK... [options]"));
        assert!(text.contains("--to APP  Where") && text.contains("--json    As JSON"));
        assert!(overview(COMMANDS).contains("send test LINK"));
    }
}

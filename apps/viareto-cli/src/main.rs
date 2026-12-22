//! Viareto's command-line program.
//!
//! It runs the same core as the desktop application and needs no display
//! server. Every `--json` document carries `schema_version`. A command that
//! is not built reports that with a failure status.

mod args;
mod configuration;
mod default_browser;
mod ledger;
mod links;

use std::io::Write as _;
use std::process::ExitCode;

use args::{Command, Failure, Operands, Opt};
use serde_json::Value;
use viareto_core::{PRODUCT_NAME, VERSION};

/// The version of the `--json` documents. Raise it when a field changes
/// meaning or goes away; adding a field does not change it.
const SCHEMA_VERSION: u32 = 1;

/// The command could not do its work.
const FAILED: u8 = 1;
/// The command, or the part of it that was asked for, is not built.
const NOT_BUILT: u8 = 2;
/// The program does not understand the command line.
const USAGE: u8 = 64;

const JSON: Opt = Opt {
    name: "--json",
    value: None,
    about: "Print a JSON document",
};

const SOURCE: Opt = Opt {
    name: "--source",
    value: Some("APP"),
    about: "Act as if the link was clicked in this app, by its identity",
};

const COMMANDS: &[Command] = &[
    Command {
        name: "route",
        about: "Show where links go",
        details: "The links take the way of a click: unwrapping, clean-up, rules and the choice of a\n\
                  browser, with the settings of the desktop application. A shortened link is looked\n\
                  up on the network when the settings say so. Opening links from here is not built\n\
                  yet, so --dry-run is required.",
        operands: Operands::Many("LINK"),
        options: &[
            Opt {
                name: "--dry-run",
                value: None,
                about: "Open nothing",
            },
            SOURCE,
            Opt {
                name: "--keys",
                value: Some("KEYS"),
                about: "Act as if these keys were held: fn, shift, control, alt, meta; with commas",
            },
            Opt {
                name: "--offline",
                value: None,
                about: "Do not look up shortened links",
            },
            JSON,
        ],
        run: links::route,
    },
    Command {
        name: "rules test",
        about: "Show which rule matches a link, and why the ones before it do not",
        details: "The link is compared as it is written here. `route --dry-run` also applies the\n\
                  steps before the rules.",
        operands: Operands::One("LINK"),
        options: &[SOURCE, JSON],
        run: links::test_rules,
    },
    Command {
        name: "clean",
        about: "Remove tracking parameters from links",
        details: "Prints one link per line. A link without tracking parameters stays as it is.",
        operands: Operands::Many("LINK"),
        options: &[JSON],
        run: links::clean,
    },
    Command {
        name: "browsers",
        about: "List the installed browsers",
        details: "An app that opens web links and is not a browser, such as a terminal, is marked.\n\
                  Viareto and other link routers are left out.",
        operands: Operands::None,
        options: &[JSON],
        run: links::browsers,
    },
    Command {
        name: "default-browser set",
        about: "Register Viareto and ask the system to make it the default browser",
        details: "The browser that was the default until now becomes the primary one, unless the settings\n\
                  name another. Windows opens its settings, where you make the choice.",
        operands: Operands::None,
        options: &[],
        run: default_browser::set,
    },
    Command {
        name: "default-browser remove",
        about: "Remove the registration",
        details: "On Linux the primary browser becomes the default browser again. Windows asks for\n\
                  another browser at the next link.",
        operands: Operands::None,
        options: &[],
        run: default_browser::remove,
    },
    Command {
        name: "default-browser",
        about: "Show which app opens web links",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: default_browser::show,
    },
    Command {
        name: "settings export",
        about: "Print the settings and rules, or write them to a file",
        details: "",
        operands: Operands::None,
        options: &[
            Opt {
                name: "--to",
                value: Some("FILE"),
                about: "Write to this file",
            },
            Opt {
                name: "--force",
                value: None,
                about: "Replace the file when it exists",
            },
        ],
        run: configuration::export,
    },
    Command {
        name: "settings import",
        about: "Replace the settings and rules with an exported file",
        details: "A file that cannot be read completely changes nothing. Automations in the file do\n\
                  not run until you confirm them.",
        operands: Operands::One("FILE"),
        options: &[],
        run: configuration::import,
    },
    Command {
        name: "settings reset",
        about: "Delete the settings, the rules and the history",
        details: "Files that Viareto did not create stay.",
        operands: Operands::None,
        options: &[Opt {
            name: "--yes",
            value: None,
            about: "Do not ask",
        }],
        run: configuration::reset,
    },
    Command {
        name: "features",
        about: "What Viareto does on each platform, and how far it is",
        details: "",
        operands: Operands::None,
        options: &[
            JSON,
            Opt {
                name: "--markdown",
                value: None,
                about: "Print the page docs/parity.md",
            },
        ],
        run: ledger::features,
    },
    Command {
        name: "doctor",
        about: "What this build can do on this system",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: ledger::doctor,
    },
];

fn main() -> ExitCode {
    // A link that is not Unicode cannot be opened; the parser of links says so.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    match run(&arguments) {
        Ok(output) => {
            // A closed pipe, as with `| head`, is not a failure of the command.
            let _ = writeln!(std::io::stdout().lock(), "{output}");
            ExitCode::SUCCESS
        }
        Err(failure) => {
            let (status, message) = match failure {
                Failure::Usage(why) => (USAGE, format!("{why}. Try viareto-cli --help.")),
                Failure::NotBuilt(why) => (NOT_BUILT, why),
                Failure::Failed(why) => (FAILED, why),
            };
            eprintln!("viareto-cli: {message}");
            ExitCode::from(status)
        }
    }
}

fn run(arguments: &[String]) -> args::Outcome {
    match arguments.first().map(String::as_str) {
        None | Some("--help" | "-h" | "help") => return Ok(args::overview(COMMANDS)),
        Some("--version" | "-V") => return Ok(format!("{PRODUCT_NAME} {VERSION}")),
        Some(_) => {}
    }
    let Some((command, rest)) = args::find(COMMANDS, arguments) else {
        return Err(Failure::Usage(format!(
            "{} is not a command",
            arguments.join(" ")
        )));
    };
    let options = rest.split(|argument| argument == "--").next();
    if options.is_some_and(|options| {
        options
            .iter()
            .any(|option| option == "--help" || option == "-h")
    }) {
        return Ok(args::help(command));
    }
    (command.run)(&args::parse(command, rest)?)
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value of strings and numbers serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_and_option_is_explained() {
        for command in COMMANDS {
            assert!(!command.about.is_empty(), "{}", command.name);
            let words: Vec<String> = command
                .name
                .split(' ')
                .chain(["--help"])
                .map(str::to_owned)
                .collect();
            let help = run(&words).expect("help is always there");
            for option in command.options {
                assert!(!option.about.is_empty(), "{} {}", command.name, option.name);
                assert!(
                    help.contains(option.name),
                    "{} {}",
                    command.name,
                    option.name
                );
            }
        }
    }
}

//! Viareto's command-line program.
//!
//! It runs the same core as the desktop application and needs no display
//! server. Every command has `--json`, and its document carries
//! `schema_version`.

mod args;
mod completions;
mod configuration;
mod context;
mod default_browser;
mod doctor;
mod import;
mod ledger;
mod links;
mod modes;
mod opening;
mod pages;
mod policies;
mod rules;

use std::io::Write as _;
use std::process::ExitCode;

use args::{Command, Failure, Operands, Opt};
use serde_json::Value;
use viareto_core::{PRODUCT_NAME, VERSION};

/// The version of the `--json` documents. Raise it when a field changes
/// meaning or goes away; adding a field does not change it.
const SCHEMA_VERSION: u32 = 1;

/// The command could not do its work, or only a part of it.
const FAILED: u8 = 1;
/// The browser, the profile or the app that was named is not there.
const NOT_FOUND: u8 = 2;
/// The program does not understand the command line.
const USAGE: u8 = 64;

/// The name of a value that is a file. The shells complete it.
const FILE: &str = "FILE";
const FOLDER: &str = "FOLDER";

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

const KEYS: Opt = Opt {
    name: "--keys",
    value: Some("KEYS"),
    about: "Act as if these keys were held: fn, shift, control, alt, meta; with commas",
};

const CHANNEL: Opt = Opt {
    name: "--channel",
    value: Some("WAY"),
    about: "Act as if the link came this way: click, handoff, airdrop, share, url-scheme, …",
};

const WINDOW_TITLE: Opt = Opt {
    name: "--window-title",
    value: Some("TITLE"),
    about: "Act as if the window of the app had this title",
};

const MODE: Opt = Opt {
    name: "--mode",
    value: Some("MODE"),
    about: "Act as if this mode was in force",
};

const APP: Opt = Opt {
    name: "--app",
    value: Some("APP"),
    about: "A browser, or an app that gets links, by its name or identity",
};

const PROFILE: Opt = Opt {
    name: "--profile",
    value: Some("PROFILE"),
    about: "A profile of that browser, by its name or identity",
};

const PRIVATE: Opt = Opt {
    name: "--private",
    value: None,
    about: "A private window of that browser",
};

const TO: Opt = Opt {
    name: "--to",
    value: Some(FILE),
    about: "Write to this file",
};

const FORCE: Opt = Opt {
    name: "--force",
    value: None,
    about: "Replace the file when it exists",
};

const TO_PICKER: Opt = Opt {
    name: "--prompt",
    value: None,
    about: "Ask with the picker instead of a browser",
};

/// The browsers themselves stay as they are in the settings.
const RUNNING: Opt = Opt {
    name: "--running",
    value: None,
    about: "Take the first browser that has a window",
};
const LAST_USED: Opt = Opt {
    name: "--last-used",
    value: None,
    about: "Take the browser that was in front last",
};

const COMMANDS: &[Command] = &[
    Command {
        name: "open",
        about: "Open links",
        details: "The links take the way of a click, and rules can test that they came from the\n\
                  command line. With --app or --prompt the rules are not asked. The picker is a\n\
                  window of the application, so it has to run for --prompt. A rule that wants the\n\
                  picker opens the primary browser while the application does not run.",
        operands: Operands::Many("LINK"),
        options: &[
            APP,
            PROFILE,
            PRIVATE,
            Opt {
                name: "--prompt",
                value: None,
                about: "Ask with the picker where the links open",
            },
            Opt {
                name: "--background",
                value: None,
                about: "Leave the browser behind the current window, where the system can",
            },
            JSON,
        ],
        run: opening::open,
    },
    Command {
        name: "start",
        about: "Start the primary browser without a link",
        details: "",
        operands: Operands::None,
        options: &[
            Opt {
                name: "--alternative",
                value: None,
                about: "Start the alternative browser",
            },
            APP,
            PROFILE,
            PRIVATE,
            JSON,
        ],
        run: opening::start,
    },
    Command {
        name: "route",
        about: "Show where links go, without opening them",
        details: "The links take the way of a click: unwrapping, clean-up, rules and the choice of a\n\
                  browser, with the settings of the desktop application. A shortened link is looked\n\
                  up on the network when the settings say so.",
        operands: Operands::Many("LINK"),
        options: &[
            SOURCE,
            KEYS,
            CHANNEL,
            WINDOW_TITLE,
            MODE,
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
        name: "clean",
        about: "Remove tracking parameters from links",
        details: "Prints one link per line. A link without tracking parameters stays as it is.",
        operands: Operands::Many("LINK"),
        options: &[JSON],
        run: links::clean,
    },
    Command {
        name: "expand",
        about: "Show where shortened links lead",
        details: "Prints one link per line. Only links of the known services and of those in the\n\
                  settings are looked up on the network. Another link stays as it is.",
        operands: Operands::Many("LINK"),
        options: &[JSON],
        run: links::expand,
    },
    Command {
        name: "browsers",
        about: "List the installed browsers and their profiles",
        details: "An app that opens web links and is not a browser, such as a terminal, is marked.\n\
                  Viareto and other link routers are left out.",
        operands: Operands::None,
        options: &[JSON],
        run: links::browsers,
    },
    Command {
        name: "primary",
        about: "Show the primary browser",
        details: "Links that no rule handles open there.",
        operands: Operands::None,
        options: &[JSON],
        run: opening::primary,
    },
    Command {
        name: "primary set",
        about: "Choose the primary browser",
        details: "It becomes the one of the mode in force. With --for it is the primary browser in\n\
                  every mode until the time is over.",
        operands: Operands::None,
        options: &[
            APP,
            PROFILE,
            PRIVATE,
            TO_PICKER,
            RUNNING,
            LAST_USED,
            Opt {
                name: "--for",
                value: Some("MINUTES"),
                about: "Return to the browser from before after this time",
            },
            JSON,
        ],
        run: opening::set_primary,
    },
    Command {
        name: "primary reset",
        about: "End a browser that was chosen with --for",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: opening::reset_primary,
    },
    Command {
        name: "alternative",
        about: "Show the alternative browser",
        details: "Links open there while its key is held.",
        operands: Operands::None,
        options: &[JSON],
        run: opening::alternative,
    },
    Command {
        name: "alternative set",
        about: "Choose the alternative browser",
        details: "It becomes the one of the mode in force.",
        operands: Operands::None,
        options: &[APP, PROFILE, PRIVATE, TO_PICKER, RUNNING, LAST_USED, JSON],
        run: opening::set_alternative,
    },
    Command {
        name: "mode",
        about: "Show the mode in force",
        details: "A mode has browsers of its own, and a rule can be limited to modes. The settings\n\
                  make and change them.",
        operands: Operands::None,
        options: &[JSON],
        run: modes::show,
    },
    Command {
        name: "mode list",
        about: "List the modes",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: modes::list,
    },
    Command {
        name: "mode set",
        about: "Switch to a mode",
        details: "The mode is named by its name or identity. It stays until the schedule changes the\n\
                  mode the next time.",
        operands: Operands::One("MODE"),
        options: &[JSON],
        run: modes::set,
    },
    Command {
        name: "mode next",
        about: "Switch to the mode after the one in force",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: modes::next,
    },
    Command {
        name: "mode reset",
        about: "Leave the mode to the schedule again",
        details: "Without a schedule the default mode is in force.",
        operands: Operands::None,
        options: &[JSON],
        run: modes::reset,
    },
    Command {
        name: "focus begin",
        about: "Choose another primary browser or a mode for a while",
        details: "The browser and the mode from before come back with `focus end`. From one focus to\n\
                  the next they stay known. On macOS the Focus filter of Viareto does this.",
        operands: Operands::None,
        options: &[
            APP,
            PROFILE,
            PRIVATE,
            TO_PICKER,
            RUNNING,
            LAST_USED,
            Opt {
                name: "--mode",
                value: Some("MODE"),
                about: "Switch to this mode",
            },
            JSON,
        ],
        run: opening::begin_focus,
    },
    Command {
        name: "focus end",
        about: "Return to the browser and the mode from before the focus",
        details: "What you have chosen since then stays.",
        operands: Operands::None,
        options: &[JSON],
        run: opening::end_focus,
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
        name: "default-browser set",
        about: "Register Viareto and ask the system to make it the default browser",
        details: "The browser that was the default until now becomes the primary one, unless the settings\n\
                  name another. Windows opens its settings, where you make the choice.",
        operands: Operands::None,
        options: &[JSON],
        run: default_browser::set,
    },
    Command {
        name: "default-browser remove",
        about: "Remove the registration",
        details: "On Linux the primary browser becomes the default browser again. Windows asks for\n\
                  another browser at the next link.",
        operands: Operands::None,
        options: &[JSON],
        run: default_browser::remove,
    },
    Command {
        name: "rules list",
        about: "List the rules in their order",
        details: "",
        operands: Operands::None,
        options: &[JSON],
        run: rules::list,
    },
    Command {
        name: "rules test",
        about: "Show which rule matches a link, and why the ones before it do not",
        details: "The link is compared as it is written here. `route` also applies the steps before\n\
                  the rules.",
        operands: Operands::One("LINK"),
        options: &[SOURCE, KEYS, CHANNEL, WINDOW_TITLE, MODE, JSON],
        run: links::test_rules,
    },
    Command {
        name: "rules check",
        about: "Find rules that never match, that another one hides, or that cover too much",
        details: "Rules that are switched off are left out. The exit status is 1 when no link can match\n\
                  a rule. Nothing is changed.",
        operands: Operands::None,
        options: &[JSON],
        run: rules::check,
    },
    Command {
        name: "rules export",
        about: "Print the rules, or write them to a file",
        details: "The document is JSON with or without --json.",
        operands: Operands::None,
        options: &[TO, FORCE, JSON],
        run: rules::export,
    },
    Command {
        name: "rules import",
        about: "Add the rules of a file after the present ones",
        details: "A rule that is there already is not added again. A rule with a mistake is left out.\n\
                  Rules with an automation are off until you confirm them. A rule with a condition\n\
                  that this version does not know is off too.",
        operands: Operands::One(FILE),
        options: &[JSON],
        run: rules::import,
    },
    Command {
        name: "import",
        about: "Add the rules of another link router after the present ones",
        details: "The routers are finicky, browsers and browser-picker. Without a file, their usual\n\
                  places are searched. Nothing in a file is run. A rule whose browser is not on this\n\
                  computer is added switched off. What cannot be taken over is listed with a reason.",
        operands: Operands::Any(FILE),
        options: &[
            Opt {
                name: "--from",
                value: Some("ROUTER"),
                about: "The router that the file belongs to. A file can say it itself",
            },
            Opt {
                name: "--dry-run",
                value: None,
                about: "Show what would be added, and change nothing",
            },
            Opt {
                name: "--primary",
                value: None,
                about: "Also take its default browser as the primary one",
            },
            Opt {
                name: "--list",
                value: None,
                about: "Also take the order of its browsers, and what is hidden",
            },
            JSON,
        ],
        run: import::import,
    },
    Command {
        name: "settings export",
        about: "Print the settings and rules, or write them to a file",
        details: "The document is JSON with or without --json.",
        operands: Operands::None,
        options: &[TO, FORCE, JSON],
        run: configuration::export,
    },
    Command {
        name: "settings import",
        about: "Replace the settings and rules with an exported file",
        details: "A file that cannot be read completely changes nothing. Automations in the file do\n\
                  not run until you confirm them.",
        operands: Operands::One(FILE),
        options: &[JSON],
        run: configuration::import,
    },
    Command {
        name: "settings folder",
        about: "Show or choose the folder with the settings for several computers",
        details: "A sync tool of yours keeps the folder in step. Viareto sends nothing itself. Without\n\
                  a folder the command shows the one in use.",
        operands: Operands::Any(FOLDER),
        options: &[
            Opt {
                name: "--take",
                value: None,
                about: "Use the settings that are in the folder in place of yours",
            },
            Opt {
                name: "--add",
                value: None,
                about: "The same, and put your rules behind the ones that are there",
            },
            Opt {
                name: "--off",
                value: None,
                about: "Keep the settings on this computer only. The folder stays as it is",
            },
            JSON,
        ],
        run: configuration::folder,
    },
    Command {
        name: "settings reset",
        about: "Delete the settings, the rules and the history",
        details: "Files that Viareto did not create stay.",
        operands: Operands::None,
        options: &[
            Opt {
                name: "--yes",
                value: None,
                about: "Do not ask",
            },
            JSON,
        ],
        run: configuration::reset,
    },
    Command {
        name: "policies",
        about: "Show what an organization has set on this computer",
        details: "--template prints a file for administrators: admx and adml for the group policies\n\
                  of Windows, mobileconfig for macOS, json for Linux.",
        operands: Operands::None,
        options: &[
            Opt {
                name: "--template",
                value: Some("KIND"),
                about: "Print a template or an example: admx, adml, mobileconfig or json",
            },
            JSON,
        ],
        run: policies::print,
    },
    Command {
        name: "context",
        about: "Show what a rule's program got to know about a link",
        details: "For a program or a script that a rule runs. Its argument {context} is the file. A\n\
                  - reads the standard input. In a shell script this is the link:\n\n  link=$(viareto-cli context \"$1\" --link)",
        operands: Operands::One(FILE),
        options: &[
            Opt {
                name: "--link",
                value: None,
                about: "Print only the link",
            },
            JSON,
        ],
        run: context::print,
    },
    Command {
        name: "completions",
        about: "Print a script that completes commands and options in a shell",
        details: "The shell is bash, zsh, fish or powershell. For zsh, for example, put this line into\n\
                  ~/.zshrc after compinit:\n\n  source <(viareto-cli completions zsh)",
        operands: Operands::OneOf("SHELL", completions::SHELLS),
        options: &[JSON],
        run: completions::print,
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
        name: "report",
        about: "Print a report about this computer for somebody who helps you",
        details: "It has no link, no rule, no name of yours and no path in it. Nothing is sent. Read it, and\n\
                  paste it into your issue.",
        operands: Operands::None,
        options: &[TO, FORCE, JSON],
        run: doctor::report,
    },
    Command {
        name: "doctor",
        about: "Find out why links do not arrive or do not open as they should",
        details: "Looks at everything that a link needs on its way, changes nothing and opens no browser.\n\
                  The exit status is 1 when a check fails. With --test-link it also opens a link the way\n\
                  other apps do. Viareto knows this link again, and no browser opens.",
        operands: Operands::None,
        options: &[
            Opt {
                name: "--test-link",
                value: None,
                about: "Send a link through the system and wait until Viareto has it",
            },
            JSON,
        ],
        run: doctor::examine,
    },
];

fn main() -> ExitCode {
    // Includes diagnostics from the core, the system and the script engine.
    viareto_core::text::english(command)
}

fn command() -> ExitCode {
    // A link that is not Unicode cannot be opened; the parser of links says so.
    let arguments: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect();
    if pages::is_call(&arguments) {
        return pages::serve();
    }
    let (status, message) = match run(&arguments) {
        Ok(output) => {
            print(&output);
            return ExitCode::SUCCESS;
        }
        Err(Failure::Usage(why)) => (USAGE, format!("{why}. Try viareto-cli --help.")),
        Err(Failure::NotFound(why)) => (NOT_FOUND, why),
        Err(Failure::Failed(why)) => (FAILED, why),
        Err(Failure::Incomplete { output, why }) => {
            print(&output);
            (FAILED, why)
        }
    };
    for line in message.lines() {
        eprintln!("viareto-cli: {line}");
    }
    ExitCode::from(status)
}

fn print(output: &str) {
    if !output.is_empty() {
        // A closed pipe, as with `| head`, is not a failure of the command.
        let _ = writeln!(std::io::stdout().lock(), "{output}");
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
    let arguments = args::parse(command, rest)?;
    viareto_system::store::read_browsers();
    (command.run)(&arguments)
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).expect("a JSON value of strings and numbers serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_and_option_is_explained() {
        let overview = run(&[]).expect("the overview is always there");
        for command in COMMANDS {
            assert!(!command.about.is_empty(), "{}", command.name);
            assert!(overview.contains(command.name), "{}", command.name);
            let has_json = command.options.iter().any(|option| option.name == "--json");
            assert!(has_json, "{} has no --json", command.name);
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

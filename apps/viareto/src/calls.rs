//! The commands that Shortcuts and Focus ask for.
//!
//! The standard Mac build puts the actions in a separate extension. The
//! sandboxed build hosts them inside the application. Both use the same
//! requests, and only the resident starts `viareto-cli` to carry them out.
//!
//! That program does not know what the user has bought. In the edition for the
//! App Store the resident looks at a command first, see [`within_the_offer`].

use std::env;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

#[cfg(any(test, sells))]
use viareto_core::named::Named;
use viareto_core::say;
#[cfg(sells)]
use viareto_core::settings::SettingsFile;
#[cfg(any(test, sells))]
use viareto_core::target::Target;
#[cfg(sells)]
use viareto_system::System;
use viareto_system::handover::{Answer, Call};
#[cfg(sells)]
use viareto_system::store::FileStore;

const PROGRAM: &str = "viareto-cli";

/// What the actions need, and nothing else.
const COMMANDS: [&[&str]; 12] = [
    &["open"],
    &["start"],
    &["clean"],
    &["browsers"],
    &["primary"],
    &["primary", "set"],
    &["alternative"],
    &["alternative", "set"],
    &["mode", "list"],
    &["focus", "begin"],
    &["focus", "end"],
    &["context"],
];

fn failed(problem: String) -> Answer {
    Answer {
        status: 1,
        output: String::new(),
        problem,
    }
}

/// Answers for the edition that a store sells. `may_open` says whether links
/// can go to this destination now, and without one whether everything is
/// unlocked.
#[cfg(sells)]
pub fn answer_within(mut call: Call, may_open: impl Fn(Option<Target>) -> bool) -> Answer {
    let find = |named: &Named| {
        let (file, _) = SettingsFile::open(FileStore::standard().ok()?);
        let platform = viareto_system::host()?;
        let found = named.find(file.settings(), &System::default(), platform);
        found.ok().map(|(target, _)| target)
    };
    match within_the_offer(&call.command, find, may_open) {
        Ok(command) => {
            call.command = command;
            answer(call)
        }
        Err(why) => failed(why),
    }
}

/// What becomes of a command in the free mode. A link for a browser that is not
/// offered goes to the picker, as with a `viareto:` link, so it still opens. The
/// other commands only change settings, and a click applies the limit to those.
///
/// It writes the command anew from the parts that it knows. So nobody can hide a
/// destination from it by writing the same thing in another way.
#[cfg(any(test, sells))]
fn within_the_offer(
    command: &[String],
    find: impl Fn(&Named) -> Option<Target>,
    may_open: impl Fn(Option<Target>) -> bool,
) -> Result<Vec<String>, String> {
    let name = command.first().map_or("", String::as_str);
    if !["open", "start"].contains(&name) || may_open(None) {
        return Ok(command.to_vec());
    }
    let unknown = || say!("action-unknown", command = command.join(" "));
    let end = command.iter().position(|word| word == "--");
    let (options, links) = command.split_at(end.unwrap_or(command.len()));
    let (mut app, mut profile, mut private) = (None, None, false);
    let mut kept = vec![name.to_owned()];
    let mut words = options.iter().skip(1);
    while let Some(word) = words.next() {
        match word.as_str() {
            "--app" => app = Some(words.next().ok_or_else(unknown)?.clone()),
            "--profile" => profile = Some(words.next().ok_or_else(unknown)?.clone()),
            "--private" => private = true,
            "--json" | "--background" | "--prompt" | "--alternative" => kept.push(word.clone()),
            _ => return Err(unknown()),
        }
    }
    let named = app.map(|app| Named {
        app,
        profile,
        private,
    });
    // One that is not installed opens nothing, and the program says why.
    let target = named.as_ref().and_then(find);
    let is_free = match &named {
        Some(_) => target.is_none_or(|target| may_open(Some(target))),
        // Without a destination the rules of the user would decide.
        None => name == "start",
    };
    if is_free {
        return Ok(command.to_vec());
    }
    if name == "start" {
        return Err(say!("store-rules-help"));
    }
    if !kept.iter().any(|word| word == "--prompt") {
        kept.push("--prompt".to_owned());
    }
    kept.extend_from_slice(links);
    Ok(kept)
}

pub fn answer(call: Call) -> Answer {
    if !is_known(&call.command) {
        return failed(say!("action-unknown", command = call.command.join(" ")));
    }
    let program = env::current_exe().map(|own| own.with_file_name(PROGRAM));
    program
        .and_then(|program| run(&program, call))
        .unwrap_or_else(|error| {
            failed(say!(
                "action-failed",
                program = PROGRAM,
                error = error.to_string()
            ))
        })
}

/// The name of a command is what stands before the first option.
fn is_known(command: &[String]) -> bool {
    let words = command.iter().take_while(|word| !word.starts_with('-'));
    let words: Vec<&str> = words.map(String::as_str).collect();
    COMMANDS.contains(&words.as_slice())
}

fn run(program: &Path, call: Call) -> io::Result<Answer> {
    let mut child = Command::new(program)
        .args(call.command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // The program can print before it has read everything.
    let input = child.stdin.take();
    let writing = thread::spawn(move || {
        // One that does not want the rest closes the pipe.
        let _ = input.map(|mut input| input.write_all(call.input.as_bytes()));
    });
    let done = child.wait_with_output()?;
    let _ = writing.join();
    let problem = String::from_utf8_lossy(&done.stderr);
    let mark = format!("{PROGRAM}: ");
    let lines = problem.lines();
    let lines = lines.map(|line| line.strip_prefix(&mark).unwrap_or(line));
    Ok(Answer {
        // Without a status a signal has ended it.
        status: done.status.code().unwrap_or(1),
        output: String::from_utf8_lossy(&done.stdout).into_owned(),
        problem: lines.collect::<Vec<_>>().join("\n"),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn words(text: &str) -> Vec<String> {
        text.split(' ').map(str::to_owned).collect()
    }

    #[test]
    fn an_action_reaches_only_its_commands() {
        for command in [
            "open --app com.apple.Safari --json -- https://a.example/",
            "primary --json",
            "primary set --prompt --json",
            "focus end --json",
            "focus begin --mode work --json",
            "context --json -- -",
        ] {
            assert!(is_known(&words(command)), "{command}");
        }
        for command in [
            "settings reset --yes",
            "rules import",
            "default-browser set",
            "primary focus",
            "mode set work",
            // The operands stand after two dashes.
            "open https://a.example/",
            "--help",
            "",
        ] {
            assert!(!is_known(&words(command)), "{command}");
        }
        assert!(!is_known(&[]));
    }

    /// Without a purchase, and with Safari and one profile of Chrome in the
    /// offer. Firefox is installed, and nothing else.
    fn limited(command: &str) -> Result<Vec<String>, String> {
        let find = |named: &Named| match (named.app.as_str(), &named.profile, named.private) {
            ("nowhere", ..) => None,
            (app, _, true) => Some(Target::private(app)),
            (app, Some(profile), _) => Some(Target::profile(app, profile.as_str())),
            (app, None, _) => Some(Target::browser(app)),
        };
        let offer = [Target::browser("safari"), Target::profile("chrome", "Work")];
        within_the_offer(&words(command), find, |target| {
            target.is_some_and(|target| offer.contains(&target))
        })
    }

    #[test]
    fn without_a_purchase_an_action_opens_only_what_is_offered() {
        for command in [
            "open --app safari --json -- https://a.example/",
            "open --app chrome --profile Work --background --json -- https://a.example/",
            "open --prompt --json -- https://a.example/",
            "open --app nowhere --json -- https://a.example/",
            "start --json",
            "start --app safari --json",
            // A click applies the limit to these.
            "primary set --app firefox --json",
            "clean --json -- https://a.example/",
        ] {
            assert_eq!(limited(command).unwrap(), words(command), "{command}");
        }
        let asks = "open --json --prompt -- https://a.example/ --app";
        for command in [
            // No destination: the rules would decide.
            "open --json -- https://a.example/ --app",
            "open --app firefox --json -- https://a.example/ --app",
            "open --app chrome --json -- https://a.example/ --app",
            "open --app chrome --profile Home --json -- https://a.example/ --app",
            "open --app safari --private --json -- https://a.example/ --app",
        ] {
            assert_eq!(limited(command).unwrap(), words(asks), "{command}");
        }
    }

    #[test]
    fn a_destination_cannot_be_hidden_from_the_limit() {
        for command in [
            "open --app=firefox -- https://a.example/",
            "open --json https://a.example/",
            "open --app",
            "start --app firefox --json",
            "start --app chrome --private",
        ] {
            assert!(limited(command).is_err(), "{command}");
        }
        // With a purchase nobody looks.
        let command = words("open --app=firefox -- https://a.example/");
        let all = within_the_offer(&command, |_| None, |_| true);
        assert_eq!(all.unwrap(), command);
    }

    /// The command of each call in the code of the extension.
    fn asked_for() -> Vec<String> {
        let folder =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/platform-macos/shortcuts");
        let mut commands = Vec::new();
        for file in fs::read_dir(folder).unwrap() {
            let code = fs::read_to_string(file.unwrap().path()).unwrap();
            for call in code.split("Application.run(").skip(1) {
                let list = call.split(']').next().unwrap().trim_start();
                let list = list.strip_prefix('[').unwrap();
                let words = list.split(", ").filter(|word| !word.contains("--"));
                let words: Vec<&str> = words.map(|word| word.trim_matches('"')).collect();
                for which in ["primary", "alternative"] {
                    commands.push(words.join(" ").replace("rawValue", which));
                }
            }
        }
        commands.sort();
        commands.dedup();
        commands
    }

    #[test]
    fn every_action_is_a_command_of_the_cli() {
        let mut known: Vec<String> = COMMANDS.iter().map(|words| words.join(" ")).collect();
        known.sort();
        assert_eq!(asked_for(), known);
        let table = Path::new(env!("CARGO_MANIFEST_DIR")).join("../viareto-cli/src/main.rs");
        let table = fs::read_to_string(table).unwrap();
        for command in known {
            assert!(
                table.contains(&format!("name: \"{command}\",")),
                "{command}"
            );
        }
    }

    #[test]
    fn a_program_gets_the_input_and_says_what_went_wrong() {
        let call = |script: &str| {
            let call = serde_json::json!({
                "version": 4,
                "command": ["-c", script],
                "input": "a link\n",
            });
            run(Path::new("/bin/sh"), serde_json::from_value(call).unwrap()).unwrap()
        };
        let answer = call("cat; echo 'viareto-cli: not there' >&2; exit 2");
        assert_eq!(
            (answer.status, &*answer.output, &*answer.problem),
            (2, "a link\n", "not there")
        );
        // It reads nothing.
        assert_eq!(call("exit 0").status, 0);
    }
}

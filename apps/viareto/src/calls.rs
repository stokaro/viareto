//! The commands that the extension for the Shortcuts app asks for.
//!
//! macOS keeps an extension in a sandbox, where it can neither read the
//! settings nor start a browser with a profile. So the running application
//! starts `viareto-cli` for it. An action is then the same operation as the
//! command, and the extension decides nothing.

use std::env;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;

use viareto_core::say;
use viareto_system::handover::{Answer, Call};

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

pub fn answer(call: Call) -> Answer {
    let failed = |problem: String| Answer {
        status: 1,
        output: String::new(),
        problem,
    };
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

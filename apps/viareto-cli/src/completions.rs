//! `completions`: scripts that let a shell complete commands and options.
//!
//! They are made from the command table, so they cannot miss an option.

use std::fmt::Write as _;

use serde_json::json;

use crate::args::{Command, Operands, Opt, Outcome, Parsed};
use crate::{COMMANDS, FILE, SCHEMA_VERSION, pretty};

pub const SHELLS: &[&str] = &["bash", "zsh", "fish", "powershell"];

fn script(shell: &str) -> String {
    match shell {
        "bash" => bash(COMMANDS),
        "zsh" => zsh(COMMANDS),
        "fish" => fish(COMMANDS),
        _ => powershell(COMMANDS),
    }
}

pub fn print(arguments: &Parsed) -> Outcome {
    let shell = &arguments.operands[0];
    let script = script(shell);
    Ok(if arguments.has("--json") {
        pretty(&json!({
            "schema_version": SCHEMA_VERSION,
            "shell": shell,
            "script": script,
        }))
    } else {
        script.trim_end().to_owned()
    })
}

/// What can follow some words of the command line.
struct Place<'a> {
    /// No word, the first word of a command, or both of its words.
    words: Vec<&'static str>,
    /// The next words, with what they do.
    next: Vec<(&'static str, String)>,
    options: &'a [Opt],
    takes_file: bool,
}

/// The first and the second words of the commands. A first word that is no
/// command itself is explained by the words that can follow it.
fn places(commands: &[Command]) -> Vec<Place<'_>> {
    let split = |command: &Command| {
        let mut words = command.name.split(' ');
        (words.next().unwrap_or_default(), words.next())
    };
    let mut first: Vec<(&'static str, String)> = Vec::new();
    let mut places = Vec::new();
    for command in commands {
        let (word, second) = split(command);
        if second.is_none() || !first.iter().any(|(known, _)| *known == word) {
            let mut next: Vec<(&'static str, String)> = commands
                .iter()
                .filter_map(|other| match split(other) {
                    (first, Some(second)) if first == word => {
                        Some((second, other.about.to_owned()))
                    }
                    _ => None,
                })
                .collect();
            let about = if second.is_none() {
                command.about.to_owned()
            } else {
                next.iter()
                    .map(|(name, _)| *name)
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            if second.is_none()
                && let Operands::OneOf(_, choices) = command.operands
            {
                next.extend(choices.iter().map(|choice| (*choice, String::new())));
            }
            first.push((word, about));
            places.push(Place {
                words: vec![word],
                next,
                options: if second.is_none() {
                    command.options
                } else {
                    &[]
                },
                takes_file: second.is_none() && takes_file(command),
            });
        }
        if let Some(second) = second {
            places.push(Place {
                words: vec![word, second],
                next: Vec::new(),
                options: command.options,
                takes_file: takes_file(command),
            });
        }
    }
    places.insert(
        0,
        Place {
            words: Vec::new(),
            next: first,
            options: &[],
            takes_file: false,
        },
    );
    places
}

fn takes_file(command: &Command) -> bool {
    matches!(
        command.operands,
        Operands::One(FILE) | Operands::Many(FILE) | Operands::Any(FILE)
    )
}

/// The options that take a value: those with a file, and the others.
fn with_value(commands: &[Command]) -> (Vec<&'static str>, Vec<&'static str>) {
    let (mut files, mut others) = (Vec::new(), Vec::new());
    for option in commands.iter().flat_map(|command| command.options) {
        let list = match option.value {
            Some(FILE) => &mut files,
            Some(_) => &mut others,
            None => continue,
        };
        if !list.contains(&option.name) {
            list.push(option.name);
        }
    }
    (files, others)
}

/// A text in single quotes. `apostrophe` is how the shell writes one there.
fn quoted(text: &str, apostrophe: &str) -> String {
    format!("'{}'", text.replace('\'', apostrophe))
}

fn bash(commands: &[Command]) -> String {
    let (files, others) = with_value(commands);
    let mut cases = String::new();
    for place in places(commands) {
        let next = place.next.iter().map(|(name, _)| *name);
        let options = place.options.iter().map(|option| option.name);
        let words: Vec<&str> = next.chain(options).collect();
        let files = if place.takes_file { " files=1" } else { "" };
        let _ = writeln!(
            cases,
            "        '{}') words='{}'{files} ;;",
            place.words.join(" "),
            words.join(" ")
        );
    }
    format!(
        r#"# Completion of viareto-cli for bash.
_viareto_cli() {{
    local word="${{COMP_WORDS[COMP_CWORD]}}" before="${{COMP_WORDS[COMP_CWORD-1]}}"
    local place='' words='' files='' index
    COMPREPLY=()
    case "$before" in
        {files}|{others}) return ;;
    esac
    for ((index = 1; index < COMP_CWORD && index < 3; index++)); do
        case "$place ${{COMP_WORDS[index]}}" in
            {pairs}) place="$place ${{COMP_WORDS[index]}}" ;;
            *) [ "$index" = 1 ] && place="${{COMP_WORDS[index]}}" ;;
        esac
    done
    case "$place" in
{cases}    esac
    # Without an answer from here, bash completes the names of files.
    if [ -n "$files" ] && [ "${{word#-}}" = "$word" ]; then
        return
    fi
    COMPREPLY=($(compgen -W "$words" -- "$word"))
}}
complete -o default -F _viareto_cli viareto-cli
"#,
        files = files.join("|"),
        others = others.join("|"),
        pairs = pairs(commands, "|"),
    )
}

/// The commands of two words, each in single quotes.
fn pairs(commands: &[Command], between: &str) -> String {
    let names = commands.iter().map(|command| command.name);
    let pairs = names.filter(|name| name.contains(' '));
    let pairs: Vec<String> = pairs.map(|name| format!("'{name}'")).collect();
    pairs.join(between)
}

fn zsh(commands: &[Command]) -> String {
    let (files, others) = with_value(commands);
    let entry = |name: &str, about: &str| {
        let about = about.replace(':', "\\:");
        let text = [name, &about].join(if about.is_empty() { "" } else { ":" });
        format!(" {}", quoted(&text, r"'\''"))
    };
    let mut cases = String::new();
    for place in places(commands) {
        let next = place.next.iter().map(|(name, about)| entry(name, about));
        let options = place.options.iter();
        let options = options.map(|option| entry(option.name, option.about));
        let _ = writeln!(
            cases,
            "        '{}') next=({} ) options=({} ){} ;;",
            place.words.join(" "),
            next.collect::<String>(),
            options.collect::<String>(),
            if place.takes_file { " files=1" } else { "" },
        );
    }
    format!(
        r#"#compdef viareto-cli
# Completion of viareto-cli for zsh.
_viareto_cli() {{
    local place='' files=''
    local -a next options
    case "$words[CURRENT-1]" in
        {files}) _files; return ;;
        {others}) return 1 ;;
    esac
    if (( CURRENT > 2 )); then
        place="$words[2]"
    fi
    if (( CURRENT > 3 )); then
        case "$words[2] $words[3]" in
            {pairs}) place="$words[2] $words[3]" ;;
        esac
    fi
    case "$place" in
{cases}    esac
    (( $#next )) && _describe command next
    (( $#options )) && _describe -o option options
    [[ -n "$files" ]] && _files
}}
if [[ "$funcstack[1]" == _viareto_cli ]]; then
    _viareto_cli "$@"
else
    compdef _viareto_cli viareto-cli
fi
"#,
        files = files.join("|"),
        others = others.join("|"),
        pairs = pairs(commands, "|"),
    )
}

fn fish(commands: &[Command]) -> String {
    let mut lines = String::new();
    let quoted = |text: &str| quoted(&text.replace('\\', "\\\\"), "\\'");
    for place in places(commands) {
        let words = place.words.join(" ");
        let condition = quoted(&format!("__viareto_cli_at \"{words}\""));
        for (name, about) in &place.next {
            let _ = writeln!(
                lines,
                "complete -c viareto-cli -n {condition} -a {name} -d {}",
                quoted(about)
            );
        }
        for option in place.options {
            let value = match option.value {
                Some(FILE) => " -r -F",
                Some(_) => " -x",
                None => "",
            };
            let _ = writeln!(
                lines,
                "complete -c viareto-cli -n {condition} -l {}{value} -d {}",
                option.name.trim_start_matches('-'),
                quoted(option.about)
            );
        }
        if place.takes_file {
            let _ = writeln!(lines, "complete -c viareto-cli -n {condition} -F");
        }
    }
    format!(
        r#"# Completion of viareto-cli for fish.
function __viareto_cli_at --description 'Whether these words of a command are there'
    set -l words (commandline -opc)[2..-1]
    set -l place "$words[1]"
    if contains -- "$words[1] $words[2]" {pairs}
        set place "$words[1] $words[2]"
    end
    test "$place" = "$argv[1]"
end
complete -c viareto-cli -f
{lines}"#,
        pairs = pairs(commands, " "),
    )
}

fn powershell(commands: &[Command]) -> String {
    let (files, others) = with_value(commands);
    let list = |names: &[&str]| {
        let names: Vec<String> = names.iter().map(|name| format!("'{name}'")).collect();
        names.join(", ")
    };
    let mut cases = String::new();
    for place in places(commands) {
        let next = place.next.iter();
        let next = next.map(|(name, about)| (*name, about.as_str()));
        let options = place.options.iter();
        let options = options.map(|option| (option.name, option.about));
        let _ = writeln!(cases, "        '{}' {{", place.words.join(" "));
        for (name, about) in next.chain(options) {
            // PowerShell takes no empty explanation.
            let about = if about.is_empty() { name } else { about };
            let _ = writeln!(cases, "            '{name}' = {}", quoted(about, "''"));
        }
        cases.push_str("        }\n");
    }
    // An ordered table for each place.
    let cases = cases.replace("' {\n", "' = [ordered]@{\n");
    let with_files: Vec<String> = places(commands)
        .iter()
        .filter(|place| place.takes_file)
        .map(|place| place.words.join(" "))
        .collect();
    let with_files: Vec<&str> = with_files.iter().map(String::as_str).collect();
    format!(
        r#"# Completion of viareto-cli for PowerShell.
Register-ArgumentCompleter -Native -CommandName 'viareto-cli', 'viareto-cli.exe' -ScriptBlock {{
    param($word, $line, $cursor)
    $places = @{{
{cases}    }}
    $words = @($line.CommandElements | Where-Object {{ $_.Extent.EndOffset -lt $cursor }} |
        Select-Object -Skip 1 | ForEach-Object {{ $_.ToString() }})
    $before = if ($words.Count) {{ $words[-1] }} else {{ '' }}
    if ($before -in {others}) {{ return }}
    $place = if ($words.Count) {{ $words[0] }} else {{ '' }}
    if ($words.Count -gt 1 -and $places.Contains("$($words[0]) $($words[1])")) {{
        $place = "$($words[0]) $($words[1])"
    }}
    $isValue = $before -in {files}
    if (-not $isValue -and $places.Contains($place)) {{
        foreach ($entry in $places[$place].GetEnumerator()) {{
            if ($entry.Key -like "$word*") {{
                [System.Management.Automation.CompletionResult]::new(
                    $entry.Key, $entry.Key, 'ParameterValue', $entry.Value)
            }}
        }}
    }}
    if ($isValue -or $place -in {with_files}) {{
        [System.Management.Automation.CompletionCompleters]::CompleteFilename($word)
    }}
}}
"#,
        others = list(&others),
        files = list(&files),
        with_files = list(&with_files),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_has_every_command_and_option() {
        for shell in SHELLS {
            let script = script(shell);
            for command in COMMANDS {
                for word in command.name.split(' ') {
                    assert!(script.contains(word), "{shell}: {word}");
                }
                for option in command.options {
                    let name = option.name.trim_start_matches('-');
                    assert!(script.contains(name), "{shell}: {name}");
                }
            }
        }
    }

    #[test]
    fn a_group_of_commands_is_explained_by_its_words() {
        let places = places(COMMANDS);
        let about = |word: &str| {
            let mut next = places[0].next.iter();
            let found = next.find(|(name, _)| *name == word);
            found.map(|(_, about)| about.clone()).unwrap()
        };
        assert_eq!(about("rules"), "list, test, check, export, import");
        assert_eq!(about("primary"), "Show the primary browser");
        let words = |name: &str| {
            let mut found = places.iter().filter(|place| place.words.join(" ") == name);
            let place = found.next().unwrap();
            assert!(found.next().is_none(), "{name} is there twice");
            place.next.len()
        };
        assert_eq!(
            (words("rules"), words("primary"), words("rules test")),
            (5, 2, 0)
        );
    }

    #[test]
    fn an_apostrophe_does_not_end_a_text() {
        assert_eq!(quoted("a'b", r"'\''"), r"'a'\''b'");
        assert_eq!(quoted("a'b", "''"), "'a''b'");
    }
}

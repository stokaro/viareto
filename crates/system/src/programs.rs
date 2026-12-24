//! Which program on Windows a link came from.
//!
//! Windows says nothing about the sender of a link, but the program that asks
//! for it starts the handler itself in most cases. So the parent of the
//! started program is the sender, or a helper that the sender started. This
//! module follows that way through a function, so its tests run on every
//! system.

use std::path::PathBuf;

/// More steps than any real way from an app to its helper has.
const STEPS: usize = 8;

/// A page inside an app runs in a process of its own.
const HELPERS: &[&str] = &["msedgewebview2.exe", "rundll32.exe"];

/// They run commands for a person who types them in another program.
const SHELLS: &[&str] = &["cmd.exe", "powershell.exe", "pwsh.exe"];

/// Parts of Windows that start programs for others.
const BROKERS: &[&str] = &[
    "applicationframehost.exe",
    "backgroundtaskhost.exe",
    "dllhost.exe",
    "launchwinapp.exe",
    "openwith.exe",
    "runtimebroker.exe",
    "services.exe",
    "sihost.exe",
    "svchost.exe",
    "taskhostw.exe",
];

/// The file manager starts what the user picks in the start menu too.
const EXPLORER: &str = "explorer.exe";

/// A process as Windows describes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Program {
    pub path: PathBuf,
    /// The identity of an app from a package.
    pub package: Option<String>,
    /// The process that started it, if that one still runs.
    pub parent: Option<u32>,
}

impl Program {
    /// The name of the file. It stays when an update puts the app into a new
    /// folder, and it is the same on every computer.
    pub fn file(&self) -> String {
        // The separator is not one on the systems where only the tests run.
        let path = self.path.to_string_lossy();
        let name = path.rsplit(['\\', '/']).next().unwrap_or_default();
        name.to_lowercase()
    }

    fn is_one_of(&self, names: &[&str]) -> bool {
        names.contains(&self.file().as_str())
    }
}

/// The program that asked for a link. `start` is the parent of the program
/// that Windows started for it.
pub fn sender(start: Option<u32>, program: &dyn Fn(u32) -> Option<Program>) -> Option<Program> {
    let first = program(start?)?;
    if first.is_one_of(BROKERS) {
        return None;
    }
    let mut passed = first.clone();
    for _ in 0..STEPS {
        if !passed.is_one_of(HELPERS) && !passed.is_one_of(SHELLS) {
            return Some(passed);
        }
        let Some(above) = passed.parent.and_then(program) else {
            break;
        };
        if above.is_one_of(BROKERS) || above.file() == EXPLORER {
            break;
        }
        passed = above;
    }
    // Nobody is above a shell that has a window of its own, but a helper
    // alone says nothing.
    Some(first).filter(|first| !first.is_one_of(HELPERS))
}

/// What the task bar and the desktop are made of. They are in front when no
/// app is.
pub fn is_desktop(class: &str) -> bool {
    [
        "Progman",
        "WorkerW",
        "Shell_TrayWnd",
        "Shell_SecondaryTrayWnd",
    ]
    .contains(&class)
}

/// The program that a shortcut leads to. Installers that keep each version in
/// its own folder point it at their updater, with the program as an argument.
pub fn behind_updater(program: &str, arguments: &str) -> Option<String> {
    if !program.eq_ignore_ascii_case("update.exe") {
        return None;
    }
    let mut words = arguments.split_whitespace();
    words.find(|word| word.eq_ignore_ascii_case("--processStart"))?;
    let name = words.next()?.trim_matches('"');
    Some(name.to_lowercase()).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// Finds the sender for a way that is written from the program that
    /// started the handler to the first one that is known.
    fn from(way: &[&str]) -> Option<String> {
        let programs: HashMap<u32, Program> = (1..)
            .zip(way)
            .map(|(id, name)| {
                let program = Program {
                    path: format!(r"C:\Apps\{name}").into(),
                    package: None,
                    parent: Some(id + 1),
                };
                (id, program)
            })
            .collect();
        sender(Some(1), &|id| programs.get(&id).cloned()).map(|program| program.file())
    }

    fn is(name: &str) -> Option<String> {
        Some(name.to_owned())
    }

    // The ways below were recorded on Windows 11 24H2 and Windows Server 2025.

    #[test]
    fn the_program_above_the_handler_is_the_sender() {
        assert_eq!(from(&["Slack.exe", "explorer.exe"]), is("slack.exe"));
        assert_eq!(
            from(&[
                "soffice.bin",
                "soffice.exe",
                "swriter.exe",
                "powershell.exe"
            ]),
            is("soffice.bin")
        );
        assert_eq!(
            from(&["WindowsTerminal.exe", "svchost.exe"]),
            is("windowsterminal.exe")
        );
        assert_eq!(from(&["explorer.exe", "svchost.exe"]), is("explorer.exe"));
    }

    #[test]
    fn a_page_in_an_app_belongs_to_the_app() {
        assert_eq!(
            from(&["msedgewebview2.exe", "ms-teams.exe"]),
            is("ms-teams.exe")
        );
        assert_eq!(
            from(&["msedgewebview2.exe", "msedgewebview2.exe", "olk.exe"]),
            is("olk.exe")
        );
        assert_eq!(from(&["msedgewebview2.exe"]), None);
        assert_eq!(from(&["rundll32.exe", "svchost.exe"]), None);
    }

    #[test]
    fn a_command_belongs_to_the_program_it_was_typed_in() {
        assert_eq!(
            from(&["cmd.exe", "WindowsTerminal.exe", "explorer.exe"]),
            is("windowsterminal.exe")
        );
        assert_eq!(from(&["pwsh.exe", "cmd.exe", "Code.exe"]), is("code.exe"));
        // The start menu started it, or nobody who is there still.
        assert_eq!(from(&["cmd.exe", "explorer.exe"]), is("cmd.exe"));
        assert_eq!(from(&["powershell.exe"]), is("powershell.exe"));
    }

    #[test]
    fn a_part_of_windows_hides_the_sender() {
        assert_eq!(from(&["svchost.exe", "services.exe"]), None);
        assert_eq!(from(&["RuntimeBroker.exe", "svchost.exe"]), None);
        assert_eq!(from(&[]), None);
        assert!(is_desktop("Progman") && !is_desktop("CabinetWClass"));
        assert_eq!(sender(None, &|_| None), None);
    }

    #[test]
    fn a_circle_of_parents_ends() {
        let cmd = Program {
            path: r"C:\Windows\System32\cmd.exe".into(),
            package: None,
            parent: Some(1),
        };
        assert_eq!(sender(Some(1), &|_| Some(cmd.clone())), Some(cmd.clone()));
    }

    #[test]
    fn a_shortcut_to_an_updater_names_the_program() {
        let named = |program, arguments| behind_updater(program, arguments);
        assert_eq!(
            named("Update.exe", "--processStart Discord.exe"),
            is("discord.exe")
        );
        assert_eq!(
            named("Update.exe", r#"--processStart "slack.exe" -a x"#),
            is("slack.exe")
        );
        assert_eq!(named("Update.exe", ""), None);
        assert_eq!(named("other.exe", "--processStart slack.exe"), None);
    }
}

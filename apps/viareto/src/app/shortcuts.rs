//! The shortcuts that work in every app: their page in the settings, and what
//! the system says about them.
//!
//! Only the system knows whether keys are free. So keys that the user has
//! recorded are tried first, and the settings get them when they work.

use viareto_core::feature::Platform;
use viareto_core::request::{Key as Held, Keys};
use viareto_core::settings;
use viareto_core::shortcuts::{Command, Place, Refusal, Shortcut};
use viareto_ui_model::{
    Control, Key, KeyName, Listened, Modifier, Recorder, Row, Section, Shortcut as Pressed, Taken,
};

/// What the application knows beside the settings.
#[derive(Default)]
pub struct Shortcuts {
    /// What the shell was told last.
    told: Vec<(Command, Shortcut)>,
    /// Keys that the system has to agree to.
    trial: Option<(Command, Shortcut)>,
    /// Keys that cannot be used. The field shows them with the reason until
    /// the user does something else with it.
    refused: Option<(Command, Shortcut, String)>,
    /// Shortcuts of the settings that do not work now.
    broken: Vec<(Command, String)>,
}

/// What the answer of the system means.
#[derive(Debug, Default, PartialEq)]
pub struct Heard {
    /// The settings get this shortcut.
    pub accepted: Option<(Command, Shortcut)>,
    /// Shortcuts that worked until now or have not been tried before.
    pub problems: Vec<String>,
}

const fn key(command: Command) -> &'static str {
    match command {
        Command::OpenMenu => "key-menu",
        Command::OpenCopied => "key-open-copied",
        Command::OpenCopiedAlternative => "key-open-copied-alternative",
    }
}

const fn label(command: Command) -> &'static str {
    match command {
        Command::OpenMenu => "Open the menu",
        Command::OpenCopied => "Open the copied link",
        Command::OpenCopiedAlternative => "Open it in the alternative browser",
    }
}

pub fn command(key: &Key) -> Option<Command> {
    Command::ALL
        .into_iter()
        .find(|command| self::key(*command) == key.as_str())
}

const HELD: [(Held, Modifier); 5] = [
    (Held::Control, Modifier::Control),
    (Held::Alt, Modifier::Alt),
    (Held::Shift, Modifier::Shift),
    (Held::Meta, Modifier::Command),
    (Held::Fn, Modifier::Fn),
];

fn pressed(shortcut: Shortcut) -> Pressed {
    let held = HELD.iter().filter(|(key, _)| shortcut.held.contains(*key));
    let held: Vec<Modifier> = held.map(|(_, modifier)| *modifier).collect();
    Pressed::new(&held, KeyName::Place(shortcut.place.name()))
}

/// `None` for a key that has no place.
pub fn recorded(pressed: &Pressed) -> Option<Shortcut> {
    let KeyName::Place(place) = pressed.key else {
        return None;
    };
    let held: Keys = HELD
        .iter()
        .filter(|(_, modifier)| pressed.modifiers.contains(modifier))
        .map(|(key, _)| *key)
        .collect();
    Some(Shortcut::new(held, Place::find(place)?))
}

fn refusal(refusal: Refusal, platform: Platform) -> &'static str {
    match (refusal, platform) {
        (Refusal::Bare, Platform::Macos) => "Hold Control, Option or Command with the key.",
        (Refusal::Bare, _) => "Hold Ctrl, Alt or Shift with the key.",
        (Refusal::Types, Platform::Macos) => {
            "Hold Control or Command as well. Option and Shift are for typing."
        }
        (Refusal::Types, _) => "Hold Ctrl or Alt as well. Shift is for typing.",
        (Refusal::Apps, Platform::Macos) => {
            "Apps use Command and one key for their own commands. Hold another key as well."
        }
        (Refusal::Apps, _) => {
            "Apps use Ctrl or Alt and one key for their own commands. Hold another key as well."
        }
        (Refusal::System, Platform::Macos) => "macOS keeps these keys for itself.",
        (Refusal::System, Platform::Windows) => "Windows keeps these keys for itself.",
        (Refusal::System, Platform::Linux) => "The system keeps these keys for itself.",
    }
}

fn taken(taken: &Taken, platform: Platform) -> String {
    match (taken, platform) {
        (Taken::BySystem, Platform::Macos) => {
            "macOS has a command with these keys, see System Settings > Keyboard.".to_owned()
        }
        (Taken::BySystem, _) => "The system has a command with these keys.".to_owned(),
        (Taken::ByApp, _) => {
            "Another app has these keys. The system does not say which one.".to_owned()
        }
        (Taken::Otherwise(why), _) => format!("The system did not take these keys: {why}."),
    }
}

impl Shortcuts {
    /// The user has done something with the field of this command.
    pub fn touched(&mut self, command: Command) {
        self.refused.take_if(|(of, ..)| *of == command);
        self.trial.take_if(|(of, _)| *of == command);
    }

    /// The page is gone, and with it the keys that were refused.
    pub fn forget(&mut self) {
        self.refused = None;
    }

    /// The user has pressed these keys in the field.
    pub fn try_out(
        &mut self,
        command: Command,
        shortcut: Shortcut,
        settings: &settings::Shortcuts,
        platform: Platform,
    ) {
        let problem = match shortcut.check(platform) {
            Err(why) => refusal(why, platform).to_owned(),
            Ok(()) => match settings.command_of(shortcut) {
                Some(other) if other != command => {
                    format!("“{}” has these keys already.", label(other))
                }
                _ => {
                    self.trial = Some((command, shortcut));
                    // Keys that did not work before may work now.
                    self.told.clear();
                    return;
                }
            },
        };
        self.refused = Some((command, shortcut, problem));
    }

    /// What the shell has to listen for, if that is something else than
    /// before.
    pub fn tell(&mut self, settings: &settings::Shortcuts) -> Option<Vec<(Key, Pressed)>> {
        let wanted: Vec<(Command, Shortcut)> = Command::ALL
            .into_iter()
            .filter_map(|command| {
                let trial = self.trial.filter(|(of, _)| *of == command);
                let shortcut = trial.map_or(settings.get(command), |(_, keys)| Some(keys));
                Some((command, shortcut?))
            })
            .collect();
        if wanted == self.told {
            return None;
        }
        self.told = wanted;
        let told = self.told.iter();
        Some(
            told.map(|(command, shortcut)| (key(*command).into(), pressed(*shortcut)))
                .collect(),
        )
    }

    /// The system has answered.
    pub fn heard(&mut self, listened: &[Listened], platform: Platform) -> Heard {
        let mut heard = Heard::default();
        let before = std::mem::take(&mut self.broken);
        for Listened {
            key,
            shortcut,
            result,
        } in listened
        {
            let (Some(command), Some(shortcut)) = (command(key), recorded(shortcut)) else {
                continue;
            };
            if self.trial == Some((command, shortcut)) {
                self.trial = None;
                match result {
                    Ok(()) => heard.accepted = Some((command, shortcut)),
                    Err(why) => self.refused = Some((command, shortcut, taken(why, platform))),
                }
            } else if let Err(why) = result {
                let why = taken(why, platform);
                if !before.iter().any(|(of, _)| *of == command) {
                    heard.problems.push(format!(
                        "The shortcut for “{}” does not work. {why}",
                        label(command)
                    ));
                }
                self.broken.push((command, why));
            }
        }
        heard
    }

    /// The rows of the page.
    pub fn describe(&self, settings: &settings::Shortcuts, platform: Platform) -> Vec<Section> {
        let rows = Command::ALL.into_iter().map(|command| {
            let refused = self.refused.as_ref().filter(|(of, ..)| *of == command);
            let trial = self.trial.filter(|(of, _)| *of == command);
            let shortcut = refused
                .map(|(_, shortcut, _)| *shortcut)
                .or(trial.map(|(_, shortcut)| shortcut))
                .or(settings.get(command));
            let broken = self.broken.iter().find(|(of, _)| *of == command);
            let problem = match (refused, broken) {
                (Some((.., problem)), None) if settings.get(command).is_some() => {
                    Some(format!("{problem} The shortcut from before still works."))
                }
                (Some((.., problem)), _) | (None, Some((_, problem))) => Some(problem.clone()),
                (None, None) => None,
            };
            let row = Row::new(
                key(command),
                label(command),
                Control::Shortcut(Recorder {
                    shortcut: shortcut.map(pressed),
                    empty: "Record Shortcut".to_owned(),
                    waiting: "Press the keys".to_owned(),
                    clear: "Remove the shortcut".to_owned(),
                }),
            )
            .words(&["keyboard", "hot key", "global", "clipboard"]);
            match problem {
                Some(problem) => row.problem(problem),
                None => row,
            }
        });
        // Windows knows the keys by what they are in a layout.
        let note = match platform {
            Platform::Windows => {
                "These keys work in every app. A shortcut goes with its letter when you change the keyboard layout."
            }
            Platform::Macos | Platform::Linux => {
                "These keys work in every app. A shortcut stays on the same keys of the keyboard when you change the layout."
            }
        };
        vec![Section::new(rows.collect()).note(note)]
    }
}

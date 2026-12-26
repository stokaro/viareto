//! The shortcuts that work in every app: their page in the settings, and what
//! the system says about them.
//!
//! Only the system knows whether keys are free. So keys that the user has
//! recorded are tried first, and the settings get them when they work.

use viareto_core::feature::Platform;
use viareto_core::ports::Assigned;
use viareto_core::request::{Key as Held, Keys};
use viareto_core::settings::{self, Settings};
use viareto_core::shortcuts::{Command, Place, Refusal, Shortcut};
use viareto_ui_model::{
    Button, Control, Key, KeyName, Listened, Modifier, Recorder, Row, Section, Shortcut as Pressed,
    Taken, Tone,
};

/// The button for the dialog of a desktop that assigns the keys.
pub const CHOOSE_KEYS: &str = "choose-keys";

/// What the user may type into the search of the settings for this page.
const WORDS: [&str; 4] = ["keyboard", "hot key", "global", "clipboard"];

/// Who gives the commands their keys.
#[derive(Default)]
enum Keeper {
    /// The user records them here, and the shell listens.
    #[default]
    Viareto,
    /// Only the desktop could, and it does not, for this reason.
    Nobody { why: String, looks: bool },
    /// The user chooses them in a dialog of the desktop.
    Desktop(Desktop),
}

struct Desktop {
    can_change: bool,
    /// `None` until the user has answered the dialog.
    keys: Option<Vec<Assigned>>,
    /// The dialog is open.
    asks: bool,
    /// The user was asked for the keys of the modes too.
    with_modes: bool,
    problem: Option<String>,
}

/// What a desktop that assigns the keys has said.
#[derive(Debug)]
pub enum Said {
    /// It has a dialog for them.
    Ready { can_change: bool },
    /// It has none, for this reason.
    Absent(String),
    /// The answer to [`KeysWish::Assign`] and [`KeysWish::Recall`]. `None`
    /// when the user has closed the dialog.
    Assigned(Result<Option<Vec<Assigned>>, String>),
    /// The user has changed the keys.
    Changed(Vec<Assigned>),
    /// The dialog did not open again.
    NotChanged(String),
}

/// What the application wants of a desktop that assigns the keys. The answer
/// is a [`Said`].
#[derive(Debug, PartialEq)]
pub enum KeysWish {
    /// Looks whether it has a dialog for them.
    Look,
    /// Keys for these commands, each with its description. The user gets a
    /// dialog.
    Assign(Vec<(String, String)>),
    /// The keys from an earlier start, without a dialog.
    Recall(Vec<(String, String)>),
    /// Opens the dialog again.
    Change,
}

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
    keeper: Keeper,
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
        Command::NextMode => "key-next-mode",
    }
}

const fn label(command: Command) -> &'static str {
    match command {
        Command::OpenMenu => "Open the menu",
        Command::OpenCopied => "Open the copied link",
        Command::OpenCopiedAlternative => "Open it in the alternative browser",
        Command::NextMode => "Switch to the next mode",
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

/// The commands for the dialog of the desktop, which has an order of its own.
/// So each description stands alone.
fn commands(with_modes: bool) -> Vec<(String, String)> {
    let commands = offered(with_modes).map(|command| {
        let text = match command {
            Command::OpenCopiedAlternative => "Open the copied link in the alternative browser",
            Command::OpenMenu | Command::OpenCopied | Command::NextMode => label(command),
        };
        (key(command).to_owned(), text.to_owned())
    });
    commands.collect()
}

/// The commands that do something. The one for the modes needs a mode.
fn offered(with_modes: bool) -> impl Iterator<Item = Command> {
    let commands = Command::ALL.into_iter();
    commands.filter(move |command| with_modes || *command != Command::NextMode)
}

impl Shortcuts {
    /// From now on the desktop assigns the keys.
    pub fn leave_to_desktop(&mut self) {
        self.keeper = Keeper::Nobody {
            why: "the desktop has not answered yet".to_owned(),
            looks: false,
        };
    }

    /// A desktop that had no dialog may have one now.
    pub fn look(&mut self) -> Option<KeysWish> {
        let Keeper::Nobody { looks, .. } = &mut self.keeper else {
            return None;
        };
        (!std::mem::replace(looks, true)).then_some(KeysWish::Look)
    }

    /// The user wants to choose keys. `with_modes` is whether there are modes.
    pub fn choose(&mut self, with_modes: bool) -> Option<KeysWish> {
        let Keeper::Desktop(desktop) = &mut self.keeper else {
            return None;
        };
        desktop.problem = None;
        if desktop.keys.is_some() && desktop.can_change && !desktop.lacks_modes(with_modes) {
            return Some(KeysWish::Change);
        }
        desktop.asks = true;
        desktop.with_modes = with_modes;
        Some(KeysWish::Assign(commands(with_modes)))
    }

    /// Whether the last dialog had the command for the modes.
    pub const fn asked_for_modes(&self) -> bool {
        match &self.keeper {
            Keeper::Desktop(desktop) => desktop.with_modes,
            Keeper::Viareto | Keeper::Nobody { .. } => false,
        }
    }

    /// Takes what the desktop says. `was_answered` is whether the user has
    /// answered the dialog at an earlier start, and `with_modes` whether it
    /// had the command for the modes. With another list the dialog would open
    /// again at a start.
    pub fn said(&mut self, said: Said, was_answered: bool, with_modes: bool) -> Option<KeysWish> {
        match (said, &mut self.keeper) {
            (Said::Ready { can_change }, _) => {
                self.keeper = Keeper::Desktop(Desktop {
                    can_change,
                    keys: None,
                    asks: was_answered,
                    with_modes,
                    problem: None,
                });
                return was_answered.then(|| KeysWish::Recall(commands(with_modes)));
            }
            (Said::Absent(why), _) => self.keeper = Keeper::Nobody { why, looks: false },
            (Said::Assigned(answer), Keeper::Desktop(desktop)) => {
                desktop.asks = false;
                match answer {
                    Ok(keys) => desktop.keys = keys,
                    Err(why) => desktop.problem = Some(failed(&why)),
                }
            }
            (Said::Changed(keys), Keeper::Desktop(desktop)) => {
                desktop.problem = None;
                desktop.keys = Some(keys);
            }
            (Said::NotChanged(why), Keeper::Desktop(desktop)) => {
                desktop.problem = Some(failed(&why));
            }
            (_, Keeper::Viareto | Keeper::Nobody { .. }) => {}
        }
        None
    }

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
    pub fn tell(&mut self, settings: &Settings) -> Option<Vec<(Key, Pressed)>> {
        if !matches!(self.keeper, Keeper::Viareto) {
            return None;
        }
        let with_modes = !settings.modes.is_empty();
        let settings = &settings.shortcuts;
        let wanted: Vec<(Command, Shortcut)> = offered(with_modes)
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
    pub fn describe(&self, settings: &Settings, platform: Platform) -> Vec<Section> {
        let with_modes = !settings.modes.is_empty();
        match &self.keeper {
            Keeper::Viareto => {}
            Keeper::Nobody { why, .. } => return vec![Section::new(vec![absent(why)])],
            Keeper::Desktop(desktop) => return vec![desktop.describe(with_modes)],
        }
        let settings = &settings.shortcuts;
        let rows = offered(with_modes).map(|command| {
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
            .words(&WORDS);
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

fn failed(why: &str) -> String {
    format!("The desktop did not assign the keys: {why}.")
}

fn absent(why: &str) -> Row {
    let text = format!(
        "Viareto could have keys that work in every app. That does not work here, because {why}."
    );
    let control = Control::Note {
        tone: Tone::Plain,
        text,
        buttons: Vec::new(),
    };
    Row::new("no-shortcuts", "Shortcuts", control)
}

impl Desktop {
    /// Whether there are modes, and the dialog has not asked for their keys.
    const fn lacks_modes(&self, with_modes: bool) -> bool {
        with_modes && !self.with_modes
    }

    fn describe(&self, with_modes: bool) -> Section {
        let mut rows: Vec<Row> = offered(with_modes)
            .map(|command| {
                let mut keys = self.keys.iter().flatten();
                let keys = keys.find(|keys| keys.command == key(command));
                let (text, tone) = match keys {
                    Some(keys) => (keys.keys.clone(), Tone::Plain),
                    None => ("No keys".to_owned(), Tone::Secondary),
                };
                let control = Control::Value {
                    text,
                    tone,
                    code: false,
                };
                Row::new(key(command), label(command), control).words(&WORDS)
            })
            .collect();
        let button = match &self.keys {
            Some(_) if self.lacks_modes(with_modes) => Some("Choose Keys…"),
            Some(_) if self.can_change => Some("Change Keys…"),
            Some(keys) if !keys.is_empty() => None,
            _ => Some("Choose Keys…"),
        };
        let note = match button {
            Some(_) => {
                "These keys work in every app. Your desktop assigns them, and a dialog of the desktop asks you which ones."
            }
            None => {
                "These keys work in every app. Your desktop assigns them. You can change them in its settings for the keyboard."
            }
        };
        if let Some(button) = button {
            let button = Button::new(CHOOSE_KEYS, button).enabled(!self.asks);
            let row =
                Row::new("desktop-keys", "Keys", Control::Buttons(vec![button])).words(&WORDS);
            rows.push(match &self.problem {
                Some(problem) => row.problem(problem.clone()),
                None => row,
            });
        }
        Section::new(rows).note(note)
    }
}

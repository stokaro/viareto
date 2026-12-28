//! Combinations of keys that work in every app.
//!
//! A shortcut names its key by the place on the keyboard, so it stays under
//! the same fingers when the user changes the layout. The names are those of
//! the W3C, <https://www.w3.org/TR/uievents-code/>: `KeyQ` is the key right of
//! Tab, whatever it types.

use serde::{Deserialize, Serialize};

use crate::feature::Platform;
use crate::request::{Key, Keys};
use crate::say;

/// The places that a shortcut can use. The first ones type something.
const PLACES: &[&str] = &[
    "KeyA",
    "KeyB",
    "KeyC",
    "KeyD",
    "KeyE",
    "KeyF",
    "KeyG",
    "KeyH",
    "KeyI",
    "KeyJ",
    "KeyK",
    "KeyL",
    "KeyM",
    "KeyN",
    "KeyO",
    "KeyP",
    "KeyQ",
    "KeyR",
    "KeyS",
    "KeyT",
    "KeyU",
    "KeyV",
    "KeyW",
    "KeyX",
    "KeyY",
    "KeyZ",
    "Digit0",
    "Digit1",
    "Digit2",
    "Digit3",
    "Digit4",
    "Digit5",
    "Digit6",
    "Digit7",
    "Digit8",
    "Digit9",
    "Backquote",
    "Minus",
    "Equal",
    "BracketLeft",
    "BracketRight",
    "Backslash",
    "Semicolon",
    "Quote",
    "Comma",
    "Period",
    "Slash",
    "IntlBackslash",
    "IntlRo",
    "IntlYen",
    "Space",
    "Numpad0",
    "Numpad1",
    "Numpad2",
    "Numpad3",
    "Numpad4",
    "Numpad5",
    "Numpad6",
    "Numpad7",
    "Numpad8",
    "Numpad9",
    "NumpadAdd",
    "NumpadDecimal",
    "NumpadDivide",
    "NumpadEqual",
    "NumpadMultiply",
    "NumpadSubtract",
    "NumpadEnter",
    "Enter",
    "Tab",
    "Backspace",
    "Escape",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowUp",
    "ArrowDown",
    "F1",
    "F2",
    "F3",
    "F4",
    "F5",
    "F6",
    "F7",
    "F8",
    "F9",
    "F10",
    "F11",
    "F12",
    "F13",
    "F14",
    "F15",
    "F16",
    "F17",
    "F18",
    "F19",
    "F20",
    "F21",
    "F22",
    "F23",
    "F24",
];

/// A key by its place on the keyboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place(&'static str);

impl Place {
    pub fn find(name: &str) -> Option<Place> {
        let mut places = PLACES.iter();
        places.find(|place| **place == name).map(|name| Place(name))
    }

    pub const fn name(self) -> &'static str {
        self.0
    }

    pub fn all() -> impl Iterator<Item = Place> {
        PLACES.iter().map(|name| Place(name))
    }
}

/// Keys that are pressed together.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "Written", into = "Written")]
pub struct Shortcut {
    pub held: Keys,
    pub place: Place,
}

/// A shortcut in the settings file.
#[derive(Deserialize, Serialize)]
struct Written {
    modifiers: Vec<Key>,
    key: String,
}

impl TryFrom<Written> for Shortcut {
    type Error = String;

    fn try_from(written: Written) -> Result<Shortcut, String> {
        let place = Place::find(&written.key)
            .ok_or_else(|| say!("settings-not-key", name = format!("{:?}", written.key)))?;
        Ok(Shortcut::new(
            written.modifiers.into_iter().collect(),
            place,
        ))
    }
}

impl From<Shortcut> for Written {
    fn from(shortcut: Shortcut) -> Written {
        Written {
            modifiers: shortcut.held.iter().collect(),
            key: shortcut.place.name().to_owned(),
        }
    }
}

/// What a shortcut does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    OpenMenu,
    /// Opens the link in the copied text.
    OpenCopied,
    /// The same, as if the key for the alternative browser was held.
    OpenCopiedAlternative,
    /// Switches to the mode after the one in force.
    NextMode,
}

impl Command {
    pub const ALL: [Command; 4] = [
        Command::OpenMenu,
        Command::OpenCopied,
        Command::OpenCopiedAlternative,
        Command::NextMode,
    ];
}

/// Why keys cannot be a shortcut for all apps.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    /// No other key is held.
    Bare,
    /// The keys are for typing.
    Types,
    /// Apps have commands of their own there.
    Apps,
    /// The system keeps the keys for itself.
    System,
}

const CONTROL: Keys = Keys::NONE.with(Key::Control);
const ALT: Keys = Keys::NONE.with(Key::Alt);
const SHIFT: Keys = Keys::NONE.with(Key::Shift);
const META: Keys = Keys::NONE.with(Key::Meta);

/// What macOS does whatever the user chose in its settings: force an app to
/// quit, lock the screen, log out.
/// <https://support.apple.com/en-us/102650>
const FIXED_ON_MACOS: &[(Keys, &str)] = &[
    (META.with(Key::Alt), "Escape"),
    (META.with(Key::Control), "KeyQ"),
    (META.with(Key::Shift), "KeyQ"),
    (META.with(Key::Shift).with(Key::Alt), "KeyQ"),
];

/// Windows, its task manager and the menus of its windows.
/// <https://support.microsoft.com/en-us/windows/dcc61a57-8ff0-cffe-9796-cb9706c75eec>
const FIXED_ON_WINDOWS: &[(Keys, &str)] = &[
    (CONTROL.with(Key::Alt), "Delete"),
    (CONTROL.with(Key::Shift), "Escape"),
    (CONTROL, "Escape"),
    (CONTROL.with(Key::Alt), "Tab"),
    (ALT, "Tab"),
    (ALT.with(Key::Shift), "Tab"),
    (ALT, "Escape"),
    (ALT, "F4"),
    (ALT, "Space"),
];

impl Shortcut {
    /// Fn does not count: the keyboard keeps it to itself.
    pub fn new(held: Keys, place: Place) -> Shortcut {
        Shortcut {
            held: held.iter().filter(|key| *key != Key::Fn).collect(),
            place,
        }
    }

    /// Whether the platform leaves these keys to its apps. What the user
    /// changed in the settings of the system, only the system knows.
    pub fn check(self, platform: Platform) -> Result<(), Refusal> {
        let is_one_of = |fixed: &[(Keys, &str)]| {
            fixed
                .iter()
                .any(|(held, place)| *held == self.held && *place == self.place.name())
        };
        if self.held.is_empty() {
            return Err(Refusal::Bare);
        }
        match platform {
            Platform::Macos => {
                if is_one_of(FIXED_ON_MACOS) {
                    Err(Refusal::System)
                } else if self.held == META {
                    Err(Refusal::Apps)
                } else if !self.held.contains(Key::Control) && !self.held.contains(Key::Meta) {
                    // macOS 15 refused such keys, because they can be part of
                    // a password.
                    // <https://developer.apple.com/forums/thread/763878>
                    Err(Refusal::Types)
                } else {
                    Ok(())
                }
            }
            Platform::Windows => {
                // Windows reserves its key, and F12 for debuggers.
                // <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey>
                if self.held.contains(Key::Meta)
                    || self.place.name() == "F12"
                    || is_one_of(FIXED_ON_WINDOWS)
                {
                    Err(Refusal::System)
                } else {
                    self.has_two_keys()
                }
            }
            Platform::Linux => self.has_two_keys(),
        }
    }

    /// Shift types, and one other key alone belongs to the menus and commands
    /// of apps.
    fn has_two_keys(self) -> Result<(), Refusal> {
        if self.held == SHIFT {
            Err(Refusal::Types)
        } else if self.held == CONTROL || self.held == ALT {
            Err(Refusal::Apps)
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(held: &[Key], place: &str) -> Shortcut {
        Shortcut::new(held.iter().copied().collect(), Place::find(place).unwrap())
    }

    #[test]
    fn a_shortcut_needs_keys_that_are_free() {
        use Key::{Alt, Control, Fn, Meta, Shift};
        use Platform::{Linux, Macos, Windows};

        for (platform, held, place, expected) in [
            (Macos, &[][..], "KeyO", Err(Refusal::Bare)),
            (Macos, &[], "F5", Err(Refusal::Bare)),
            (Macos, &[Fn], "F5", Err(Refusal::Bare)),
            (Macos, &[Shift], "KeyO", Err(Refusal::Types)),
            (Macos, &[Alt, Shift], "KeyO", Err(Refusal::Types)),
            (Macos, &[Meta], "KeyC", Err(Refusal::Apps)),
            (Macos, &[Meta, Alt], "Escape", Err(Refusal::System)),
            (Macos, &[Meta, Alt], "KeyO", Ok(())),
            (Macos, &[Control], "KeyO", Ok(())),
            (Macos, &[Control, Alt], "KeyO", Ok(())),
            (Windows, &[], "F5", Err(Refusal::Bare)),
            (Windows, &[Shift], "KeyO", Err(Refusal::Types)),
            (Windows, &[Control], "KeyC", Err(Refusal::Apps)),
            (Windows, &[Alt], "KeyF", Err(Refusal::Apps)),
            (Windows, &[Alt], "F4", Err(Refusal::System)),
            (Windows, &[Meta, Control], "KeyO", Err(Refusal::System)),
            (Windows, &[Control, Alt], "F12", Err(Refusal::System)),
            (Windows, &[Control, Shift], "KeyO", Ok(())),
            (Linux, &[Control], "KeyC", Err(Refusal::Apps)),
            (Linux, &[Meta], "KeyO", Ok(())),
            (Linux, &[Control, Alt], "KeyO", Ok(())),
        ] {
            assert_eq!(
                shortcut(held, place).check(platform),
                expected,
                "{platform:?} {held:?} {place}"
            );
        }
    }

    #[test]
    fn it_is_written_with_names() {
        let open = shortcut(&[Key::Alt, Key::Control, Key::Fn], "KeyO");
        let written = serde_json::to_value(open).unwrap();
        assert_eq!(
            written,
            serde_json::json!({ "modifiers": ["control", "alt"], "key": "KeyO" })
        );
        assert_eq!(serde_json::from_value::<Shortcut>(written).unwrap(), open);
        let error = serde_json::from_str::<Shortcut>(r#"{ "modifiers": [], "key": "O" }"#);
        assert!(error.unwrap_err().to_string().contains("no key"));
    }

    #[test]
    fn every_place_has_one_name() {
        for place in Place::all() {
            assert_eq!(Place::find(place.name()), Some(place));
        }
        let names: std::collections::BTreeSet<_> = PLACES.iter().collect();
        assert_eq!(names.len(), PLACES.len());
        for (_, name) in FIXED_ON_MACOS.iter().chain(FIXED_ON_WINDOWS) {
            assert!(Place::find(name).is_some(), "{name}");
        }
    }
}

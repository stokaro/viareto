//! Keys: which are held, how Windows writes a combination, and the place of a
//! key on the keyboard.

use viareto_ui_model::{KeyName, Modifier, Shortcut};

use crate::native::win32;
use crate::native::winui::{KeyRoutedEventArgs, VirtualKey};

/// In the order in which Windows writes them, with their virtual key codes.
const MODIFIERS: [(Modifier, &[u16], &str); 4] = [
    (Modifier::Command, &[0x5B, 0x5C], "Win"),
    (Modifier::Control, &[0x11], "Ctrl"),
    (Modifier::Alt, &[0x12], "Alt"),
    (Modifier::Shift, &[0x10], "Shift"),
];

/// The modifiers that the user holds.
pub fn held() -> Vec<Modifier> {
    held_by(win32::is_down)
}

fn held_by(is_down: impl Fn(u16) -> bool) -> Vec<Modifier> {
    let is_down = |keys: &[u16]| keys.iter().any(|key| is_down(*key));
    let held = MODIFIERS.iter().filter(|(_, keys, _)| is_down(keys));
    let mut held: Vec<Modifier> = held.map(|(modifier, _, _)| *modifier).collect();
    held.sort_unstable();
    held
}

/// The same while no key is being handled, such as when a window opens.
pub fn held_now() -> Vec<Modifier> {
    held_by(win32::is_down_now)
}

/// What a key types without another one: a small letter of the user's layout,
/// and the Latin one that the layout keeps for shortcuts.
pub fn letters(key: VirtualKey, code: u32) -> Vec<char> {
    let digit = key.0 - VirtualKey::NumberPad0.0;
    if let Some(digit) = u32::try_from(digit)
        .ok()
        .and_then(|digit| char::from_digit(digit, 10))
    {
        return vec![digit];
    }
    let typed = u16::try_from(code).ok().and_then(win32::typed);
    let mut letters: Vec<char> = typed.into_iter().flat_map(char::to_lowercase).collect();
    let latin = u8::try_from(key.0).ok().map(char::from);
    letters.extend(
        latin
            .filter(char::is_ascii_uppercase)
            .map(|letter| letter.to_ascii_lowercase()),
    );
    letters
}

/// The modifier that a key is.
pub fn modifier(key: VirtualKey) -> Option<Modifier> {
    let key = match key {
        VirtualKey::LeftControl | VirtualKey::RightControl => VirtualKey::Control,
        VirtualKey::LeftMenu | VirtualKey::RightMenu => VirtualKey::Menu,
        VirtualKey::LeftShift | VirtualKey::RightShift => VirtualKey::Shift,
        key => key,
    };
    let mut all = MODIFIERS.iter();
    let found = all.find(|(_, keys, _)| keys.iter().any(|code| i32::from(*code) == key.0))?;
    Some(found.0)
}

/// The keys by their place, with the number that the keyboard sends. Letters,
/// digits and punctuation.
/// <https://learn.microsoft.com/en-us/windows/win32/inputdev/about-keyboard-input#scan-codes>
const PLACES: [(u16, &str); 49] = [
    (0x02, "Digit1"),
    (0x03, "Digit2"),
    (0x04, "Digit3"),
    (0x05, "Digit4"),
    (0x06, "Digit5"),
    (0x07, "Digit6"),
    (0x08, "Digit7"),
    (0x09, "Digit8"),
    (0x0A, "Digit9"),
    (0x0B, "Digit0"),
    (0x0C, "Minus"),
    (0x0D, "Equal"),
    (0x10, "KeyQ"),
    (0x11, "KeyW"),
    (0x12, "KeyE"),
    (0x13, "KeyR"),
    (0x14, "KeyT"),
    (0x15, "KeyY"),
    (0x16, "KeyU"),
    (0x17, "KeyI"),
    (0x18, "KeyO"),
    (0x19, "KeyP"),
    (0x1A, "BracketLeft"),
    (0x1B, "BracketRight"),
    (0x1E, "KeyA"),
    (0x1F, "KeyS"),
    (0x20, "KeyD"),
    (0x21, "KeyF"),
    (0x22, "KeyG"),
    (0x23, "KeyH"),
    (0x24, "KeyJ"),
    (0x25, "KeyK"),
    (0x26, "KeyL"),
    (0x27, "Semicolon"),
    (0x28, "Quote"),
    (0x29, "Backquote"),
    (0x2B, "Backslash"),
    (0x2C, "KeyZ"),
    (0x2D, "KeyX"),
    (0x2E, "KeyC"),
    (0x2F, "KeyV"),
    (0x30, "KeyB"),
    (0x31, "KeyN"),
    (0x32, "KeyM"),
    (0x33, "Comma"),
    (0x34, "Period"),
    (0x35, "Slash"),
    (0x56, "IntlBackslash"),
    (0x73, "IntlRo"),
];

const NAMED: [(VirtualKey, KeyName, &str); 15] = [
    (VirtualKey::Enter, KeyName::Return, "Enter"),
    (VirtualKey::Space, KeyName::Space, "Space"),
    (VirtualKey::Tab, KeyName::Tab, "Tab"),
    (VirtualKey::Escape, KeyName::Escape, "Esc"),
    (VirtualKey::Back, KeyName::Backspace, "Backspace"),
    (VirtualKey::Delete, KeyName::Delete, "Del"),
    (VirtualKey::Insert, KeyName::Insert, "Ins"),
    (VirtualKey::Home, KeyName::Home, "Home"),
    (VirtualKey::End, KeyName::End, "End"),
    (VirtualKey::PageUp, KeyName::PageUp, "Page Up"),
    (VirtualKey::PageDown, KeyName::PageDown, "Page Down"),
    (VirtualKey::Left, KeyName::Left, "Left"),
    (VirtualKey::Right, KeyName::Right, "Right"),
    (VirtualKey::Up, KeyName::Up, "Up"),
    (VirtualKey::Down, KeyName::Down, "Down"),
];

/// The number that Windows has for a key.
pub fn number(name: KeyName) -> Option<u32> {
    let code = |name: &str| {
        let mut places = PLACES.iter();
        places.find(|(_, place)| *place == name)
    };
    match name {
        KeyName::Character(letter) => {
            let letter = letter.to_ascii_uppercase();
            letter.is_ascii_alphanumeric().then_some(letter.into())
        }
        KeyName::Place(place) => win32::key_at(code(place)?.0),
        KeyName::Function(number @ 1..=24) => {
            u32::try_from(VirtualKey::F1.0 + i32::from(number) - 1).ok()
        }
        name => {
            let (key, ..) = NAMED.iter().find(|(_, named, _)| *named == name)?;
            u32::try_from(key.0).ok()
        }
    }
}

/// The place of a key on the keyboard.
pub fn place(code: u32) -> Option<&'static str> {
    let mut places = PLACES.iter();
    let (_, name) = places.find(|(number, _)| u32::from(*number) == code)?;
    Some(name)
}

/// The name of a key that was pressed. `None` for one that a shortcut cannot
/// have, such as a modifier.
pub fn name(event: &KeyRoutedEventArgs) -> Option<KeyName> {
    let key = event.Key().ok()?;
    let status = event.KeyStatus().ok()?;
    named(key, status.ScanCode, status.IsExtendedKey)
}

fn named(key: VirtualKey, code: u32, is_extended: bool) -> Option<KeyName> {
    if let Some((_, name, _)) = NAMED.iter().find(|(named, _, _)| *named == key) {
        return Some(*name);
    }
    let function = key.0 - VirtualKey::F1.0;
    if (0..24).contains(&function) {
        return u8::try_from(function + 1).ok().map(KeyName::Function);
    }
    // The keys of the number pad send the same numbers with a mark.
    let is_place = !is_extended && modifier(key).is_none();
    place(code).filter(|_| is_place).map(KeyName::Place)
}

/// A combination of keys as Windows writes it.
pub fn written(shortcut: &Shortcut) -> String {
    let held = MODIFIERS.iter();
    let held = held.filter(|(modifier, _, _)| shortcut.modifiers.contains(modifier));
    let mut parts: Vec<String> = held.map(|(_, _, text)| (*text).to_owned()).collect();
    parts.push(match shortcut.key {
        KeyName::Character(letter) => letter.to_uppercase().collect(),
        KeyName::Function(number) => format!("F{number}"),
        KeyName::Place(place) => {
            let code = PLACES.iter().find(|(_, name)| *name == place);
            let typed = code.and_then(|(code, _)| win32::typed(*code));
            // The keyboard has no such key. Its name is better than nothing.
            typed.map_or_else(|| place.to_owned(), |sign| sign.to_uppercase().collect())
        }
        name => {
            let mut all = NAMED.iter();
            let found = all.find(|(_, named, _)| *named == name);
            found.map_or_else(|| format!("{name:?}"), |(_, _, text)| (*text).to_owned())
        }
    });
    parts.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_combination_is_written_as_in_the_menus_of_windows() {
        let shortcut = Shortcut::new(
            &[Modifier::Shift, Modifier::Command, Modifier::Control],
            KeyName::Function(5),
        );
        assert_eq!(written(&shortcut), "Win+Ctrl+Shift+F5");
        let shortcut = Shortcut::new(&[Modifier::Alt], KeyName::PageDown);
        assert_eq!(written(&shortcut), "Alt+Page Down");
    }

    #[test]
    fn every_key_of_a_shortcut_has_a_number() {
        assert_eq!(number(KeyName::Function(1)), Some(0x70));
        assert_eq!(number(KeyName::Function(24)), Some(0x87));
        assert_eq!(number(KeyName::Function(25)), None);
        assert_eq!(number(KeyName::Character('q')), Some(0x51));
        assert_eq!(number(KeyName::Up), Some(0x26));
        assert_eq!(number(KeyName::Place("NoSuchKey")), None);
        // The layouts of the test machines have the letters of English.
        assert_eq!(number(KeyName::Place("Digit1")), Some(0x31));
    }

    #[test]
    fn a_key_has_the_name_of_its_place() {
        assert_eq!(
            named(VirtualKey::A, 0x10, false),
            Some(KeyName::Place("KeyQ"))
        );
        assert_eq!(
            named(VirtualKey::F24, 0x76, false),
            Some(KeyName::Function(24))
        );
        assert_eq!(named(VirtualKey::LeftShift, 0x2A, false), None);
        assert_eq!(named(VirtualKey::Divide, 0x35, true), None);
        assert_eq!(named(VirtualKey::Up, 0x48, true), Some(KeyName::Up));
    }
}

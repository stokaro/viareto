//! Keys: which are held, how the desktop writes a combination, and the place
//! of a key on the keyboard.

use adw::prelude::*;
use gtk::gdk;
use viareto_ui_model::{KeyName, Modifier, Shortcut};

const MODIFIERS: [(gdk::ModifierType, Modifier); 4] = [
    (gdk::ModifierType::CONTROL_MASK, Modifier::Control),
    (gdk::ModifierType::ALT_MASK, Modifier::Alt),
    (gdk::ModifierType::SHIFT_MASK, Modifier::Shift),
    (gdk::ModifierType::SUPER_MASK, Modifier::Command),
];

pub fn modifiers(state: gdk::ModifierType) -> Vec<Modifier> {
    MODIFIERS
        .into_iter()
        .filter(|(mask, _)| state.contains(*mask))
        .map(|(_, modifier)| modifier)
        .collect()
}

fn mask(modifiers: &[Modifier]) -> gdk::ModifierType {
    MODIFIERS
        .into_iter()
        .filter(|(_, modifier)| modifiers.contains(modifier))
        .fold(gdk::ModifierType::empty(), |all, (mask, _)| all | mask)
}

/// The modifier that a key is, or nothing.
pub fn modifier(key: gdk::Key) -> gdk::ModifierType {
    use gdk::Key;
    match key {
        Key::Control_L | Key::Control_R => gdk::ModifierType::CONTROL_MASK,
        Key::Shift_L | Key::Shift_R => gdk::ModifierType::SHIFT_MASK,
        // With Shift down, Alt is Meta in the usual layouts.
        Key::Alt_L | Key::Alt_R | Key::Meta_L | Key::Meta_R => gdk::ModifierType::ALT_MASK,
        Key::Super_L | Key::Super_R => gdk::ModifierType::SUPER_MASK,
        _ => gdk::ModifierType::empty(),
    }
}

/// The modifiers that are down now.
pub fn held() -> Vec<Modifier> {
    // GDK does not always know them under X11.
    if let Some(server) = crate::shell::server() {
        return modifiers(server.held());
    }
    gdk::Display::default()
        .and_then(|display| display.default_seat())
        .and_then(|seat| seat.keyboard())
        .map(|keyboard| modifiers(keyboard.modifier_state()))
        .unwrap_or_default()
}

/// The keys by their place, with the number that the kernel gives them, as in
/// `linux/input-event-codes.h`.
const PLACES: [(u32, &str); 106] = [
    (1, "Escape"),
    (2, "Digit1"),
    (3, "Digit2"),
    (4, "Digit3"),
    (5, "Digit4"),
    (6, "Digit5"),
    (7, "Digit6"),
    (8, "Digit7"),
    (9, "Digit8"),
    (10, "Digit9"),
    (11, "Digit0"),
    (12, "Minus"),
    (13, "Equal"),
    (14, "Backspace"),
    (15, "Tab"),
    (16, "KeyQ"),
    (17, "KeyW"),
    (18, "KeyE"),
    (19, "KeyR"),
    (20, "KeyT"),
    (21, "KeyY"),
    (22, "KeyU"),
    (23, "KeyI"),
    (24, "KeyO"),
    (25, "KeyP"),
    (26, "BracketLeft"),
    (27, "BracketRight"),
    (28, "Enter"),
    (30, "KeyA"),
    (31, "KeyS"),
    (32, "KeyD"),
    (33, "KeyF"),
    (34, "KeyG"),
    (35, "KeyH"),
    (36, "KeyJ"),
    (37, "KeyK"),
    (38, "KeyL"),
    (39, "Semicolon"),
    (40, "Quote"),
    (41, "Backquote"),
    (43, "Backslash"),
    (44, "KeyZ"),
    (45, "KeyX"),
    (46, "KeyC"),
    (47, "KeyV"),
    (48, "KeyB"),
    (49, "KeyN"),
    (50, "KeyM"),
    (51, "Comma"),
    (52, "Period"),
    (53, "Slash"),
    (55, "NumpadMultiply"),
    (57, "Space"),
    (59, "F1"),
    (60, "F2"),
    (61, "F3"),
    (62, "F4"),
    (63, "F5"),
    (64, "F6"),
    (65, "F7"),
    (66, "F8"),
    (67, "F9"),
    (68, "F10"),
    (71, "Numpad7"),
    (72, "Numpad8"),
    (73, "Numpad9"),
    (74, "NumpadSubtract"),
    (75, "Numpad4"),
    (76, "Numpad5"),
    (77, "Numpad6"),
    (78, "NumpadAdd"),
    (79, "Numpad1"),
    (80, "Numpad2"),
    (81, "Numpad3"),
    (82, "Numpad0"),
    (83, "NumpadDecimal"),
    (86, "IntlBackslash"),
    (87, "F11"),
    (88, "F12"),
    (89, "IntlRo"),
    (96, "NumpadEnter"),
    (98, "NumpadDivide"),
    (102, "Home"),
    (103, "ArrowUp"),
    (104, "PageUp"),
    (105, "ArrowLeft"),
    (106, "ArrowRight"),
    (107, "End"),
    (108, "ArrowDown"),
    (109, "PageDown"),
    (110, "Insert"),
    (111, "Delete"),
    (117, "NumpadEqual"),
    (124, "IntlYen"),
    (183, "F13"),
    (184, "F14"),
    (185, "F15"),
    (186, "F16"),
    (187, "F17"),
    (188, "F18"),
    (189, "F19"),
    (190, "F20"),
    (191, "F21"),
    (192, "F22"),
    (193, "F23"),
    (194, "F24"),
];

/// GTK counts the keys as X11 does, which is eight more than the kernel.
const OFFSET: u32 = 8;

const NAMED: [(gdk::Key, KeyName); 14] = [
    (gdk::Key::Return, KeyName::Return),
    (gdk::Key::space, KeyName::Space),
    (gdk::Key::Tab, KeyName::Tab),
    (gdk::Key::Escape, KeyName::Escape),
    (gdk::Key::BackSpace, KeyName::Backspace),
    (gdk::Key::Delete, KeyName::Delete),
    (gdk::Key::Insert, KeyName::Insert),
    (gdk::Key::Home, KeyName::Home),
    (gdk::Key::End, KeyName::End),
    (gdk::Key::Page_Up, KeyName::PageUp),
    (gdk::Key::Page_Down, KeyName::PageDown),
    (gdk::Key::Left, KeyName::Left),
    (gdk::Key::Right, KeyName::Right),
    (gdk::Key::Up, KeyName::Up),
];

const FUNCTIONS: [gdk::Key; 12] = [
    gdk::Key::F1,
    gdk::Key::F2,
    gdk::Key::F3,
    gdk::Key::F4,
    gdk::Key::F5,
    gdk::Key::F6,
    gdk::Key::F7,
    gdk::Key::F8,
    gdk::Key::F9,
    gdk::Key::F10,
    gdk::Key::F11,
    gdk::Key::F12,
];

/// Signs that have a name of their own. A letter and a digit are their names.
const SIGNS: [(char, &str); 6] = [
    (',', "comma"),
    ('.', "period"),
    ('/', "slash"),
    ('-', "minus"),
    ('=', "equal"),
    ('+', "plus"),
];

/// The place of a key on the keyboard.
pub fn place(code: u32) -> Option<&'static str> {
    let place = code.checked_sub(OFFSET)?;
    let (_, name) = PLACES.iter().find(|(number, _)| *number == place)?;
    Some(name)
}

/// What a key types: in the layout that is on, and in the first Latin one of
/// the user, both without other keys and in lower case.
pub fn letters(key: gdk::Key, code: u32) -> Vec<char> {
    let lower = |key: gdk::Key| key.to_lower().to_unicode();
    let layouts = gdk::Display::default().and_then(|display| display.map_keycode(code));
    let latin = layouts
        .into_iter()
        .flatten()
        .filter(|(map, _)| map.level() == 0)
        .filter_map(|(_, key)| lower(key))
        .find(char::is_ascii_alphanumeric);
    let mut letters: Vec<char> = lower(key).into_iter().chain(latin).collect();
    letters.dedup();
    letters
}

/// The number that GTK and the X server have for the key at this place.
pub fn code(place: &str) -> Option<u32> {
    let (number, _) = PLACES.iter().find(|(_, name)| *name == place)?;
    Some(number + OFFSET)
}

/// What the key at this place types without another key.
fn typed(place: &str) -> Option<gdk::Key> {
    let keys = gdk::Display::default()?.map_keycode(code(place)?)?;
    // Without Num Lock the keys of the number pad move the cursor.
    let level = i32::from(place.starts_with("Numpad"));
    let mut keys = keys.into_iter().filter(|(map, _)| map.group() == 0);
    let first = keys.next()?.1;
    let wanted = keys.find(|(map, _)| map.level() == level);
    Some(wanted.map_or(first, |(_, key)| key))
}

/// The key and the modifiers as GTK has them.
pub fn accelerator(shortcut: &Shortcut) -> Option<(gdk::Key, gdk::ModifierType)> {
    let key = match shortcut.key {
        KeyName::Character(letter) => {
            let sign = SIGNS.iter().find(|(sign, _)| *sign == letter);
            match sign {
                Some((_, name)) => gdk::Key::from_name(*name)?,
                None => gdk::Key::from_name(letter.to_string())?,
            }
        }
        KeyName::Place(place) => typed(place)?,
        KeyName::Function(number) => *FUNCTIONS.get(usize::from(number).checked_sub(1)?)?,
        KeyName::Down => gdk::Key::Down,
        name => NAMED.iter().find(|(_, named)| *named == name)?.0,
    };
    Some((key, mask(&shortcut.modifiers)))
}

/// A combination of keys as the desktop writes it.
pub fn written(shortcut: &Shortcut) -> String {
    match accelerator(shortcut) {
        Some((key, held)) => gtk::accelerator_get_label(key, held).into(),
        // The keyboard has no such key. Its name is better than nothing.
        None => format!("{:?}", shortcut.key),
    }
}

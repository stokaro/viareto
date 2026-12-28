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

pub use viareto_ui_model::linux_keys::{code, place};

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

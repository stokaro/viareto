//! The places of the keys, and what the user's layout has there.
//!
//! macOS numbers the keys by their place, so a shortcut stays where it is when
//! the layout changes.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::MainThreadMarker;
use objc2_core_foundation::{CFData, CFRetained, CFString, CFType};
use viareto_ui_model::{KeyName, Modifier, Shortcut};

/// The numbers are those of `HIToolbox/Events.h`. On a keyboard with the ISO
/// form the keys left of 1 and left of Z have changed theirs, and so their
/// names here.
const PLACES: &[(u16, &str)] = &[
    (0x00, "KeyA"),
    (0x0b, "KeyB"),
    (0x08, "KeyC"),
    (0x02, "KeyD"),
    (0x0e, "KeyE"),
    (0x03, "KeyF"),
    (0x05, "KeyG"),
    (0x04, "KeyH"),
    (0x22, "KeyI"),
    (0x26, "KeyJ"),
    (0x28, "KeyK"),
    (0x25, "KeyL"),
    (0x2e, "KeyM"),
    (0x2d, "KeyN"),
    (0x1f, "KeyO"),
    (0x23, "KeyP"),
    (0x0c, "KeyQ"),
    (0x0f, "KeyR"),
    (0x01, "KeyS"),
    (0x11, "KeyT"),
    (0x20, "KeyU"),
    (0x09, "KeyV"),
    (0x0d, "KeyW"),
    (0x07, "KeyX"),
    (0x10, "KeyY"),
    (0x06, "KeyZ"),
    (0x1d, "Digit0"),
    (0x12, "Digit1"),
    (0x13, "Digit2"),
    (0x14, "Digit3"),
    (0x15, "Digit4"),
    (0x17, "Digit5"),
    (0x16, "Digit6"),
    (0x1a, "Digit7"),
    (0x1c, "Digit8"),
    (0x19, "Digit9"),
    (0x32, "Backquote"),
    (0x1b, "Minus"),
    (0x18, "Equal"),
    (0x21, "BracketLeft"),
    (0x1e, "BracketRight"),
    (0x2a, "Backslash"),
    (0x29, "Semicolon"),
    (0x27, "Quote"),
    (0x2b, "Comma"),
    (0x2f, "Period"),
    (0x2c, "Slash"),
    (0x0a, "IntlBackslash"),
    (0x5e, "IntlRo"),
    (0x5d, "IntlYen"),
    (0x31, "Space"),
    (0x52, "Numpad0"),
    (0x53, "Numpad1"),
    (0x54, "Numpad2"),
    (0x55, "Numpad3"),
    (0x56, "Numpad4"),
    (0x57, "Numpad5"),
    (0x58, "Numpad6"),
    (0x59, "Numpad7"),
    (0x5b, "Numpad8"),
    (0x5c, "Numpad9"),
    (0x45, "NumpadAdd"),
    (0x41, "NumpadDecimal"),
    (0x4b, "NumpadDivide"),
    (0x51, "NumpadEqual"),
    (0x43, "NumpadMultiply"),
    (0x4e, "NumpadSubtract"),
    (0x4c, "NumpadEnter"),
    (0x24, "Enter"),
    (0x30, "Tab"),
    (0x33, "Backspace"),
    (0x35, "Escape"),
    (0x75, "Delete"),
    (0x72, "Insert"),
    (0x73, "Home"),
    (0x77, "End"),
    (0x74, "PageUp"),
    (0x79, "PageDown"),
    (0x7b, "ArrowLeft"),
    (0x7c, "ArrowRight"),
    (0x7e, "ArrowUp"),
    (0x7d, "ArrowDown"),
    (0x7a, "F1"),
    (0x78, "F2"),
    (0x63, "F3"),
    (0x76, "F4"),
    (0x60, "F5"),
    (0x61, "F6"),
    (0x62, "F7"),
    (0x64, "F8"),
    (0x65, "F9"),
    (0x6d, "F10"),
    (0x67, "F11"),
    (0x6f, "F12"),
    (0x69, "F13"),
    (0x6b, "F14"),
    (0x71, "F15"),
    (0x6a, "F16"),
    (0x40, "F17"),
    (0x4f, "F18"),
    (0x50, "F19"),
    (0x5a, "F20"),
];

/// The key with this number.
pub fn key(code: u16) -> Option<KeyName> {
    let place = PLACES.iter().find(|(number, _)| *number == code)?;
    Some(KeyName::Place(place.1))
}

/// The number of a key that is known by its place.
pub fn code(key: KeyName) -> Option<u16> {
    let KeyName::Place(place) = key else {
        return None;
    };
    let mut places = PLACES.iter();
    places
        .find(|(_, name)| *name == place)
        .map(|(number, _)| *number)
}

/// Whether the system adds the Fn flag to this key by itself. It does not know
/// F20 as a function key.
pub fn has_fn(key: KeyName) -> bool {
    matches!(
        named(key),
        KeyName::Function(1..=19)
            | KeyName::Home
            | KeyName::End
            | KeyName::PageUp
            | KeyName::PageDown
            | KeyName::Left
            | KeyName::Right
            | KeyName::Up
            | KeyName::Down
            | KeyName::Delete
            | KeyName::Insert
    )
}

/// The other name of a key that is the same on every layout.
fn named(key: KeyName) -> KeyName {
    let KeyName::Place(place) = key else {
        return key;
    };
    match place {
        "Enter" => KeyName::Return,
        "Space" => KeyName::Space,
        "Tab" => KeyName::Tab,
        "Escape" => KeyName::Escape,
        "Backspace" => KeyName::Backspace,
        "Delete" => KeyName::Delete,
        "Insert" => KeyName::Insert,
        "Home" => KeyName::Home,
        "End" => KeyName::End,
        "PageUp" => KeyName::PageUp,
        "PageDown" => KeyName::PageDown,
        "ArrowLeft" => KeyName::Left,
        "ArrowRight" => KeyName::Right,
        "ArrowUp" => KeyName::Up,
        "ArrowDown" => KeyName::Down,
        _ => {
            let number = place.strip_prefix('F').and_then(|rest| rest.parse().ok());
            number.map_or(key, KeyName::Function)
        }
    }
}

/// A combination of keys the way macOS writes it.
pub fn written(shortcut: &Shortcut, mtm: MainThreadMarker) -> String {
    held(&shortcut.modifiers) + &name(shortcut.key, mtm)
}

/// The signs of the modifiers, in the order of the system.
pub fn held(modifiers: &[Modifier]) -> String {
    [
        (Modifier::Fn, "fn "),
        (Modifier::Control, "⌃"),
        (Modifier::Alt, "⌥"),
        (Modifier::Shift, "⇧"),
        (Modifier::Command, "⌘"),
    ]
    .into_iter()
    .filter(|(modifier, _)| modifiers.contains(modifier))
    .map(|(_, sign)| sign)
    .collect()
}

fn name(key: KeyName, mtm: MainThreadMarker) -> String {
    let sign = match named(key) {
        KeyName::Character(key) => return key.to_uppercase().collect(),
        KeyName::Function(number) => return format!("F{number}"),
        KeyName::Place("NumpadEnter") => "⌅",
        KeyName::Place(place) => {
            let typed = code(key)
                .and_then(|code| typed(code, mtm))
                .unwrap_or_else(|| place.trim_start_matches("Key").to_owned());
            return if place.starts_with("Numpad") {
                format!("Keypad {typed}")
            } else {
                typed.to_uppercase()
            };
        }
        KeyName::Return => "↩",
        KeyName::Space => "Space",
        KeyName::Tab => "⇥",
        KeyName::Escape => "⎋",
        KeyName::Backspace => "⌫",
        KeyName::Delete => "⌦",
        KeyName::Insert => "Ins",
        KeyName::Home => "↖",
        KeyName::End => "↘",
        KeyName::PageUp => "⇞",
        KeyName::PageDown => "⇟",
        KeyName::Left => "←",
        KeyName::Right => "→",
        KeyName::Up => "↑",
        KeyName::Down => "↓",
    };
    sign.to_owned()
}

/// "Information for key display", without the dead keys.
const DISPLAY: u16 = 3;
const NO_DEAD_KEYS: u32 = 1;

// SAFETY: the declarations are those of `HIToolbox/TextInputSources.h`,
// `HIToolbox/Events.h` and `CarbonCore/UnicodeUtilities.h`.
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    #[link_name = "kTISPropertyUnicodeKeyLayoutData"]
    static LAYOUT_DATA: &'static CFString;

    #[link_name = "TISCopyCurrentASCIICapableKeyboardLayoutInputSource"]
    fn copy_latin_layout() -> Option<NonNull<CFType>>;

    #[link_name = "TISGetInputSourceProperty"]
    fn property(source: &CFType, key: &CFString) -> *const c_void;

    #[link_name = "LMGetKbdType"]
    safe fn keyboard_type() -> u8;

    #[link_name = "UCKeyTranslate"]
    fn translate(
        layout: *const u8,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead_keys: &mut u32,
        room: std::ffi::c_ulong,
        length: &mut std::ffi::c_ulong,
        typed: *mut u16,
    ) -> i32;
}

/// What a key types in the user's Latin layout. Someone who writes in another
/// script has one as well, and the menus of the system name the keys by it.
fn typed(code: u16, _: MainThreadMarker) -> Option<String> {
    // SAFETY: the system allows this on the main thread, and gives an object
    // that the caller owns.
    let source = unsafe { copy_latin_layout().map(|source| CFRetained::from_raw(source)) }?;
    // SAFETY: the property is null or data that belongs to the source.
    let layout = unsafe {
        property(&source, LAYOUT_DATA)
            .cast::<CFData>()
            .as_ref()
            .filter(|data| !data.is_empty())
    }?;
    let mut typed = [0; 8];
    let mut length = 0;
    // SAFETY: the data is a keyboard layout, as the name of the property says,
    // and lives as long as the source. `typed` has the room that is stated.
    let status = unsafe {
        translate(
            layout.byte_ptr(),
            code,
            DISPLAY,
            0,
            keyboard_type().into(),
            NO_DEAD_KEYS,
            &mut 0,
            typed.len() as _,
            &mut length,
            typed.as_mut_ptr(),
        )
    };
    let typed = typed.get(..usize::try_from(length).ok()?)?;
    let typed = String::from_utf16(typed).ok()?;
    let is_visible = |typed: &String| {
        let mut characters = typed.chars();
        characters.next().is_some()
            && !typed
                .chars()
                .any(|one| one.is_control() || one.is_whitespace())
    };
    Some(typed).filter(|typed| status == 0 && is_visible(typed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_has_one_number_and_one_name() {
        for (number, name) in PLACES {
            assert_eq!(key(*number), Some(KeyName::Place(name)));
            assert_eq!(code(KeyName::Place(name)), Some(*number));
        }
        // The key for the volume.
        assert_eq!(key(0x48), None);
        assert_eq!(code(KeyName::Return), None);
        assert_eq!(code(KeyName::Place("F24")), None);
    }

    #[test]
    fn the_system_adds_fn_to_some_keys() {
        for (place, expected) in [
            ("F5", true),
            ("ArrowUp", true),
            ("Home", true),
            ("KeyF", false),
            ("Space", false),
            ("Backspace", false),
            ("F20", false),
        ] {
            assert_eq!(has_fn(KeyName::Place(place)), expected, "{place}");
        }
    }

    /// The event is made and sent nowhere.
    #[cfg(feature = "probe")]
    #[test]
    fn the_system_agrees_about_fn() {
        use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID};

        // It knows nothing about the keys that somebody holds now.
        let source = CGEventSource::new(CGEventSourceStateID::Private);
        for (number, place) in PLACES {
            let event = CGEvent::new_keyboard_event(source.as_deref(), *number, true);
            let flags = CGEvent::flags(event.as_deref());
            assert_eq!(
                has_fn(KeyName::Place(place)),
                flags.contains(CGEventFlags::MaskSecondaryFn),
                "{place}"
            );
        }
    }
}

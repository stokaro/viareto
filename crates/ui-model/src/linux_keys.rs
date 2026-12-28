//! The same physical shortcut must name the same key in the two Linux shells.
//! This is a fixed table. Each toolkit looks up the current layout itself.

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

/// The two shells use X11 scan codes, which is eight more than the kernel.
const OFFSET: u32 = 8;

/// The place of a key on the keyboard.
pub fn place(code: u32) -> Option<&'static str> {
    let place = code.checked_sub(OFFSET)?;
    let (_, name) = PLACES.iter().find(|(number, _)| *number == place)?;
    Some(name)
}

/// The X11 scan code for this place.
pub fn code(place: &str) -> Option<u32> {
    let (number, _) = PLACES.iter().find(|(_, name)| *name == place)?;
    Some(number + OFFSET)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_position_has_its_own_code() {
        for (number, name) in PLACES {
            assert_eq!(place(number + OFFSET), Some(name));
            assert_eq!(code(name), Some(number + OFFSET));
        }
        assert_eq!(place(0), None);
        assert_eq!(place(38), Some("KeyA"));
        assert_eq!(code("KeyO"), Some(32));
        assert_eq!(code(""), None);
    }
}

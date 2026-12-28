//! Both Linux shells store the place of the key, even if the user
//! changes keyboard layout after recording a shortcut.

use serde_json::Value;
use viareto_ui_model::{KeyName, Modifier, Shortcut, linux_keys};

pub(crate) fn held(values: &Value) -> Vec<Modifier> {
    let mut keys = Vec::new();
    for (name, key) in [
        ("ctrl", Modifier::Control),
        ("alt", Modifier::Alt),
        ("shift", Modifier::Shift),
        ("meta", Modifier::Command),
    ] {
        if values[name] == true {
            keys.push(key);
        }
    }
    keys
}

pub(crate) fn recorded(value: &Value) -> Option<Shortcut> {
    let code = u32::try_from(value["scan"].as_u64()?).ok()?;
    Some(Shortcut::new(
        &held(value),
        KeyName::Place(linux_keys::place(code)?),
    ))
}

/// Input for QKeySequence, which displays the desktop's localized spelling.
pub(crate) fn sequence(shortcut: &Shortcut) -> String {
    let mut text = String::new();
    for modifier in &shortcut.modifiers {
        text.push_str(match modifier {
            Modifier::Control => "Ctrl+",
            Modifier::Shift => "Shift+",
            Modifier::Alt => "Alt+",
            Modifier::Command => "Meta+",
            Modifier::Fn => "",
        });
    }
    match shortcut.key {
        KeyName::Place(key) => text.push_str(portable(key)),
        KeyName::Character(letter) => text.extend(letter.to_uppercase()),
        KeyName::Function(number) => text.push_str(&format!("F{number}")),
        other => text.push_str(portable(&format!("{other:?}"))),
    }
    text
}

fn portable(key: &str) -> &str {
    match key {
        "Backquote" => "`",
        "Backslash" | "IntlBackslash" => "\\",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Comma" => ",",
        "Equal" => "=",
        "Minus" => "-",
        "Period" => ".",
        "Quote" => "'",
        "Semicolon" => ";",
        "Slash" => "/",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "Escape" => "Esc",
        "Enter" => "Return",
        "PageUp" => "PgUp",
        "PageDown" => "PgDown",
        "Delete" => "Del",
        "Insert" => "Ins",
        other => other
            .strip_prefix("Key")
            .or_else(|| other.strip_prefix("Digit"))
            .unwrap_or(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_key_keeps_its_place_and_the_modifiers() {
        let shortcut = recorded(&json!({"scan": 32, "ctrl": true, "alt": true})).unwrap();
        assert_eq!(shortcut.key, KeyName::Place("KeyO"));
        assert_eq!(sequence(&shortcut), "Ctrl+Alt+O");
        assert!(recorded(&json!({"scan": 0})).is_none());
        assert!(recorded(&json!({"scan": 4294967328_u64})).is_none());
    }
}

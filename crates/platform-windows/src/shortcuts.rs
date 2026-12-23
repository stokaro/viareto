//! The shortcuts that work in every app.

use viareto_ui_model::{Key, Listened, Shortcut, Signal, Taken};
use windows_core::Result;

use crate::native::hot_keys::{self, HotKey};
use crate::shell::{report, with};
use crate::{keys, tray};

struct Entry {
    number: i32,
    key: Key,
    shortcut: Shortcut,
    result: std::result::Result<HotKey, Taken>,
}

#[derive(Default)]
pub struct Shortcuts {
    wanted: Vec<(Key, Shortcut)>,
    entries: Vec<Entry>,
    /// The window that hears of a press.
    ear: Option<u64>,
    last: i32,
    /// While the user records keys, they have to reach the window.
    is_paused: bool,
}

pub fn listen(wanted: Vec<(Key, Shortcut)>) {
    let is_paused = with(|state| {
        state.shortcuts.wanted = wanted;
        state.shortcuts.is_paused
    });
    if !is_paused {
        update();
    }
}

/// Nothing of Viareto answers to its shortcuts from now on.
pub fn pause() {
    let entries = with(|state| {
        state.shortcuts.is_paused = true;
        std::mem::take(&mut state.shortcuts.entries)
    });
    drop(entries);
}

pub fn resume() {
    if with(|state| std::mem::take(&mut state.shortcuts.is_paused)) {
        update();
    }
}

fn ear() -> Result<u64> {
    if let Some(ear) = with(|state| state.shortcuts.ear) {
        return Ok(ear);
    }
    let ear = hot_keys::listen(pressed)?;
    with(|state| state.shortcuts.ear = Some(ear));
    Ok(ear)
}

/// Asks for what is wanted and tells the application what came of it.
fn update() {
    let (wanted, mut entries) = with(|state| {
        let shortcuts = &mut state.shortcuts;
        let entries = std::mem::take(&mut shortcuts.entries);
        (shortcuts.wanted.clone(), entries)
    });
    // The old ones go first, because two commands may have changed their keys
    // with each other.
    entries.retain(|entry| {
        let is_it =
            |(key, shortcut): &(Key, Shortcut)| *key == entry.key && *shortcut == entry.shortcut;
        entry.result.is_ok() && wanted.iter().any(is_it)
    });
    for (key, shortcut) in wanted {
        if entries.iter().any(|entry| entry.key == key) {
            continue;
        }
        let number = with(|state| {
            state.shortcuts.last = state.shortcuts.last % hot_keys::LAST + 1;
            state.shortcuts.last
        });
        entries.push(Entry {
            number,
            result: take(&shortcut, number),
            key,
            shortcut,
        });
    }
    let listened = entries.iter().map(|entry| Listened {
        key: entry.key.clone(),
        shortcut: entry.shortcut.clone(),
        result: entry.result.as_ref().map(|_| ()).map_err(Clone::clone),
    });
    let listened = listened.collect();
    with(|state| state.shortcuts.entries = entries);
    report(Signal::Listening(listened));
}

fn take(shortcut: &Shortcut, number: i32) -> std::result::Result<HotKey, Taken> {
    let Some(key) = keys::number(shortcut.key) else {
        let why = "the keyboard does not have this key";
        return Err(Taken::Otherwise(why.into()));
    };
    match ear().and_then(|ear| hot_keys::take(ear, number, &shortcut.modifiers, key)) {
        Ok(Some(taken)) => Ok(taken),
        // Windows does not say whether a program has them or itself.
        Ok(None) => Err(Taken::ByApp),
        Err(error) => Err(Taken::Otherwise(error.message())),
    }
}

fn pressed(number: i32) {
    let key = with(|state| {
        let mut entries = state.shortcuts.entries.iter();
        let entry = entries.find(|entry| entry.number == number)?;
        Some(entry.key.clone())
    });
    if let Some(key) = key {
        let closed_menu = tray::close_menu();
        report(Signal::Shortcut { key, closed_menu });
    }
}

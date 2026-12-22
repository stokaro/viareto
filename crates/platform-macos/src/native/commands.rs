//! The main menu. macOS does not show it, because Viareto has no place in the
//! Dock, but the shortcuts of a window come from it: without it, Command+V
//! would not paste into a text field.
//!
//! The titles are never on the screen.

use objc2::rc::Retained;
use objc2::runtime::Sel;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use viareto_ui_model::{Entry, KeyName, Surface};

use super::events::Delegate;
use super::{menu, text};

/// The shortcuts that every Mac app has. The entries of the menu bar item
/// with these keys work while a window of Viareto is in front.
const STANDARD: [char; 2] = [',', 'q'];

pub fn install(mtm: MainThreadMarker) {
    let main = NSMenu::new(mtm);
    add(&main, "Viareto", &[], mtm);
    // SAFETY of the selectors: they are the standard actions of AppKit, and
    // one of the delegate of our windows. AppKit finds the receiver on its
    // own.
    let edit: [(&str, Sel, &str); 8] = [
        ("Undo", sel!(undo:), "z"),
        ("Redo", sel!(redo:), "Z"),
        ("Cut", sel!(cut:), "x"),
        ("Copy", sel!(copy:), "c"),
        ("Paste", sel!(paste:), "v"),
        ("Delete", sel!(delete:), ""),
        ("Select All", sel!(selectAll:), "a"),
        ("Find", sel!(beginSearch:), "f"),
    ];
    add(&main, "Edit", &edit, mtm);
    let window: [(&str, Sel, &str); 2] = [
        ("Minimize", sel!(performMiniaturize:), "m"),
        ("Close", sel!(performClose:), "w"),
    ];
    add(&main, "Window", &window, mtm);
    NSApplication::sharedApplication(mtm).setMainMenu(Some(&main));
}

fn add(main: &NSMenu, title: &str, entries: &[(&str, Sel, &str)], mtm: MainThreadMarker) {
    let menu = NSMenu::initWithTitle(mtm.alloc(), &text(title));
    for (title, action, key) in entries {
        // SAFETY: a standard action of AppKit without a fixed receiver.
        let item: Retained<NSMenuItem> = unsafe {
            NSMenuItem::initWithTitle_action_keyEquivalent(
                mtm.alloc(),
                &text(title),
                Some(*action),
                &text(key),
            )
        };
        menu.addItem(&item);
    }
    let holder = NSMenuItem::new(mtm);
    holder.setTitle(&text(title));
    holder.setSubmenu(Some(&menu));
    main.addItem(&holder);
}

/// Takes the standard shortcuts from the entries of the menu bar item.
pub fn follow(entries: &[Entry], delegate: &Delegate, mtm: MainThreadMarker) {
    let menu = NSApplication::sharedApplication(mtm)
        .mainMenu()
        .and_then(|main| main.itemAtIndex(0))
        .and_then(|item| item.submenu());
    let Some(menu) = menu else { return };
    menu.removeAllItems();
    menu.setAutoenablesItems(false);
    let standard: Vec<Entry> = entries
        .iter()
        .filter(|entry| {
            match entry {
            Entry::Command(command) => command.shortcut.as_ref().is_some_and(|shortcut| {
                matches!(shortcut.key, KeyName::Character(key) if STANDARD.contains(&key))
            }),
            _ => false,
        }
        })
        .cloned()
        .collect();
    menu::fill(&menu, &standard, Surface::TrayMenu, delegate, mtm);
}

/// The shortcuts of the main menu, for the tests.
#[cfg(feature = "probe")]
pub fn shortcuts(mtm: MainThreadMarker) -> Vec<(String, String)> {
    let Some(main) = NSApplication::sharedApplication(mtm).mainMenu() else {
        return Vec::new();
    };
    main.itemArray()
        .iter()
        .filter_map(|item| item.submenu())
        .flat_map(|menu| menu.itemArray().to_vec())
        .filter(|item| {
            item.keyEquivalentModifierMask()
                .contains(objc2_app_kit::NSEventModifierFlags::Command)
        })
        .map(|item| (item.keyEquivalent().to_string(), item.title().to_string()))
        .filter(|(key, _)| !key.is_empty())
        .collect()
}

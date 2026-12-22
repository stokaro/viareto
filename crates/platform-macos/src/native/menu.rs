//! The item in the menu bar, its menu, the context menus of the picker, and
//! the alert in front of the menu.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSAlert, NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEventModifierFlags,
    NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSMenu, NSMenuItem, NSStatusBar,
    NSStatusItem, NSUserInterfaceItemIdentification as _, NSVariableStatusItemLength,
};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};
use viareto_ui_model::{
    Alert, Command, Content, Dialog, Entry, Frame, KeyName, Modifier, Surface, Tone,
};

use super::events::Delegate;
use super::{
    alert, commands, flags, held, images, is_hidden, modifiers, on_main, press, text, with,
};

pub struct Tray {
    pub frame: Frame,
    /// `None` when the user hides the icon.
    item: Option<Retained<NSStatusItem>>,
    pub menu: Retained<NSMenu>,
    /// The alert that is open.
    alert: Option<Retained<NSAlert>>,
}

/// What an entry of a menu belongs to is in its `tag`, above the modifiers:
/// the position of the surface in the list of all.
const SURFACE: u32 = 32;

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    let Content::Tray(tray) = &frame.content else {
        return;
    };
    let Some(delegate) = with(|state| state.delegate.clone()) else {
        return;
    };
    let old = with(|state| state.tray.take());
    let (item, menu, alert) = match old {
        Some(old) => (old.item, old.menu, old.alert),
        None => {
            let menu = NSMenu::new(mtm);
            menu.setAutoenablesItems(false);
            menu.setDelegate(Some(delegate.as_menu_delegate()));
            (None, menu, None)
        }
    };
    menu.removeAllItems();
    fill(&menu, &tray.entries, Surface::TrayMenu, &delegate, mtm);
    commands::follow(&tray.entries, &delegate, mtm);

    let item = if tray.visible && !is_hidden() {
        let item = item.unwrap_or_else(|| {
            let item =
                NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
            item.setMenu(Some(&menu));
            item
        });
        if let Some(button) = item.button(mtm) {
            button.setImage(images::bar(&tray.icon).as_deref());
            button.setToolTip(Some(&text(&tray.label)));
            objc2_app_kit::NSAccessibility::setAccessibilityLabel(
                &**button,
                Some(&text(&tray.label)),
            );
        }
        Some(item)
    } else {
        if let Some(item) = item {
            NSStatusBar::systemStatusBar().removeStatusItem(&item);
        }
        None
    };

    let wanted = match &frame.dialog {
        Some(Dialog::Alert(wanted)) => Some(wanted.clone()),
        _ => None,
    };
    let mut opens = None;
    let alert = match (wanted, alert) {
        (Some(wanted), Some(open)) => {
            open.setInformativeText(&text(&wanted.text));
            open.layout();
            Some(open)
        }
        (Some(wanted), None) => {
            let alert = alert::describe(&wanted, mtm);
            opens = Some(wanted);
            Some(alert)
        }
        (None, Some(_)) => {
            NSApplication::sharedApplication(mtm).abortModal();
            None
        }
        (None, None) => None,
    };
    with(|state| {
        state.tray = Some(Tray {
            frame,
            item,
            menu,
            alert,
        });
    });
    if let Some(wanted) = opens.filter(|_| !is_hidden()) {
        // The alert runs its own loop, so it starts after this frame.
        on_main(move |mtm| run_alert(&wanted, mtm));
    }
}

pub fn hide(_: MainThreadMarker) {
    let item = with(|state| state.tray.take()).and_then(|tray| tray.item);
    if let Some(item) = item {
        NSStatusBar::systemStatusBar().removeStatusItem(&item);
    }
}

fn run_alert(wanted: &Alert, mtm: MainThreadMarker) {
    let alert = with(|state| state.tray.as_ref().and_then(|tray| tray.alert.clone()));
    let Some(alert) = alert else { return };
    // An alert behind the windows of another app would go unnoticed.
    #[expect(deprecated, reason = "its replacement needs macOS 14")]
    NSApplication::sharedApplication(mtm).activateIgnoringOtherApps(true);
    let answer = alert.runModal();
    with(|state| {
        if let Some(tray) = &mut state.tray {
            tray.alert = None;
        }
    });
    if let Some(key) = alert::pressed(wanted, answer) {
        press(Surface::TrayMenu, key.as_str(), Vec::new());
    }
}

/// Adds the entries to a menu.
pub fn fill(
    menu: &NSMenu,
    entries: &[Entry],
    surface: Surface,
    delegate: &Delegate,
    mtm: MainThreadMarker,
) {
    for entry in entries {
        match entry {
            Entry::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
            Entry::Heading(title) => menu.addItem(&heading(title, mtm)),
            Entry::Submenu(description) => {
                let item = NSMenuItem::new(mtm);
                item.setTitle(&text(&description.label));
                item.setEnabled(description.enabled);
                if let Some(icon) = &description.icon {
                    item.setImage(images::image(icon, images::MENU).as_deref());
                }
                let submenu = NSMenu::new(mtm);
                submenu.setAutoenablesItems(false);
                fill(&submenu, &description.entries, surface, delegate, mtm);
                item.setSubmenu(Some(&submenu));
                menu.addItem(&item);
            }
            Entry::Command(command) => {
                menu.addItem(&item(command, None, surface, delegate, mtm));
                if let Some(other) = &command.alternate {
                    let other = Some((other.modifier, other.label.as_str()));
                    menu.addItem(&item(command, other, surface, delegate, mtm));
                }
            }
        }
    }
}

/// Before macOS 14 a heading is an entry that cannot be chosen.
pub fn heading(title: &str, mtm: MainThreadMarker) -> Retained<NSMenuItem> {
    if objc2::available!(macos = 14.0) {
        return NSMenuItem::sectionHeaderWithTitle(&text(title), mtm);
    }
    let item = NSMenuItem::new(mtm);
    item.setTitle(&text(title));
    item.setEnabled(false);
    item
}

/// An entry, or its other meaning while a key is held. AppKit swaps the two
/// when they follow each other and differ in the modifiers only.
fn item(
    command: &Command,
    alternate: Option<(Modifier, &str)>,
    surface: Surface,
    delegate: &Delegate,
    mtm: MainThreadMarker,
) -> Retained<NSMenuItem> {
    let item = NSMenuItem::new(mtm);
    let label = alternate.map_or(command.label.as_str(), |(_, label)| label);
    item.setTitle(&text(label));
    if command.tone != Tone::Plain {
        item.setAttributedTitle(Some(&colored(label, command.tone)));
    }
    item.setIdentifier(Some(&text(command.key.as_str())));
    item.setEnabled(command.enabled);
    if let Some(icon) = &command.icon {
        let image = if command.checked.is_some() {
            images::choice(icon, command.badge.as_ref())
        } else {
            images::image(icon, images::MENU)
        };
        item.setImage(image.as_deref());
    }
    let mut mask = NSEventModifierFlags::empty();
    if let Some(shortcut) = &command.shortcut
        && let Some(key) = equivalent(shortcut.key)
    {
        item.setKeyEquivalent(&key);
        mask = flags(&shortcut.modifiers);
    }
    if let Some((modifier, _)) = alternate {
        mask |= flags(&[modifier]);
        item.setAlternate(true);
    } else if let Some(checked) = command.checked {
        item.setState(if checked {
            NSControlStateValueOn
        } else {
            NSControlStateValueOff
        });
    }
    item.setKeyEquivalentModifierMask(mask);
    let held = alternate.map_or(NSEventModifierFlags::empty(), |(modifier, _)| {
        flags(&[modifier])
    });
    let of = Surface::ALL
        .iter()
        .position(|other| *other == surface)
        .unwrap_or_default();
    item.setTag((held.0 | of << SURFACE).cast_signed());
    // SAFETY: the delegate lives as long as the program and has the method.
    unsafe {
        item.setTarget(Some(delegate));
        item.setAction(Some(sel!(chooseEntry:)));
    }
    item
}

/// The key of a shortcut the way a menu wants it.
pub fn equivalent(key: KeyName) -> Option<Retained<NSString>> {
    let character = match key {
        KeyName::Character(character) => character,
        KeyName::Return => '\r',
        KeyName::Space => ' ',
        KeyName::Tab => '\t',
        KeyName::Escape => '\u{1b}',
        KeyName::Backspace => '\u{8}',
        KeyName::Delete => '\u{7f}',
        KeyName::Up => '\u{f700}',
        KeyName::Down => '\u{f701}',
        KeyName::Left => '\u{f702}',
        KeyName::Right => '\u{f703}',
        KeyName::Home => '\u{f729}',
        KeyName::End => '\u{f72b}',
        KeyName::PageUp => '\u{f72c}',
        KeyName::PageDown => '\u{f72d}',
        // The function keys follow each other from F1.
        KeyName::Function(number @ 1..=35) => char::from_u32(0xf703 + u32::from(number))?,
        KeyName::Function(_) | KeyName::Insert => return None,
    };
    Some(text(&character.to_string()))
}

fn colored(label: &str, tone: Tone) -> Retained<NSAttributedString> {
    let font = NSFont::menuFontOfSize(0.0);
    let color = images::color(tone);
    // SAFETY: both names are constants of the system, and each value has the
    // type that its name asks for.
    unsafe {
        let attributes = NSDictionary::from_slices(
            &[NSFontAttributeName, NSForegroundColorAttributeName],
            &[
                &*font as &objc2::runtime::AnyObject,
                &*color as &objc2::runtime::AnyObject,
            ],
        );
        NSAttributedString::new_with_attributes(&text(label), &attributes)
    }
}

/// The user chose an entry.
pub fn chosen(item: &NSMenuItem) {
    let Some(key) = item.identifier() else { return };
    let tag = item.tag().cast_unsigned();
    let Some(&surface) = Surface::ALL.get(tag >> SURFACE) else {
        return;
    };
    // The modifiers of the shortcut itself say nothing about the choice.
    let own = item.keyEquivalentModifierMask();
    let mut held: Vec<Modifier> = held()
        .into_iter()
        .filter(|modifier| !own.contains(flags(&[*modifier])))
        .collect();
    held.extend(modifiers(NSEventModifierFlags(tag & ((1 << SURFACE) - 1))));
    press(surface, &key.to_string(), held);
}

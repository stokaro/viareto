//! The item in the menu bar, its menu, the context menus of the picker, and
//! the alert in front of the menu.

use std::ptr::{NonNull, null_mut};
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, sel};
use objc2_app_kit::{
    NSAlert, NSApplication, NSControlStateValueOff, NSControlStateValueOn, NSEvent, NSEventMask,
    NSEventModifierFlags, NSFont, NSFontAttributeName, NSForegroundColorAttributeName, NSMenu,
    NSMenuItem, NSStatusBar, NSStatusItem, NSUserInterfaceItemIdentification as _,
    NSVariableStatusItemLength,
};
use objc2_core_foundation::{CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes};
use objc2_foundation::{NSAttributedString, NSDictionary, NSString};
use viareto_ui_model::{
    Action, Alert, Command, Content, Dialog, Entry, Frame, Key, KeyName, Modifier, Serial, Signal,
    Surface, Tone,
};

use super::events::Delegate;
use super::{
    alert, commands, flags, held, hot_keys, images, is_hidden, modifiers, on_main, press, report,
    text, with,
};

pub struct Tray {
    pub frame: Frame,
    /// `None` when the user hides the icon.
    item: Option<Retained<NSStatusItem>>,
    pub menu: Retained<NSMenu>,
    /// AppKit is tracking this menu. Its items must stay in place until the
    /// click, including a click away from the menu, has finished.
    tracking: Option<Tracking>,
    next: Option<Frame>,
    /// The alert that is open.
    alert: Option<Retained<NSAlert>>,
}

/// A terminal can keep focus throughout a visit to the status menu. If
/// AppKit delivers a click to it without ending tracking, there is no app
/// switch to tell us to dismiss. Listen only for presses during this visit.
#[derive(Default)]
struct Tracking {
    visit: Rc<()>,
    outside: Option<Retained<AnyObject>>,
    button: Option<Retained<AnyObject>>,
}

impl Tracking {
    /// AppKit can deliver a global event asynchronously. A callback from
    /// an earlier opening must never cancel a newly opened menu.
    fn click(&self) -> impl Fn() -> bool + use<> {
        let visit = Rc::downgrade(&self.visit);
        move || visit.strong_count() != 0 && dismiss()
    }

    fn start(mtm: MainThreadMarker) -> Self {
        let mut tracking = Self::default();
        if is_hidden() {
            return tracking;
        }
        let presses =
            NSEventMask::LeftMouseDown | NSEventMask::RightMouseDown | NSEventMask::OtherMouseDown;
        let close = tracking.click();
        let outside = RcBlock::new(move |_: NonNull<NSEvent>| {
            close();
        });
        tracking.outside =
            NSEvent::addGlobalMonitorForEventsMatchingMask_handler(presses, &outside);

        // A click sent to our own status button is local. Consume only
        // that second press so it cannot reopen the menu we just closed.
        if let Some(number) = status_button(mtm)
            .and_then(|button| button.window())
            .map(|window| window.windowNumber())
            .filter(|number| *number > 0)
        {
            let close = tracking.click();
            let button = RcBlock::new(move |event: NonNull<NSEvent>| {
                // SAFETY: AppKit supplies a live event on the main thread.
                let press = unsafe { event.as_ref() };
                if press.windowNumber() == number && close() {
                    null_mut()
                } else {
                    event.as_ptr()
                }
            });
            // SAFETY: the handler returns the original event or null.
            tracking.button =
                unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(presses, &button) };
        }
        tracking
    }
}

impl Drop for Tracking {
    fn drop(&mut self) {
        for token in self.outside.iter().chain(&self.button) {
            // SAFETY: each token came from NSEvent and is removed once.
            unsafe { NSEvent::removeMonitor(token) };
        }
    }
}

impl Tray {
    /// AppKit can dispatch the choice just after menuDidClose. A pending
    /// refresh may describe a different recent link or a disabled command.
    /// Only carry a click forward if the very same command is still usable.
    pub(super) fn serial_for(&self, action: &Action) -> Option<Serial> {
        let Some(next) = &self.next else {
            return Some(self.frame.serial);
        };
        let Action::Used(key, _) = action else {
            return None;
        };
        let command = enabled_command(&self.frame, key)?;
        (enabled_command(next, key)? == command).then_some(next.serial)
    }
}

fn enabled_command<'a>(frame: &'a Frame, key: &Key) -> Option<&'a Command> {
    fn find<'a>(entries: &'a [Entry], key: &Key) -> Option<&'a Command> {
        entries.iter().find_map(|entry| match entry {
            Entry::Command(command) if command.enabled && &command.key == key => Some(command),
            Entry::Submenu(menu) if menu.enabled => find(&menu.entries, key),
            _ => None,
        })
    }

    match &frame.content {
        Content::Tray(tray) if frame.dialog.is_none() => find(&tray.entries, key),
        _ => None,
    }
}

/// What an entry of a menu belongs to is in its `tag`, above the modifiers:
/// the position of the surface in the list of all.
const SURFACE: u32 = 32;

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    // Browser discovery and queued links can finish in AppKit's nested
    // tracking loop. Never tear down the menu it is still tracking.
    let Some(frame) = with(|state| {
        if let Some(tray) = state.tray.as_mut().filter(|tray| tray.tracking.is_some()) {
            tray.next = Some(frame);
            None
        } else {
            Some(frame)
        }
    }) else {
        return;
    };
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
            button.setImage(images::bar(&tray.icon, tray.is_marked).as_deref());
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
            tracking: None,
            next: None,
            alert,
        });
    });
    if let Some(wanted) = opens.filter(|_| !is_hidden()) {
        // The alert runs its own loop, so it starts after this frame.
        on_main(move |mtm| run_alert(&wanted, mtm));
    }
}

pub fn status_button(mtm: MainThreadMarker) -> Option<Retained<objc2_app_kit::NSStatusBarButton>> {
    let item = with(|state| state.tray.as_ref()?.item.clone())?;
    item.button(mtm)
}

#[cfg(feature = "probe")]
pub fn tracking() -> bool {
    with(|state| {
        state
            .tray
            .as_ref()
            .is_some_and(|tray| tray.tracking.is_some())
    })
}

/// Opens the menu as a click on its icon does, or at the pointer when the user
/// hides the icon.
pub fn open(mtm: MainThreadMarker) {
    if dismiss() || is_hidden() {
        return;
    }
    let tray = with(|state| {
        let tray = state.tray.as_ref()?;
        Some((tray.item.clone(), tray.menu.clone()))
    });
    let Some((item, menu)) = tray else { return };
    match item.and_then(|item| item.button(mtm)) {
        // SAFETY: no sender is passed.
        Some(button) => unsafe { button.performClick(None) },
        None => {
            menu.popUpMenuPositioningItem_atLocation_inView(None, NSEvent::mouseLocation(), None);
        }
    }
}

#[cfg(feature = "probe")]
pub fn outside_click() -> impl Fn() -> bool {
    let hidden = is_hidden();
    let close = with(|state| {
        let tracking = state.tray.as_ref()?.tracking.as_ref()?;
        (hidden || tracking.outside.is_some()).then(|| tracking.click())
    });
    move || close.as_ref().is_some_and(|close| close())
}

/// End tracking without selecting a command or sending a keystroke.
pub fn dismiss() -> bool {
    let menu = with(|state| {
        let tray = state.tray.as_ref()?;
        tray.tracking.as_ref().map(|_| tray.menu.clone())
    });
    if let Some(menu) = menu {
        menu.cancelTrackingWithoutAnimation();
        return true;
    }
    false
}

/// How often an open menu looks for a shortcut.
const LOOK: f64 = 0.05;

/// The menu is about to open. Until it closes, macOS keeps the shortcuts that
/// are pressed, so they are taken from there.
pub fn opened(mtm: MainThreadMarker) {
    let tracking = Tracking::start(mtm);
    let old = with(|state| state.tray.as_mut()?.tracking.replace(tracking));
    drop(old);
    if !hot_keys::listening() {
        return;
    }
    let look = RcBlock::new(move |_: *mut CFRunLoopTimer| take_shortcuts(mtm));
    // SAFETY: the block takes what the timer passes and does not use it. The
    // timer belongs to this thread, and so does the block.
    let timer = unsafe { CFRunLoopTimer::with_handler(None, 0.0, LOOK, 0, 0, Some(&look)) };
    if let (Some(main), Some(timer)) = (CFRunLoop::main(), &timer) {
        // SAFETY: a constant of the system.
        main.add_timer(Some(timer), unsafe { kCFRunLoopCommonModes });
    }
    let old = with(|state| std::mem::replace(&mut state.menu_looks, timer));
    if let Some(old) = old {
        old.invalidate();
    }
}

pub fn closed(mtm: MainThreadMarker) {
    let (tracking, pending) = with(|state| {
        let Some(tray) = &mut state.tray else {
            return (None, false);
        };
        (tray.tracking.take(), tray.next.is_some())
    });
    drop(tracking);
    if let Some(timer) = with(|state| state.menu_looks.take()) {
        timer.invalidate();
        // One that was pressed a moment ago must not open the menu again.
        take_shortcuts(mtm);
    }
    if pending {
        // Leave the delegate callback first. If a newer frame arrived in
        // between, or the menu reopened, it takes precedence.
        on_main(|mtm| {
            let frame = with(|state| {
                let tray = state.tray.as_mut().filter(|tray| tray.tracking.is_none())?;
                tray.next.take()
            });
            if let Some(frame) = frame {
                show(frame, mtm);
            }
        });
    }
}

fn take_shortcuts(mtm: MainThreadMarker) {
    let keys = hot_keys::waiting(mtm);
    if keys.is_empty() {
        return;
    }
    dismiss();
    for key in keys {
        report(Signal::Shortcut {
            key,
            closed_menu: true,
        });
    }
}

pub fn hide(_: MainThreadMarker) {
    dismiss();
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

/// AppKit normally hides menu images on macOS 27. The user identifies
/// browsers and profiles by their images and badges, even in a checked menu.
pub(super) fn show_icon(item: &NSMenuItem) {
    if objc2::available!(macos = 27.0) {
        // SAFETY: macOS 27 adds the NSInteger property preferredImageVisibility.
        // NSMenuItemImageVisibilityVisible is 1. objc2-app-kit 0.3 predates it.
        let () = unsafe { objc2::msg_send![item, setPreferredImageVisibility: 1_isize] };
    }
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
        if command.checked.is_some() || matches!(icon, viareto_ui_model::Icon::App { .. }) {
            show_icon(&item);
        }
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
        KeyName::Function(_) | KeyName::Insert | KeyName::Place(_) => return None,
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

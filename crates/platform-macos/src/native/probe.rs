//! Drives the shell for its tests: nothing appears on the screen, and the
//! keyboard of the user stays where it is. The panel is a real one, beside
//! every display, and gets real events of AppKit.

use std::path::Path;
use std::time::{Duration, Instant};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization as _, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSBitmapImageFileType, NSEvent, NSEventType, NSImageView, NSMenu, NSMenuItem, NSScreen, NSView,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSDictionary, NSPoint, NSRunLoop, NSSize};
use viareto_ui_model::{Icon, Modifier, Signal};

use super::{flags, images, menu, text, with};

/// The shell without a screen. It stays on the main thread.
#[derive(Debug)]
pub struct Probe {
    mtm: MainThreadMarker,
}

impl Probe {
    /// `None` away from the main thread, or without a window session.
    pub fn start(report: impl Fn(Signal) + 'static) -> Option<Probe> {
        let mtm = MainThreadMarker::new()?;
        with(|state| state.hidden = true);
        super::start(report, mtm);
        NSScreen::mainScreen(mtm)?;
        Some(Probe { mtm })
    }

    /// Lets AppKit work for a while.
    pub fn wait(&self, duration: Duration) {
        let until = NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64());
        let end = Instant::now() + duration;
        while Instant::now() < end {
            // SAFETY: the mode is a constant of the system.
            unsafe { NSRunLoop::currentRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &until) };
        }
    }

    /// Whether the picker is open.
    pub fn is_open(&self) -> bool {
        with(|state| {
            state
                .picker
                .as_ref()
                .is_some_and(|panel| panel.frame.is_some() && panel.window.isVisible())
        })
    }

    /// Presses a key in the picker. `code` is the place of the key, `typed`
    /// what the keyboard layout makes of it.
    pub fn key(&self, code: u16, typed: &str, held: &[Modifier], repeats: bool) {
        self.send(NSEventType::KeyDown, code, typed, held, repeats);
    }

    /// Presses or releases modifier keys in the picker.
    pub fn hold(&self, held: &[Modifier]) {
        self.send(NSEventType::FlagsChanged, 0, "", held, false);
    }

    fn send(&self, kind: NSEventType, code: u16, typed: &str, held: &[Modifier], repeats: bool) {
        let Some(window) = with(|state| state.picker.as_ref().map(|panel| panel.window.clone()))
        else {
            return;
        };
        let typed = text(typed);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::new(0.0, 0.0),
            flags(held),
            0.0,
            window.windowNumber(),
            None,
            &typed,
            &typed,
            repeats,
            code,
        );
        if let Some(event) = event {
            window.sendEvent(&event);
        }
    }

    /// Clicks the entry with this name in the picker.
    pub fn click(&self, name: &str) -> bool {
        let button = with(|state| state.picker.as_ref()?.button(name));
        match button {
            Some(button) => {
                // SAFETY: no sender is passed.
                unsafe { button.performClick(None) };
                true
            }
            None => false,
        }
    }

    /// What the screen reader gets for the entries, and which one has the
    /// focus.
    pub fn labels(&self) -> (Vec<String>, Option<String>) {
        with(|state| {
            state
                .picker
                .as_ref()
                .map(super::picker::Panel::labels)
                .unwrap_or_default()
        })
    }

    /// Where the entries are in the panel, as left, bottom, width and height,
    /// and the size of the panel.
    pub fn layout(&self) -> (Vec<[f64; 4]>, [f64; 2]) {
        with(|state| {
            state
                .picker
                .as_ref()
                .map(super::picker::Panel::layout)
                .unwrap_or_default()
        })
    }

    /// The line below the entries, and whether the action buttons show.
    pub fn line(&self) -> (String, bool) {
        with(|state| {
            state
                .picker
                .as_ref()
                .map(super::picker::Panel::hint)
                .unwrap_or_default()
        })
    }

    /// The menu of the menu bar item as text, one line per entry.
    pub fn menu(&self) -> Vec<String> {
        self.tray_menu()
            .map(|menu| lines(&menu))
            .unwrap_or_default()
    }

    /// The context menu of an entry of the picker.
    pub fn context_menu(&self, name: &str) -> Vec<String> {
        let button = with(|state| state.picker.as_ref()?.button(name));
        button
            .and_then(|button| button.menu())
            .map(|menu| lines(&menu))
            .unwrap_or_default()
    }

    /// Chooses the entry of the menu bar item's menu with this title.
    pub fn choose(&self, title: &str) -> bool {
        self.tray_menu().is_some_and(|menu| choose(&menu, title))
    }

    pub fn choose_in_context(&self, name: &str, title: &str) -> bool {
        let button = with(|state| state.picker.as_ref()?.button(name));
        button
            .and_then(|button| button.menu())
            .is_some_and(|menu| choose(&menu, title))
    }

    fn tray_menu(&self) -> Option<Retained<NSMenu>> {
        with(|state| state.tray.as_ref().map(|tray| tray.menu.clone()))
    }

    /// Draws a picture of the shell into a PNG file.
    pub fn icon(&self, icon: &Icon, size: f64, file: &Path) -> std::io::Result<()> {
        let missing = || std::io::Error::other("the picture cannot be drawn");
        let image = images::image(icon, size).ok_or_else(missing)?;
        let view = NSImageView::new(self.mtm);
        view.setImage(Some(&image));
        view.setFrameSize(NSSize::new(size, size));
        write(&view, file)
    }

    /// Draws the picker into a PNG file, the way AppKit draws it into the
    /// window.
    pub fn picture(&self, file: &Path, dark: bool) -> std::io::Result<()> {
        let missing = || std::io::Error::other("the picker cannot be drawn");
        let window = with(|state| state.picker.as_ref().map(|panel| panel.window.clone()))
            .ok_or_else(missing)?;
        // SAFETY: both names are constants of the system.
        let look = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        window.setAppearance(NSAppearance::appearanceNamed(look).as_deref());
        self.wait(Duration::from_millis(50));
        let view: Retained<NSView> = window.contentView().ok_or_else(missing)?;
        let written = write(&view, file);
        window.setAppearance(None);
        written
    }
}

fn write(view: &NSView, file: &Path) -> std::io::Result<()> {
    let missing = || std::io::Error::other("the view cannot be drawn");
    let bounds = view.bounds();
    let picture = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .ok_or_else(missing)?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &picture);
    // SAFETY: no properties are passed.
    let data = unsafe {
        picture.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or_else(missing)?;
    std::fs::write(file, data.to_vec())
}

fn lines(menu: &NSMenu) -> Vec<String> {
    menu.itemArray()
        .iter()
        .map(|item| {
            if item.isSeparatorItem() {
                return "---".to_owned();
            }
            let mut line = String::new();
            if item.state() == objc2_app_kit::NSControlStateValueOn {
                line.push_str("[x] ");
            }
            line.push_str(&item.title().to_string());
            let key = item.keyEquivalent().to_string();
            if !key.is_empty() {
                let held = super::modifiers(item.keyEquivalentModifierMask());
                line.push_str(&format!(" <{held:?} {key}>"));
            }
            if item.isAlternate() {
                line.push_str(" (alternate)");
            }
            if !item.isEnabled() {
                line.push_str(" (disabled)");
            }
            line
        })
        .collect()
}

fn choose(menu: &NSMenu, title: &str) -> bool {
    let item: Option<Retained<NSMenuItem>> = menu
        .itemArray()
        .iter()
        .find(|item| item.title().to_string() == title && item.isEnabled());
    match item {
        Some(item) => {
            menu::chosen(&item);
            true
        }
        None => false,
    }
}

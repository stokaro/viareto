//! Drives the shell for its tests: nothing appears on the screen, and the
//! keyboard of the user stays where it is. The panel is a real one, beside
//! every display, and gets real events of AppKit.

use std::path::Path;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{AnyThread as _, MainThreadMarker, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility, NSAlertFirstButtonReturn, NSAppearance, NSAppearanceCustomization as _,
    NSAppearanceNameAccessibilityHighContrastAqua,
    NSAppearanceNameAccessibilityHighContrastDarkAqua, NSAppearanceNameAqua,
    NSAppearanceNameDarkAqua, NSApplication, NSApplicationDelegate as _, NSBitmapImageFileType,
    NSBitmapImageRep, NSButton, NSControl, NSEvent, NSEventModifierFlags, NSEventType, NSImage,
    NSImageView, NSMenu, NSMenuItem, NSOpenPanel, NSPasteboard, NSPasteboardItem,
    NSPasteboardTypeRTF, NSPasteboardTypeString, NSPasteboardTypeURL, NSPopUpButton, NSSavePanel,
    NSScreen, NSTableView, NSTextField, NSTextInputClient as _, NSTextView,
    NSUserInterfaceItemIdentification as _, NSView, NSVisualEffectView, NSWindow,
    NSWindowDelegate as _,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation,
    CGEventType, CGMouseButton, CGWindowImageOption, CGWindowLevelForKey, CGWindowLevelKey,
    CGWindowListOption,
};
use objc2_foundation::{
    NSArray, NSData, NSDate, NSDefaultRunLoopMode, NSDictionary, NSIndexSet, NSPoint, NSRange,
    NSRect, NSRunLoop, NSSize, NSString, NSURL, NSUserActivity,
};
use viareto_ui_model::{
    Dialog, Icon, Key, Modifier, Notice, Shortcut, Signal, Surface, Taken, Time,
};

use super::{controls, flags, images, list, menu, notices, table, text, with};

/// The shell without a screen. It stays on the main thread.
#[derive(Debug)]
pub struct Probe {
    mtm: MainThreadMarker,
}

/// What an app puts on the pasteboard for a service.
#[derive(Clone, Copy, Debug)]
pub enum Handed<'a> {
    Rtf(&'a str),
    Text(&'a str),
    Link(&'a str),
}

impl Probe {
    /// `None` away from the main thread, or without a window session.
    pub fn start(report: impl Fn(Signal) + 'static) -> Option<Probe> {
        let mtm = MainThreadMarker::new()?;
        with(|state| {
            state.hidden = true;
            state.hot_keys.pretends = Some(Vec::new());
        });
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

    /// The user has selected this in another app and chooses a service of
    /// Viareto there: the one that asks, or the other one. The selection is
    /// on a pasteboard of its own, not on the clipboard.
    pub fn choose_service(&self, selection: &[Handed<'_>], asks: bool) {
        // SAFETY: the names are constants of the system.
        let (rtf, plain, link) = unsafe {
            (
                NSPasteboardTypeRTF,
                NSPasteboardTypeString,
                NSPasteboardTypeURL,
            )
        };
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        pasteboard.clearContents();
        let item = NSPasteboardItem::new();
        for part in selection {
            match part {
                Handed::Rtf(source) => {
                    item.setData_forType(&NSData::with_bytes(source.as_bytes()), rtf)
                }
                Handed::Text(words) => item.setString_forType(&text(words), plain),
                Handed::Link(url) => item.setString_forType(&text(url), link),
            };
        }
        let item = ProtocolObject::from_retained(item);
        pasteboard.writeObjects(&NSArray::from_retained_slice(&[item]));
        let delegate = with(|state| state.delegate.clone()).expect("the shell has started");
        let (data, error) = (None::<&NSString>, null_mut::<*mut NSString>());
        // SAFETY: the delegate has both methods with this signature.
        unsafe {
            if asks {
                let _: () = msg_send![&*delegate, chooseForLinks: &*pasteboard, userData: data, error: error];
            } else {
                let _: () =
                    msg_send![&*delegate, openLinks: &*pasteboard, userData: data, error: error];
            }
        }
        pasteboard.clearContents();
    }

    /// The user goes on with something from another device. Returns whether
    /// the shell takes it.
    pub fn hand_over(&self, kind: &str, page: Option<&str>) -> bool {
        let activity = NSUserActivity::initWithActivityType(NSUserActivity::alloc(), &text(kind));
        let page = page.and_then(|page| NSURL::URLWithString(&text(page)));
        activity.setWebpageURL(page.as_deref());
        let delegate = with(|state| state.delegate.clone()).expect("the shell has started");
        let app = NSApplication::sharedApplication(self.mtm);
        delegate.application_continueUserActivity_restorationHandler(
            &app,
            &activity,
            &RcBlock::new(|_| {}),
        )
    }

    /// Whether the shell has built the picker, even if it is hidden.
    pub fn has_panel(&self) -> bool {
        with(|state| state.picker.is_some())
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

    /// Inspect the native background, including the container that actually
    /// hosts the buttons. Bitmap snapshots alone omit compositor effects.
    pub fn has_switcher_background(&self) -> bool {
        use objc2_app_kit::{
            NSGlassEffectView, NSGlassEffectViewStyle, NSVisualEffectBlendingMode,
            NSVisualEffectMaterial, NSVisualEffectState,
        };
        let Some(window) = with(|state| Some(state.picker.as_ref()?.window.clone())) else {
            return false;
        };
        let Some(back) = window.contentView() else {
            return false;
        };
        if window.isOpaque() || !window.hasShadow() {
            return false;
        }
        if objc2::available!(macos = 26.0) {
            back.downcast_ref::<NSGlassEffectView>()
                .is_some_and(|glass| {
                    glass.style() == NSGlassEffectViewStyle::Regular
                        && (glass.cornerRadius() - 18.0).abs() < 0.1
                        && glass.contentView().is_some_and(|content| {
                            content.bounds().size == back.bounds().size
                                && !content.subviews().is_empty()
                        })
                })
        } else {
            back.downcast_ref::<NSVisualEffectView>()
                .is_some_and(|view| {
                    view.material() == NSVisualEffectMaterial::HUDWindow
                        && view.blendingMode() == NSVisualEffectBlendingMode::BehindWindow
                        && view.state() == NSVisualEffectState::Active
                        && view
                            .maskImage()
                            .is_some_and(|mask| (mask.size().width - 21.0).abs() < 0.1)
                })
        }
    }

    /// Presses a key in the picker. `code` is the place of the key, `typed`
    /// what the keyboard layout makes of it.
    pub fn key(&self, code: u16, typed: &str, held: &[Modifier], repeats: bool) {
        self.send(NSEventType::KeyDown, code, typed, held, repeats);
    }

    /// Offers a key to the picker before the main menu gets it, as the system
    /// does. Returns whether the picker took it.
    pub fn key_before_menu(&self, code: u16, typed: &str, held: &[Modifier]) -> bool {
        with(|state| state.picker.as_ref().map(|panel| panel.window.clone())).is_some_and(
            |window| {
                key_event(&window, NSEventType::KeyDown, code, typed, held, false)
                    .is_some_and(|event| window.performKeyEquivalent(&event))
            },
        )
    }

    /// Send AppKit's cancel command along the panel's responder chain.
    pub fn cancel_picker(&self) -> bool {
        let window = with(|state| state.picker.as_ref().unwrap().window.clone());
        // SAFETY: cancelOperation: takes a nullable sender, with no return value.
        unsafe { window.tryToPerform_with(sel!(cancelOperation:), None) }
    }

    /// Drive the offscreen panel's AppKit callback without taking the
    /// keyboard from any application on the test machine.
    pub fn resign_picker(&self) {
        let window = with(|state| state.picker.as_ref().unwrap().window.clone());
        window.resignKeyWindow();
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
        if let Some(event) = key_event(&window, kind, code, typed, held, repeats) {
            window.sendEvent(&event);
        }
    }

    /// Keep the native controls alive to compare them across two presentations.
    pub fn picker_buttons(
        &self,
        name: &str,
        action: &str,
    ) -> Option<impl PartialEq + std::fmt::Debug + use<>> {
        with(|state| {
            let panel = state.picker.as_ref()?;
            Some((panel.choices().named(name)?, panel.action(action)?))
        })
    }

    /// Clicks the entry with this name in the picker.
    pub fn click(&self, name: &str) -> bool {
        let button = with(|state| state.picker.as_ref()?.choices().named(name));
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

    /// The check boxes of the waiting links, the one for all of them first:
    /// the label, and whether it is checked. `None` stands for some.
    pub fn checks(&self) -> Vec<(String, Option<bool>)> {
        self.of_links(|links| {
            let checks = links.checks().into_iter();
            checks
                .map(|check| {
                    let state = check.state();
                    let is_mixed = state == objc2_app_kit::NSControlStateValueMixed;
                    let on = state == objc2_app_kit::NSControlStateValueOn;
                    let on = (!is_mixed).then_some(on);
                    (check.title().to_string(), on)
                })
                .collect()
        })
    }

    /// What stands beside the links.
    pub fn details(&self) -> Vec<String> {
        self.of_links(super::waiting::Links::details)
    }

    /// The buttons below the links, and whether each can be pressed.
    pub fn link_buttons(&self) -> Vec<(String, bool)> {
        self.of_links(|links| {
            let buttons = links.buttons().iter();
            buttons
                .map(|button| (button.title().to_string(), button.isEnabled()))
                .collect()
        })
    }

    /// Clicks a check box or a button of the waiting links.
    pub fn click_link(&self, title: &str) -> bool {
        let buttons = self.of_links(|links| {
            let mut all = links.checks();
            all.extend(links.buttons().iter().cloned());
            all
        });
        let mut buttons = buttons.into_iter();
        let Some(button) = buttons.find(|button| button.title().to_string() == title) else {
            return false;
        };
        // SAFETY: no sender is passed.
        unsafe { button.performClick(None) };
        true
    }

    /// How far the links are scrolled, how much of them shows, and how long
    /// the list is.
    pub fn scrolled(&self) -> [f64; 3] {
        self.of_links(super::waiting::Links::scrolled)
    }

    fn of_links<T: Default>(&self, read: impl FnOnce(&super::waiting::Links) -> T) -> T {
        with(|state| Some(read(state.picker.as_ref()?.links()?))).unwrap_or_default()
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

    /// The buttons, window width and left inset when the stack offers
    /// the row spare width or the waiting list requires that width.
    pub fn stretched_row(&self) -> (Vec<[f64; 4]>, f64, f64) {
        let (row, list) = with(|state| {
            let panel = state.picker.as_ref()?;
            let row = panel.choices().view.arrangedSubviews().firstObject()?;
            Some((row, panel.links().map(|links| links.view.clone())))
        })
        .expect("a row of browsers");
        let root = row.window().unwrap().contentView().unwrap();
        let fill = if let Some(list) = list {
            row.widthAnchor()
                .constraintEqualToAnchor(&list.widthAnchor())
        } else {
            let width = row
                .widthAnchor()
                .constraintEqualToAnchor(&root.widthAnchor());
            width.setPriority(objc2_app_kit::NSLayoutPriorityDefaultLow);
            width
        };
        fill.setActive(true);
        root.layoutSubtreeIfNeeded();
        let (cells, [width, _]) = self.layout();
        let inset = cells[0][0] - row.convertRect_toView(row.bounds(), None).origin.x;
        fill.setActive(false);
        root.layoutSubtreeIfNeeded();
        (cells, width, inset)
    }

    /// The line below the entries, and how many buttons are beside it.
    pub fn line(&self) -> (String, usize) {
        with(|state| {
            state
                .picker
                .as_ref()
                .map(super::picker::Panel::hint)
                .unwrap_or_default()
        })
    }

    /// The link below the entries, when that line says something else.
    pub fn link(&self) -> Option<String> {
        with(|state| state.picker.as_ref()?.link())
    }

    /// Offset of the address from the middle when the stack fills the row.
    pub fn link_offset(&self) -> f64 {
        with(|state| state.picker.as_ref().unwrap().link_offset())
    }

    /// Clicks a button beside the line of the picker.
    pub fn click_action(&self, key: &str) -> bool {
        let button = with(|state| state.picker.as_ref()?.action(key));
        // SAFETY: no sender is passed.
        button.is_some_and(|button| unsafe {
            button.performClick(None);
            true
        })
    }

    /// What a screen reader says for the code beside the picker, and how wide
    /// its picture is.
    pub fn code(&self) -> Option<(String, f64)> {
        with(|state| state.picker.as_ref()?.shown_code())
    }

    /// The label of the entry with the visible mark.
    pub fn marked(&self) -> Option<String> {
        with(|state| state.picker.as_ref()?.choices().marked())
    }

    /// The text in the search field. `None` while there is no field.
    pub fn search(&self) -> Option<String> {
        let field = with(|state| state.picker.as_ref()?.search())?;
        Some(field.stringValue().to_string())
    }

    /// How far the entries are scrolled, how much of them shows, and how long
    /// the list is.
    pub fn choices_scrolled(&self) -> Option<[f64; 3]> {
        with(|state| state.picker.as_ref()?.choices().scrolled())
    }

    /// The check box that makes a rule: its label, whether it is checked, and
    /// what a rule does already.
    pub fn always(&self) -> Option<(String, bool, String)> {
        let (check, detail) = with(|state| state.picker.as_ref()?.always())?;
        let is_on = check.state() == objc2_app_kit::NSControlStateValueOn;
        Some((check.title().to_string(), is_on, detail))
    }

    /// Clicks that check box.
    pub fn click_always(&self) {
        if let Some((check, _)) = with(|state| state.picker.as_ref()?.always()) {
            // SAFETY: no sender is passed.
            unsafe { check.performClick(None) };
        }
    }

    fn picker_point(&self, name: &str) -> (Retained<super::picker::KeyPanel>, NSPoint) {
        let found = with(|state| {
            let panel = state.picker.as_ref()?;
            let button = panel.choices().named(name).or_else(|| panel.action(name))?;
            Some((panel.window.clone(), button))
        });
        let (window, button) = found.expect("the picker has this control");
        let area = button.convertRect_toView(button.bounds(), None);
        let place = NSPoint::new(
            area.origin.x + area.size.width / 2.0,
            area.origin.y + area.size.height / 2.0,
        );
        (window, place)
    }

    /// Moves the pointer to the middle of an entry or a link action, as
    /// far as the picker knows.
    pub fn point_at(&self, name: &str) {
        let (window, place) = self.picker_point(name);
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::MouseMoved,
            place,
            NSEventModifierFlags::empty(),
            0.0,
            window.windowNumber(),
            None,
            0,
            0,
            0.0,
        );
        if let Some(event) = event {
            window.mouseMoved(&event);
        }
    }

    /// A fast movement can leave the panel without crossing its margin.
    pub fn leave_picker(&self) {
        let window = with(|state| state.picker.as_ref().unwrap().window.clone());
        // SAFETY: this test supplies no user data with the tracking event.
        let event = unsafe {
            NSEvent::enterExitEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_trackingNumber_userData(
                NSEventType::MouseExited, NSPoint::new(-1.0, -1.0),
                NSEventModifierFlags::empty(), 0.0, window.windowNumber(), None, 0, 0, null_mut(),
            )
        };
        window.mouseExited(&event.expect("a pointer exit"));
    }

    pub fn highlighted_action(&self, key: &str) -> bool {
        let button =
            with(|state| state.picker.as_ref()?.action(key)).expect("the picker has this action");
        button.isHighlighted() || button.symbolConfiguration().is_some()
    }

    pub fn picker_has_keyboard(&self) -> bool {
        with(|state| state.picker.as_ref().unwrap().window.isKeyWindow())
    }

    pub fn animate_offscreen(&self, animate: bool) {
        assert!(super::is_hidden());
        with(|state| state.animate_offscreen = animate);
    }

    /// Observe the start of dismissal before the run loop advances.
    pub fn dismiss_offscreen(&self) {
        assert!(super::is_hidden());
        super::picker::hide(self.mtm);
    }

    pub fn picker_appearance(&self) -> (bool, bool, f64) {
        let window = with(|state| state.picker.as_ref().unwrap().window.clone());
        (
            window.isVisible(),
            window.ignoresMouseEvents(),
            window.alphaValue(),
        )
    }

    /// Distance past the closest edges on each axis. A negative value
    /// means the window spans the opening point on that axis.
    pub fn picker_clearance(&self) -> [f64; 2] {
        let (frame, (x, y)) = with(|state| {
            let panel = state.picker.as_ref().unwrap();
            (panel.window.frame(), panel.opening().unwrap().pointer)
        });
        [
            (frame.origin.x - x).max(x - frame.origin.x - frame.size.width),
            (frame.origin.y + y).max(-y - frame.origin.y - frame.size.height),
        ]
    }

    /// Leave room for the sample panel to open below and to the right.
    pub fn position_before_picker(&self) {
        assert!(!super::is_hidden());
        mouse()(CGEventType::MouseMoved, [160.0, 160.0]);
        self.work(Duration::from_millis(100));
    }

    /// On the dedicated desktop, cross the real tracking area in either
    /// direction. None puts the pointer outside the panel's left edge.
    pub fn move_over_picker(&self, name: Option<&str>) {
        assert!(!super::is_hidden());
        let point = if let Some(name) = name {
            let (window, place) = self.picker_point(name);
            window.convertPointToScreen(place)
        } else {
            let frame = with(|state| state.picker.as_ref().unwrap().window.frame());
            NSPoint::new(
                frame.origin.x - 24.0,
                frame.origin.y + frame.size.height / 2.0,
            )
        };
        let screen = NSScreen::screens(self.mtm)
            .firstObject()
            .expect("a display");
        mouse()(
            CGEventType::MouseMoved,
            [point.x, screen.frame().size.height - point.y],
        );
        self.work(Duration::from_millis(300));
    }

    /// Whether the panel would ignore a click this far from the opening point.
    pub fn ignores_click(&self, distance: f64) -> bool {
        let opening = with(|state| state.picker.as_ref()?.opening());
        opening.is_some_and(|opening| {
            let (x, y) = opening.pointer;
            super::picker::ignore_click(NSPoint::new(x + distance, -y))
        })
    }

    /// How far the middle of that line is from the middle of the panel.
    pub fn line_offset(&self) -> f64 {
        with(|state| state.picker.as_ref().map(super::picker::Panel::line_offset))
            .unwrap_or(f64::NAN)
    }

    /// The center of our status item and a point clear of its menu on a
    /// dedicated single-display test desktop. Quartz uses a top-left origin.
    /// A new item is somewhere else until the menu bar has given it a place.
    fn status_points(&self) -> Option<[[f64; 2]; 2]> {
        assert!(!super::is_hidden());
        let button = menu::status_button(self.mtm).expect("a visible status item");
        let window = button.window().expect("a menu bar window");
        let size = button.bounds().size;
        let center = NSPoint::new(size.width / 2.0, size.height / 2.0);
        let point = window.convertPointToScreen(button.convertPoint_toView(center, None));
        let display = NSScreen::screens(self.mtm)
            .firstObject()
            .expect("a display");
        let size = display.frame().size;
        let has_place = point.x > size.width / 2.0 && point.x < size.width;
        has_place.then(|| {
            [
                [point.x, size.height - point.y],
                [size.width / 8.0, size.height / 2.0],
            ]
        })
    }

    /// The same after the item has stayed in its place for a while. A click on an
    /// earlier one would go beside it.
    pub fn settled_status_points(&self) -> [[f64; 2]; 2] {
        let until = Instant::now() + Duration::from_secs(10);
        let mut last = self.status_points();
        let mut same = 0;
        loop {
            if let Some(points) = last
                && same >= 10
            {
                return points;
            }
            assert!(Instant::now() < until, "the item has no place: {last:?}");
            self.work(Duration::from_millis(50));
            let now = self.status_points();
            same = if now == last { same + 1 } else { 0 };
            last = now;
        }
    }

    /// Drives the two ends of AppKit's tracking loop without a real menu bar.
    pub fn track_menu(&self, open: bool) {
        if open {
            menu::opened(self.mtm);
        } else {
            menu::closed(self.mtm);
        }
    }

    /// Simulate a mouse down delivered to the app that already has focus.
    /// It produces no activation notification and no local mouse event.
    pub fn click_in_other_app(&self) -> impl Fn() -> bool + use<> {
        let click = menu::outside_click();
        let mtm = self.mtm;
        move || {
            let canceled = click();
            // A hidden menu has no native tracking loop to call menuDidClose.
            if canceled && super::is_hidden() {
                menu::closed(mtm);
            }
            canceled
        }
    }

    /// The menu of the menu bar item as text, one line per entry.
    pub fn menu(&self) -> Vec<String> {
        self.tray_menu()
            .map(|menu| lines(&menu))
            .unwrap_or_default()
    }

    /// The context menu of an entry of the picker.
    pub fn context_menu(&self, name: &str) -> Vec<String> {
        let button = with(|state| state.picker.as_ref()?.choices().named(name));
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
        let button = with(|state| state.picker.as_ref()?.choices().named(name));
        button
            .and_then(|button| button.menu())
            .is_some_and(|menu| choose(&menu, title))
    }

    // The windows with a form or a list.

    /// A window can keep its controls while it is off the screen.
    pub fn window_visible(&self, surface: Surface) -> bool {
        self.window(surface)
            .is_some_and(|window| window.isVisible())
    }

    /// Let AppKit order a real window behind an offscreen picker without
    /// taking the keyboard from the person running the tests.
    pub fn show_offscreen(&self, surface: Surface) {
        assert!(super::is_hidden());
        let window = self.window(surface).expect("a window of the shell");
        window.setFrameOrigin(NSPoint::new(-9000.0, -9000.0));
        window.orderFrontRegardless();
    }

    fn window(&self, surface: Surface) -> Option<Retained<NSWindow>> {
        with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            Some(window.window())
        })
    }

    /// The sheet of the window, or the window itself.
    fn front(&self, surface: Surface) -> Option<Retained<NSWindow>> {
        let sheet = with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            window.sheet()
        });
        sheet
            .map(|(_, window)| window)
            .or_else(|| self.window(surface))
    }

    fn view(&self, surface: Surface, key: &str) -> Option<Retained<NSView>> {
        let mut roots = self.tools(surface);
        roots.extend(self.front(surface)?.contentView());
        roots.iter().find_map(|root| controls::find(root, key))
    }

    /// The controls in the toolbar.
    fn tools(&self, surface: Surface) -> Vec<Retained<NSView>> {
        with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface);
            window.map(super::window::Window::tools).unwrap_or_default()
        })
    }

    /// The title of the window and everything in it as text, one line per
    /// control: its label for the screen reader and its value.
    pub fn read(&self, surface: Surface) -> (String, Vec<String>) {
        let Some(window) = self.front(surface) else {
            return Default::default();
        };
        let mut lines = Vec::new();
        for tool in self.tools(surface) {
            read(&tool, &mut lines);
        }
        if let Some(view) = window.contentView() {
            read(&view, &mut lines);
        }
        (window.title().to_string(), lines)
    }

    /// The horizontal extent of a name in a form, in window coordinates.
    pub fn label_edges(&self, surface: Surface, label: &str) -> Option<(f64, f64)> {
        fn find(view: &NSView, label: &str) -> Option<(f64, f64)> {
            if let Some(field) = view.downcast_ref::<NSTextField>()
                && !field.isEditable()
                && field.stringValue().to_string() == label
            {
                let area = view.convertRect_toView(view.bounds(), None);
                return Some((area.origin.x, area.origin.x + area.size.width));
            }
            view.subviews().iter().find_map(|child| find(&child, label))
        }
        let root = self.front(surface)?.contentView()?;
        root.layoutSubtreeIfNeeded();
        find(&root, label)
    }

    /// Where the views with these keys are, as left, bottom, width and
    /// height, and the size of the content.
    pub fn areas(&self, surface: Surface, keys: &[&str]) -> (Vec<[f64; 4]>, [f64; 2]) {
        let areas = keys
            .iter()
            .filter_map(|key| self.view(surface, key))
            .map(|view| {
                let area = view.convertRect_toView(view.bounds(), None);
                [
                    area.origin.x,
                    area.origin.y,
                    area.size.width,
                    area.size.height,
                ]
            })
            .collect();
        let size = self
            .front(surface)
            .and_then(|window| window.contentView())
            .map(|view| view.frame().size)
            .unwrap_or(NSSize::ZERO);
        (areas, [size.width, size.height])
    }

    /// Left edges of the square and its title inside a check box.
    pub fn check_edges(&self, surface: Surface, key: &str) -> Option<(f64, f64)> {
        let view = self.view(surface, key)?;
        let button = view.downcast_ref::<NSButton>()?;
        let cell = button.cell()?;
        let bounds = button.bounds();
        let mark = cell.imageRectForBounds(bounds);
        let title = cell.titleRectForBounds(bounds);
        Some((mark.origin.x, title.origin.x))
    }

    /// The height that the screen has for a window.
    pub fn room(&self) -> f64 {
        NSScreen::mainScreen(self.mtm)
            .map_or(f64::INFINITY, |screen| screen.visibleFrame().size.height)
    }

    /// Scrolls the rows of the window, and returns where they are then.
    pub fn scroll(&self, surface: Surface, down: f64) -> f64 {
        let Some(root) = self.front(surface).and_then(|window| window.contentView()) else {
            return 0.0;
        };
        if down != 0.0 {
            super::form::scroll_to(&root, NSPoint::new(0.0, down));
        }
        super::form::scrolled(&root).map_or(0.0, |place| place.y)
    }

    /// Leaves so much height for the rows, as a low screen does.
    pub fn squeeze(&self, surface: Surface, height: f64) {
        if let Some(root) = self.front(surface).and_then(|window| window.contentView()) {
            super::form::squeeze(&root, height);
        }
    }

    /// Whether the whole view with this key is in the visible part of the page.
    pub fn is_in_view(&self, surface: Surface, key: &str) -> bool {
        let root = self.front(surface).and_then(|window| window.contentView());
        root.is_some_and(|root| super::form::is_in_view(&root, key))
    }

    /// Keep a scroll bar beside this list even on a Mac with a trackpad.
    pub fn show_scroller(&self, surface: Surface, key: &str) {
        let list = self.view(surface, key).expect("a list");
        let scroll = list.enclosingScrollView().expect("a scrolling list");
        scroll.setScrollerStyle(objc2_app_kit::NSScrollerStyle::Legacy);
        scroll.setAutohidesScrollers(false);
        scroll.tile();
        scroll.layoutSubtreeIfNeeded();
    }

    fn names(&self, surface: Surface, key: &str) -> Vec<Retained<NSView>> {
        let view = self.view(surface, key);
        let Some(table) = view
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSTableView>())
        else {
            return Vec::new();
        };
        (0..table.numberOfRows())
            .filter_map(|row| table.viewAtColumn_row_makeIfNecessary(0, row, true))
            .filter_map(|line| first_text(&line))
            .collect()
    }

    /// How many labels have room for the whole name, including its number.
    pub fn full_names(&self, surface: Surface, key: &str) -> usize {
        self.names(surface, key)
            .iter()
            .filter(|name| name.bounds().size.width >= name.fittingSize().width.floor())
            .count()
    }

    /// Where the names of the lines of a list begin.
    pub fn name_edges(&self, surface: Surface, key: &str) -> Vec<f64> {
        self.names(surface, key)
            .iter()
            .map(|name| name.convertRect_toView(name.bounds(), None).origin.x)
            .collect()
    }

    /// The upper left corner of the window.
    pub fn corner(&self, surface: Surface) -> Option<[f64; 2]> {
        let frame = self.window(surface)?.frame();
        Some([frame.origin.x, frame.origin.y + frame.size.height])
    }

    /// Clicks a button or a check box.
    pub fn press(&self, surface: Surface, key: &str) -> bool {
        let view = self.view(surface, key);
        let Some(button) = view
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSButton>())
        else {
            return false;
        };
        // SAFETY: no sender is passed.
        unsafe { button.performClick(None) };
        true
    }

    /// Clicks a pane of the toolbar.
    pub fn choose_pane(&self, surface: Surface, key: &str) -> bool {
        let Some(toolbar) = self.window(surface).and_then(|window| window.toolbar()) else {
            return false;
        };
        let item = toolbar
            .items()
            .iter()
            .find(|item| item.itemIdentifier().to_string() == key);
        let Some(item) = item else { return false };
        let app = NSApplication::sharedApplication(self.mtm);
        match item.action() {
            // SAFETY: the action and its target are the ones of the item.
            Some(action) => unsafe {
                app.sendAction_to_from(action, item.target().as_deref(), Some(&item))
            },
            None => false,
        }
    }

    /// Takes the entry with this title in a pop-up button.
    pub fn select(&self, surface: Surface, key: &str, title: &str) -> bool {
        let view = self.view(surface, key);
        let popup = view
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSPopUpButton>());
        let Some(popup) = popup else { return false };
        popup.selectItemWithTitle(&text(title));
        if popup.selectedItem().is_none() {
            return false;
        }
        // SAFETY: the action and its target are the ones of the control.
        unsafe { popup.sendAction_to(popup.action(), popup.target().as_deref()) }
    }

    /// Sets the time in a field for one.
    pub fn set_time(&self, surface: Surface, key: &str, time: Time) -> bool {
        let view = self.view(surface, key);
        let picker = view.as_ref().and_then(|view| view.downcast_ref());
        picker.is_some_and(|picker| controls::pick_time(picker, time))
    }

    /// Gives the control the focus.
    pub fn focus(&self, surface: Surface, key: &str) -> bool {
        match (self.front(surface), self.view(surface, key)) {
            (Some(window), Some(view)) => window.makeFirstResponder(Some(&view)),
            _ => false,
        }
    }

    /// Presses Tab in the window and returns the control that has the focus.
    pub fn tab(&self, surface: Surface) -> Option<String> {
        const TAB: u16 = 48;
        let window = self.front(surface)?;
        let event = key_event(&window, NSEventType::KeyDown, TAB, "\t", &[], false)?;
        window.sendEvent(&event);
        self.focused(surface)
    }

    /// What a screen reader says about the control after its state.
    pub fn help(&self, surface: Surface, key: &str) -> Option<String> {
        let help = self.view(surface, key)?.accessibilityHelp()?;
        Some(help.to_string())
    }

    /// The key of the control that has the focus.
    pub fn focused(&self, surface: Surface) -> Option<String> {
        super::window::focused(&*self.front(surface)?)
    }

    /// The object that has the keyboard. A control that was replaced by one
    /// that looks the same is another one.
    pub fn holder(&self, surface: Surface) -> Option<impl PartialEq + std::fmt::Debug + use<>> {
        let window = match surface {
            Surface::Picker => with(|state| {
                let panel = Retained::into_super(state.picker.as_ref()?.window.clone());
                Some(Retained::into_super(panel))
            })?,
            _ => self.front(surface)?,
        };
        window.firstResponder()
    }

    /// Types into the control that has the focus.
    pub fn write(&self, surface: Surface, typed: &str) {
        let first = self
            .front(surface)
            .and_then(|window| window.firstResponder());
        if let Some(editor) = first
            .as_ref()
            .and_then(|first| first.downcast_ref::<NSTextView>())
        {
            let all = NSRange::new(
                editor.selectedRange().location,
                editor.selectedRange().length,
            );
            // SAFETY: the text is a string, as the method wants it.
            unsafe { editor.insertText_replacementRange(&text(typed), all) };
        }
    }

    /// The text of the field with the focus.
    pub fn written(&self, surface: Surface) -> Option<String> {
        let first = self.front(surface)?.firstResponder()?;
        let editor = first.downcast_ref::<NSTextView>()?;
        Some(editor.string().to_string())
    }

    /// Presses a key while a list has the focus.
    pub fn key_in_list(&self, surface: Surface, key: &str, code: u16, held: &[Modifier]) -> bool {
        let Some(view) = self.view(surface, key) else {
            return false;
        };
        let nothing = text("");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::new(0.0, 0.0),
            flags(held),
            0.0,
            view.window().map_or(0, |window| window.windowNumber()),
            None,
            &nothing,
            &nothing,
            false,
            code,
        );
        if let Some(event) = &event {
            view.keyDown(event);
        }
        event.is_some()
    }

    /// Presses a shortcut in a window. Whether something took it.
    pub fn shortcut(&self, surface: Surface, code: u16, typed: &str, held: &[Modifier]) -> bool {
        let Some(window) = self.front(surface) else {
            return false;
        };
        let typed = text(typed);
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown,
            NSPoint::new(0.0, 0.0),
            flags(held),
            0.0,
            window.windowNumber(),
            None,
            &typed,
            &typed,
            false,
            code,
        );
        event.is_some_and(|event| window.performKeyEquivalent(&event))
    }

    /// Draws on the main thread now, for timing the work rather than queuing it.
    pub fn draw_now(&self, frame: &viareto_ui_model::Frame) {
        super::show(frame.clone(), self.mtm);
    }

    /// The keys of a pop-up button's choices in display order, without headings.
    pub fn options(&self, surface: Surface, key: &str) -> Vec<String> {
        let view = self.view(surface, key).expect("a control");
        let popup = view.downcast_ref::<NSPopUpButton>().expect("a pop-up");
        popup
            .itemArray()
            .iter()
            .filter_map(|entry| entry.identifier().map(|key| key.to_string()))
            .collect()
    }

    /// Retains the view to tell whether a later update replaced the control.
    pub fn control(
        &self,
        surface: Surface,
        key: &str,
    ) -> Option<impl PartialEq + std::fmt::Debug + use<>> {
        self.view(surface, key)
    }

    /// One row in a view-based table, including its child controls.
    pub fn line_view(
        &self,
        surface: Surface,
        key: &str,
        row: usize,
    ) -> Option<impl PartialEq + std::fmt::Debug + use<>> {
        let table = self.table(surface, key)?;
        table.layoutSubtreeIfNeeded();
        table.viewAtColumn_row_makeIfNecessary(0, row.cast_signed(), true)
    }

    /// Left edges of controls in one visible row. AppKit can detach a
    /// moved row from the window hierarchy until its next display pass.
    pub fn line_columns(
        &self,
        surface: Surface,
        key: &str,
        row: usize,
        keys: &[&str],
    ) -> Option<Vec<f64>> {
        let table = self.table(surface, key)?;
        let line = table.viewAtColumn_row_makeIfNecessary(0, row.cast_signed(), true)?;
        table.layoutSubtreeIfNeeded();
        line.layoutSubtreeIfNeeded();
        keys.iter()
            .map(|key| {
                let view = controls::find(&line, key)?;
                Some(
                    view.convertRect_toView(view.bounds(), Some(&table))
                        .origin
                        .x,
                )
            })
            .collect()
    }

    /// The position of the viewport in the list, in points.
    pub fn list_top(&self, surface: Surface, key: &str) -> f64 {
        let table = self.table(surface, key).expect("a list");
        table
            .enclosingScrollView()
            .expect("a scrolling list")
            .contentView()
            .bounds()
            .origin
            .y
    }

    /// Selects a line of a list.
    pub fn select_line(&self, surface: Surface, key: &str, row: usize) -> bool {
        let view = self.view(surface, key);
        let table = view
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSTableView>());
        let Some(table) = table else { return false };
        table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false);
        true
    }

    /// Selects several lines at once.
    pub fn select_lines(&self, surface: Surface, key: &str, rows: &[usize]) -> bool {
        let Some(table) = self.table(surface, key) else {
            return false;
        };
        for (index, row) in rows.iter().enumerate() {
            let row = NSIndexSet::indexSetWithIndex(*row);
            table.selectRowIndexes_byExtendingSelection(&row, index > 0);
        }
        true
    }

    /// Selects everything that can be selected, as Command+A does, and
    /// returns how many lines that are.
    pub fn select_all(&self, surface: Surface, key: &str) -> isize {
        self.table(surface, key).map_or(0, |table| {
            // SAFETY: no sender is passed.
            unsafe { table.selectAll(None) };
            table.numberOfSelectedRows()
        })
    }

    /// Double-clicks a line of the history.
    pub fn open_line(&self, surface: Surface, key: &str, row: usize) -> bool {
        self.view(surface, key)
            .is_some_and(|view| table::open(&view, row))
    }

    /// Copies what is selected in the control with the focus.
    pub fn copy(&self, surface: Surface) -> bool {
        let first = self
            .front(surface)
            .and_then(|window| window.firstResponder());
        // SAFETY: `copy:` takes a sender, which may be missing.
        first.is_some_and(|first| unsafe { first.tryToPerform_with(sel!(copy:), None) })
    }

    /// The lines of a list that are in view, as the first and the one after
    /// the last, and the number of all lines. `scroll_to` is brought into view
    /// before.
    pub fn in_view(&self, surface: Surface, key: &str, scroll_to: Option<isize>) -> [usize; 3] {
        let Some(table) = self.table(surface, key) else {
            return [0; 3];
        };
        if let Some(row) = scroll_to {
            table.scrollRowToVisible(row);
        }
        let rows = table.rowsInRect(table.visibleRect());
        [
            rows.location,
            rows.location + rows.length,
            table.numberOfRows().cast_unsigned(),
        ]
    }

    /// The notices that the user can see.
    pub fn notices(&self) -> Vec<Notice> {
        with(|state| state.notices.clone())
    }

    /// Presses a notice, or a button of it.
    pub fn press_notice(&self, notice: &str, button: Option<&str>) -> bool {
        notices::press(notice, button)
    }

    /// Gives the content of a window another size, as the user does with the
    /// mouse.
    pub fn resize(&self, surface: Surface, width: f64, height: f64) {
        if let Some(window) = self.window(surface) {
            window.setContentSize(NSSize::new(width, height));
        }
    }

    fn table(&self, surface: Surface, key: &str) -> Option<Retained<NSTableView>> {
        self.view(surface, key)?.downcast().ok()
    }

    /// Points in the text column of two visible rows, in screen coordinates.
    /// Only the dedicated desktop tests use the real pointer.
    pub fn drag_points(&self, surface: Surface, key: &str, rows: [usize; 2]) -> [[f64; 2]; 2] {
        assert!(!super::is_hidden());
        let table = self.table(surface, key).expect("a table");
        let window = table.window().expect("a settings window");
        let display = NSScreen::screens(self.mtm)
            .firstObject()
            .expect("a display");
        let height = display.frame().size.height;
        let visible = table.visibleRect();
        rows.map(|row| {
            let line = table.rectOfRow(row.cast_signed());
            let point = NSPoint::new(line.min().x + 80.0, line.mid().y);
            assert!(
                point.y >= visible.min().y && point.y < visible.max().y,
                "row {row} at {point:?} outside {visible:?}"
            );
            let screen = window.convertPointToScreen(table.convertPoint_toView(point, None));
            [screen.x, height - screen.y]
        })
    }

    /// Drags a line onto another line of the same list.
    pub fn drag(&self, surface: Surface, key: &str, from: isize, to: isize) -> bool {
        self.view(surface, key)
            .is_some_and(|view| list::drag(&view, from, to))
    }

    /// Chooses an entry of the context menu of a line, or only reads the menu.
    pub fn line_menu(
        &self,
        surface: Surface,
        key: &str,
        row: usize,
        title: Option<&str>,
    ) -> Vec<String> {
        let menu = self.view(surface, key).and_then(|view| {
            list::context_menu(&view, row).or_else(|| table::context_menu(&view, row))
        });
        let Some(menu) = menu else { return Vec::new() };
        if let Some(title) = title {
            let item = menu.itemWithTitle(&text(title));
            let app = NSApplication::sharedApplication(self.mtm);
            if let Some(item) = item
                && let Some(action) = item.action()
            {
                // SAFETY: the action and its target are the ones of the item.
                unsafe { app.sendAction_to_from(action, item.target().as_deref(), Some(&item)) };
            }
        }
        lines(&menu)
    }

    /// The title and the buttons of the alert in front of the window, with
    /// their keys.
    pub fn alert(&self, surface: Surface) -> Option<(String, Vec<(String, String)>)> {
        let front = with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            window.sheet()
        });
        let (Dialog::Alert(wanted), _) = front? else {
            return None;
        };
        let alert = super::alert::describe(&wanted, self.mtm);
        let buttons = alert
            .buttons()
            .iter()
            .map(|button| {
                (
                    button.title().to_string(),
                    button.keyEquivalent().to_string(),
                )
            })
            .collect();
        Some((alert.messageText().to_string(), buttons))
    }

    /// Answers the alert in front of the window with one of its buttons.
    pub fn answer(&self, surface: Surface, button: isize) -> bool {
        let front = with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            window.sheet()
        });
        let Some((Dialog::Alert(wanted), window)) = front else {
            return false;
        };
        let answer = NSAlertFirstButtonReturn + button;
        super::window::answered(surface, &window, &wanted, answer);
        true
    }

    /// What the panel for a file in front of the window says: its text, its
    /// button and the name of the file to save.
    pub fn file_panel(&self, surface: Surface) -> Option<[String; 3]> {
        let panel = self.panel(surface)?.1;
        Some([
            panel.message().to_string(),
            panel.prompt().to_string(),
            panel.nameFieldStringValue().to_string(),
        ])
    }

    /// Whether the panel in front of the window takes folders and no files.
    pub fn chooses_folders(&self, surface: Surface) -> bool {
        let panel = self.panel(surface);
        let panel = panel.and_then(|(_, panel)| panel.downcast::<NSOpenPanel>().ok());
        panel.is_some_and(|panel| panel.canChooseDirectories() && !panel.canChooseFiles())
    }

    /// Set only the starting directory of the next folder chooser. AppKit
    /// must still return an actual choice before the app can use the path.
    pub fn start_next_folder_panel_at(&self, folder: &Path) {
        let path = text(folder.to_str().expect("a test folder name"));
        let start = NSURL::fileURLWithPath_isDirectory(&path, true);
        with(|state| state.next_folder = Some(start));
    }

    /// The panel must be showing the expected directory before a test
    /// driver can press the enabled confirmation button.
    pub fn displays_directory(&self, surface: Surface, folder: &Path) -> bool {
        let Some((_, panel)) = self.panel(surface) else {
            return false;
        };
        let path = panel.directoryURL().and_then(|url| url.path());
        panel.isVisible()
            && self.chooses_folders(surface)
            && path.is_some_and(|path| Path::new(&path.to_string()) == folder)
    }

    /// Chooses a file in the panel in front of the window, or cancels it.
    pub fn pick(&self, surface: Surface, file: Option<&Path>) -> bool {
        let Some((key, panel)) = self.panel(surface) else {
            return false;
        };
        super::window::picked(surface, &panel, &key, file.map(Into::into));
        true
    }

    fn panel(&self, surface: Surface) -> Option<(Key, Retained<NSSavePanel>)> {
        with(|state| {
            let mut windows = state.windows.iter();
            let window = windows.find(|window| window.frame.surface == surface)?;
            let (Dialog::File(file), sheet) = window.sheet()? else {
                return None;
            };
            Some((file.key, sheet.downcast().ok()?))
        })
    }

    /// Closes the window the way its red button does.
    pub fn close(&self, surface: Surface) {
        if let Some(window) = self.window(surface)
            && let Some(delegate) = window.delegate()
        {
            delegate.windowShouldClose(&window);
        }
    }

    /// Complete the launch before driving an actual system panel. The
    /// application normally gets this from NSApplication.run. The panel
    /// trial processes events itself, without entering that loop.
    pub fn finish_launching(&self) {
        NSApplication::sharedApplication(self.mtm).finishLaunching();
    }

    /// Puts the shell on the screen from now on, and gives it the keyboard.
    /// This is for a computer that nobody uses.
    pub fn appear(&self) {
        with(|state| {
            state.hidden = false;
            state.hot_keys.pretends = None;
        });
    }

    /// Works like the program itself for a while.
    pub fn work(&self, duration: Duration) {
        let app = NSApplication::sharedApplication(self.mtm);
        let end = Instant::now() + duration;
        while Instant::now() < end {
            let left = end.saturating_duration_since(Instant::now());
            let until = NSDate::dateWithTimeIntervalSinceNow(left.as_secs_f64());
            // SAFETY: the mode is a constant of the system.
            let mode = unsafe { NSDefaultRunLoopMode };
            let event = app.nextEventMatchingMask_untilDate_inMode_dequeue(
                objc2_app_kit::NSEventMask::Any,
                Some(&until),
                mode,
                true,
            );
            if let Some(event) = event {
                app.sendEvent(&event);
            }
        }
    }

    /// Presses or releases a key anywhere in this application.
    pub fn key_in_app(
        &self,
        surface: Surface,
        code: u16,
        held: &[Modifier],
        is_down: bool,
        repeats: bool,
    ) {
        let kind = if is_down {
            NSEventType::KeyDown
        } else {
            NSEventType::KeyUp
        };
        self.send_to_app(surface, kind, code, held, repeats);
    }

    /// Presses or releases modifier keys anywhere in this application.
    pub fn hold_in_app(&self, surface: Surface, held: &[Modifier]) {
        self.send_to_app(surface, NSEventType::FlagsChanged, 0, held, false);
    }

    fn send_to_app(
        &self,
        surface: Surface,
        kind: NSEventType,
        code: u16,
        held: &[Modifier],
        repeats: bool,
    ) {
        let window = self.window(surface);
        let nothing = text("");
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            kind,
            NSPoint::new(0.0, 0.0),
            flags(held),
            0.0,
            window.map_or(0, |window| window.windowNumber()),
            None,
            &nothing,
            &nothing,
            repeats,
            code,
        );
        if let Some(event) = event {
            NSApplication::sharedApplication(self.mtm).sendEvent(&event);
        }
    }

    /// Shortcuts for all apps leave the keyboard of the user alone, unless a
    /// test asks for it with this. `taken` are the ones that do not work.
    pub fn pretend_hot_keys(&self, taken: Option<Vec<(Shortcut, Taken)>>) {
        with(|state| state.hot_keys.pretends = taken);
    }

    /// Brings the event of the system for a shortcut. `false` when nobody
    /// listens for it.
    pub fn press_hot_key(&self, shortcut: &Shortcut) -> bool {
        super::hot_keys::pretend_press(shortcut, self.mtm)
    }

    /// The shortcuts that work while a window is in front.
    pub fn shortcuts(&self) -> Vec<(String, String)> {
        super::commands::shortcuts(self.mtm)
    }

    fn tray_menu(&self) -> Option<Retained<NSMenu>> {
        with(|state| state.tray.as_ref().map(|tray| tray.menu.clone()))
    }

    /// Photographs a window as the system draws it, with its frame. The window
    /// is behind the picture of the desktop for that moment, where nobody sees
    /// it, and does not take the keyboard.
    pub fn photograph(&self, surface: Surface, file: &Path, dark: bool) -> std::io::Result<()> {
        let missing = || std::io::Error::other("the window cannot be photographed");
        let window = self.front(surface).ok_or_else(missing)?;
        window.setAppearance(look(dark).as_deref());
        let level = window.level();
        window.setLevel(CGWindowLevelForKey(CGWindowLevelKey::DesktopWindowLevelKey) as isize - 1);
        window.orderFrontRegardless();
        // WindowServer can return an empty frame while changing appearance.
        // Leave this window in place while AppKit finishes the same drawing.
        let picture = visible_frame(|delay| {
            self.wait(delay);
            image_of(&window)
        });
        window.orderOut(None);
        window.setLevel(level);
        window.setAppearance(None);
        let picture = picture.ok_or_else(|| {
            std::io::Error::other(format!(
                "{}: no visible window after four attempts, retry in an active desktop session",
                file.display()
            ))
        })?;
        save(&picture, file)
    }

    /// How many pixels a point of the screen has.
    pub fn scale(&self) -> f64 {
        NSScreen::mainScreen(self.mtm).map_or(1.0, |screen| screen.backingScaleFactor())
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

    /// The width and height of the picture of a menu entry.
    pub fn menu_icon(&self, title: &str) -> Option<[f64; 2]> {
        let size = self.menu_image(title)?.size();
        Some([size.width, size.height])
    }

    /// On macOS 27, having an image alone does not make it appear.
    pub fn menu_shows_icon(&self, title: &str) -> bool {
        let Some(menu) = self.tray_menu() else {
            return false;
        };
        menu.itemArray().iter().any(|item| {
            if item.title().to_string() != title || item.image().is_none() {
                return false;
            }
            if objc2::available!(macos = 27.0) {
                // SAFETY: NSMenuItem.preferredImageVisibility returns an NSInteger.
                let mode: isize = unsafe { msg_send![&*item, preferredImageVisibility] };
                return mode == 1;
            }
            true
        })
    }

    /// Draws the picture of a menu entry into a PNG file. The menu itself can
    /// only be seen on the screen of the user.
    pub fn draw_menu_icon(&self, title: &str, file: &Path, dark: bool) -> std::io::Result<()> {
        let missing = || std::io::Error::other("the entry has no picture");
        let image = self.menu_image(title).ok_or_else(missing)?;
        let view = NSImageView::new(self.mtm);
        view.setImage(Some(&image));
        view.setFrameSize(image.size());
        view.setAppearance(look(dark).as_deref());
        write(&view, file)
    }

    fn menu_image(&self, title: &str) -> Option<Retained<NSImage>> {
        self.tray_menu()?
            .itemArray()
            .iter()
            .find(|item| item.title().to_string() == title)?
            .image()
    }

    /// Draws the picker into a PNG file, the way AppKit draws it into the
    /// window.
    pub fn picture(&self, file: &Path, dark: bool) -> std::io::Result<()> {
        let panel = with(|state| {
            let panel = state.picker.as_ref()?;
            Some(Retained::into_super(Retained::into_super(
                panel.window.clone(),
            )))
        });
        self.draw(panel, file, dark)
    }

    /// The same for the code beside the picker.
    pub fn picture_of_code(&self, file: &Path, dark: bool) -> std::io::Result<()> {
        let window = with(|state| state.picker.as_ref()?.code_window());
        self.draw(window, file, dark)
    }

    fn draw(
        &self,
        window: Option<Retained<NSWindow>>,
        file: &Path,
        dark: bool,
    ) -> std::io::Result<()> {
        let missing = || std::io::Error::other("the picker cannot be drawn");
        let window = window.ok_or_else(missing)?;
        window.setAppearance(look(dark).as_deref());
        self.wait(Duration::from_millis(50));
        let picture = window
            .contentView()
            .and_then(|view| bitmap(&view))
            .filter(|frame| has_detail(frame))
            .or_else(|| {
                // On macOS 26, caching the glass can return just a white
                // silhouette. Ask WindowServer for this one window instead.
                visible_frame(|delay| {
                    self.wait(delay);
                    image_of(&window).filter(|frame| has_detail(frame))
                })
            });
        window.setAppearance(None);
        let picture = picture.ok_or_else(|| {
            std::io::Error::other(format!("{}: no content inside the panel", file.display()))
        })?;
        save(&picture, file)
    }
}

/// With `VIARETO_TEST_CONTRAST` it is what the user gets who asks the system
/// for more contrast.
fn look(dark: bool) -> Option<Retained<NSAppearance>> {
    let has_contrast = std::env::var_os("VIARETO_TEST_CONTRAST").is_some();
    // SAFETY: the names are constants of the system.
    let name = unsafe {
        match (dark, has_contrast) {
            (false, false) => NSAppearanceNameAqua,
            (true, false) => NSAppearanceNameDarkAqua,
            (false, true) => NSAppearanceNameAccessibilityHighContrastAqua,
            (true, true) => NSAppearanceNameAccessibilityHighContrastDarkAqua,
        }
    };
    NSAppearance::appearanceNamed(name)
}

fn first_text(view: &NSView) -> Option<Retained<NSView>> {
    view.subviews().iter().find_map(|view| {
        let is_text = view
            .downcast_ref::<NSTextField>()
            .is_some_and(|field| !field.isEditable());
        if is_text {
            Some(view)
        } else {
            first_text(&view)
        }
    })
}

/// What a user sees and a screen reader says, in the order of the views.
fn read(view: &NSView, lines: &mut Vec<String>) {
    if view.isHidden() {
        return;
    }
    let label = NSAccessibility::accessibilityLabel(view)
        .map(|label| label.to_string())
        .unwrap_or_default();
    let is_enabled = view
        .downcast_ref::<NSControl>()
        .is_none_or(|control| control.isEnabled());
    let end = if is_enabled { "" } else { " (disabled)" };
    if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
        let chosen = popup.titleOfSelectedItem();
        let chosen = chosen.map(|title| title.to_string()).unwrap_or_default();
        lines.push(format!("{label} = {chosen}{end}"));
        return;
    }
    if let Some(picker) = view.downcast_ref() {
        let Time { hour, minute } = controls::shown_time(picker);
        lines.push(format!("{label} = {hour:02}:{minute:02}{end}"));
        return;
    }
    if let Some(button) = view.downcast_ref::<NSButton>() {
        // The tag of a check box.
        lines.push(if button.tag() == 1 {
            let is_on = button.state() == objc2_app_kit::NSControlStateValueOn;
            format!("[{}] {label}{end}", if is_on { "x" } else { " " })
        } else {
            format!("({label}){end}")
        });
        return;
    }
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        let value = field.stringValue();
        lines.push(if field.isEditable() {
            format!("{label} = \"{value}\"{end}")
        } else {
            value.to_string()
        });
        return;
    }
    if let Some(table) = view.downcast_ref::<NSTableView>() {
        lines.push(format!("list {label}{end}"));
        for row in 0..table.numberOfRows() {
            let mut cells = Vec::new();
            for column in 0..table.numberOfColumns() {
                if let Some(view) = table.viewAtColumn_row_makeIfNecessary(column, row, true) {
                    read(&view, &mut cells);
                }
            }
            if table.numberOfColumns() > 1 {
                lines.push(cells.join(" | "));
            } else {
                lines.append(&mut cells);
            }
        }
        return;
    }
    for view in view.subviews() {
        read(&view, lines);
    }
}

fn write(view: &NSView, file: &Path) -> std::io::Result<()> {
    let missing = || std::io::Error::other("the view cannot be drawn");
    let picture = bitmap(view).ok_or_else(missing)?;
    save(&picture, file)
}

fn bitmap(view: &NSView) -> Option<Retained<NSBitmapImageRep>> {
    let bounds = view.bounds();
    let picture = view.bitmapImageRepForCachingDisplayInRect(bounds)?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &picture);
    Some(picture)
}

/// A picker or QR code has contrasting pixels well inside its rounded
/// outline. A solid fill with antialiased corners is still a blank picture.
fn has_detail(frame: &NSBitmapImageRep) -> bool {
    let (width, height) = (frame.pixelsWide(), frame.pixelsHigh());
    let gray = objc2_app_kit::NSColorSpace::genericGrayColorSpace();
    let (mut low, mut high) = (1.0_f64, 0.0_f64);
    // A long filtered list may have only two results. A step of five
    // percent can land immediately above and below the highlighted row.
    for y in 2..=38 {
        for x in 3..=17 {
            if let Some(color) = frame
                .colorAtX_y(width * x / 20, height * y / 40)
                .filter(|pixel| pixel.alphaComponent() > 0.5)
                .and_then(|pixel| pixel.colorUsingColorSpace(&gray))
            {
                low = low.min(color.whiteComponent());
                high = high.max(color.whiteComponent());
                if high - low > 0.1 {
                    return true;
                }
            }
        }
    }
    false
}

fn visible_frame(
    mut capture: impl FnMut(Duration) -> Option<Retained<NSBitmapImageRep>>,
) -> Option<Retained<NSBitmapImageRep>> {
    [400, 250, 250, 250]
        .into_iter()
        .find_map(|ms| capture(Duration::from_millis(ms)).filter(|frame| has_window(frame)))
}

/// A window can have a real size and still come back entirely transparent.
/// Sample its interior, clear of the rounded corners. Icons do not use this.
fn has_window(picture: &NSBitmapImageRep) -> bool {
    let (width, height) = (picture.pixelsWide(), picture.pixelsHigh());
    (1..=3).any(|x| {
        (1..=3).any(|y| {
            picture
                .colorAtX_y(width * x / 4, height * y / 4)
                .is_some_and(|color| color.alphaComponent() > 0.0)
        })
    })
}

/// The window as it is on the screen. A program may do this with its own
/// windows without asking the user.
#[expect(
    deprecated,
    reason = "ScreenCaptureKit is a whole framework for one picture in a test"
)]
fn image_of(window: &NSWindow) -> Option<Retained<NSBitmapImageRep>> {
    let image = objc2_core_graphics::CGWindowListCreateImage(
        // The null rectangle stands for the frame of the window.
        NSRect::new(NSPoint::new(f64::INFINITY, f64::INFINITY), NSSize::ZERO),
        CGWindowListOption::OptionIncludingWindow,
        window.windowNumber() as u32,
        CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
    )?;
    Some(NSBitmapImageRep::initWithCGImage(
        NSBitmapImageRep::alloc(),
        &image,
    ))
}

fn save(picture: &NSBitmapImageRep, file: &Path) -> std::io::Result<()> {
    let missing = || std::io::Error::other("the picture cannot be written");
    // Publish in a common color space without embedding the test display's
    // hardware-specific profile in the PNG.
    let picture = picture
        .bitmapImageRepByConvertingToColorSpace_renderingIntent(
            &objc2_app_kit::NSColorSpace::sRGBColorSpace(),
            objc2_app_kit::NSColorRenderingIntent::Default,
        )
        .ok_or_else(missing)?;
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

/// Whether this program may press keys for the user.
pub fn may_press() -> bool {
    objc2_core_graphics::CGPreflightPostEventAccess()
}

/// Post a sequence of pointer events from one source on a dedicated display.
fn mouse() -> impl Fn(CGEventType, [f64; 2]) {
    assert!(std::env::var_os("VIARETO_TEST_SCREEN").is_some());
    let source = CGEventSource::new(CGEventSourceStateID::Private);
    move |kind, point| {
        let event = CGEvent::new_mouse_event(
            source.as_deref(),
            kind,
            NSPoint::new(point[0], point[1]),
            CGMouseButton::Left,
        )
        .expect("a mouse event");
        CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// Drive a short vertical drag on the same disposable desktop as the
/// keyboard tests. Give AppKit intermediate events to start its drag session.
pub fn drag_for_real([start, end]: [[f64; 2]; 2]) {
    let send = mouse();
    send(CGEventType::MouseMoved, start);
    send(CGEventType::LeftMouseDown, start);
    for step in 1..=12 {
        let y = start[1] + (end[1] - start[1]) * f64::from(step) / 12.0;
        send(CGEventType::LeftMouseDragged, [start[0], y]);
    }
    send(CGEventType::LeftMouseUp, end);
}

/// Runs only on the dedicated display used for real keyboard tests. Wait
/// for AppKit's delegate at both ends, including inside the tracking loop.
pub fn click_status(point: [f64; 2], opens: bool) {
    let send = mouse();
    send(CGEventType::MouseMoved, point);
    send(CGEventType::LeftMouseDown, point);
    send(CGEventType::LeftMouseUp, point);
    eprintln!("clicked at {point:?}, the menu has to be open: {opens}");
    wait_for_menu(opens);
}

/// Check the real AppKit tracking loop without posting a key or moving the
/// pointer. Deliver the callback separately from AppKit's own click handling.
pub fn click_outside_menu() {
    let (send, receive) = std::sync::mpsc::channel();
    super::on_main(move |_| {
        let close = menu::outside_click();
        let handled = close();
        if !handled {
            menu::dismiss();
        }
        let _ = send.send(handled);
    });
    assert_eq!(receive.recv_timeout(Duration::from_secs(5)), Ok(true));
    wait_for_menu(false);
}

/// Wait for the delegate, including from inside AppKit's nested run loop.
pub fn wait_for_menu(opens: bool) {
    use std::sync::mpsc;

    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        let (send, receive) = mpsc::channel();
        super::on_main(move |_| {
            let _ = send.send(menu::tracking());
        });
        // A query queued in the same batch as performClick can be stuck
        // behind it until the menu closes. Give the nested tracking loop
        // its own query while keeping the original overall deadline.
        let remaining = until.saturating_duration_since(Instant::now());
        if receive.recv_timeout(remaining.min(Duration::from_millis(100))) == Ok(opens) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    // A failed check must also release the nested menu loop.
    super::on_main(|_| {
        menu::dismiss();
    });
    panic!("expected menu tracking {opens}");
}

/// Presses a key of the real keyboard while others are held, keeps it down while
/// the keyboard repeats it this many times, and releases everything. Any thread
/// can do this.
pub fn press_for_real(code: u16, held: &[Modifier], repeats: usize) {
    let post = |code: u16, held: CGEventFlags, is_down: bool, is_repeat: bool| {
        // Another source would add what the keys before have left.
        let source = CGEventSource::new(CGEventSourceStateID::Private);
        let event = CGEvent::new_keyboard_event(source.as_deref(), code, is_down);
        // Some keys have flags of their own, and the system knows which.
        let own = CGEvent::flags(event.as_deref());
        CGEvent::set_flags(event.as_deref(), own | held);
        CGEvent::set_integer_value_field(
            event.as_deref(),
            CGEventField::KeyboardEventAutorepeat,
            is_repeat.into(),
        );
        CGEvent::post(CGEventTapLocation::HIDEventTap, event.as_deref());
        std::thread::sleep(Duration::from_millis(40));
    };
    // The keys that are held go down and come up like any other. The system
    // would take them for held until somebody presses them otherwise.
    let mut flags = CGEventFlags(0);
    let mut down = Vec::new();
    for modifier in held {
        let (code, flag) = match modifier {
            Modifier::Control => (59, CGEventFlags::MaskControl),
            Modifier::Alt => (58, CGEventFlags::MaskAlternate),
            Modifier::Shift => (56, CGEventFlags::MaskShift),
            Modifier::Command => (55, CGEventFlags::MaskCommand),
            Modifier::Fn => (63, CGEventFlags::MaskSecondaryFn),
        };
        down.push((code, flags));
        flags |= flag;
        post(code, flags, true, false);
    }
    post(code, flags, true, false);
    for _ in 0..repeats {
        post(code, flags, true, true);
    }
    post(code, flags, false, false);
    for (code, before) in down.into_iter().rev() {
        post(code, before, false, false);
    }
}

fn key_event(
    window: &NSWindow,
    kind: NSEventType,
    code: u16,
    typed: &str,
    held: &[Modifier],
    repeats: bool,
) -> Option<Retained<NSEvent>> {
    let typed = text(typed);
    NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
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
    )
}

/// Whether the system takes one of the modifier keys for held.
pub fn holds_modifiers() -> bool {
    let all = CGEventFlags::MaskControl
        | CGEventFlags::MaskAlternate
        | CGEventFlags::MaskShift
        | CGEventFlags::MaskCommand;
    let state = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
    state.intersects(all)
}

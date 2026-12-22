//! Drives the shell for its tests: nothing appears on the screen, and the
//! keyboard of the user stays where it is. The panel is a real one, beside
//! every display, and gets real events of AppKit.

use std::path::Path;
use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::{AnyThread as _, MainThreadMarker, sel};
use objc2_app_kit::{
    NSAccessibility, NSAlertFirstButtonReturn, NSAppearance, NSAppearanceCustomization as _,
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSBitmapImageFileType,
    NSBitmapImageRep, NSButton, NSControl, NSEvent, NSEventType, NSImage, NSImageView, NSMenu,
    NSMenuItem, NSPopUpButton, NSSavePanel, NSScreen, NSTableView, NSTextField,
    NSTextInputClient as _, NSTextView, NSView, NSWindow, NSWindowDelegate as _,
};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{
    CGImage, CGWindowImageOption, CGWindowLevelForKey, CGWindowLevelKey, CGWindowListOption,
};
use objc2_foundation::{
    NSDate, NSDefaultRunLoopMode, NSDictionary, NSIndexSet, NSPoint, NSRange, NSRect, NSRunLoop,
    NSSize,
};
use viareto_ui_model::{Dialog, Icon, Key, Modifier, Signal, Surface};

use super::{controls, flags, images, list, menu, table, text, with};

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

    // The windows with a form or a list.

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

    /// Where the names of the lines of a list begin.
    pub fn name_edges(&self, surface: Surface, key: &str) -> Vec<f64> {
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

    /// Gives the control the focus.
    pub fn focus(&self, surface: Surface, key: &str) -> bool {
        match (self.front(surface), self.view(surface, key)) {
            (Some(window), Some(view)) => window.makeFirstResponder(Some(&view)),
            _ => false,
        }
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

    /// Drags a line of a list before another one.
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

    /// Chooses a file in the panel in front of the window, or cancels it.
    pub fn pick(&self, surface: Surface, file: Option<&Path>) -> bool {
        let Some((key, panel)) = self.panel(surface) else {
            return false;
        };
        super::window::picked(surface, &panel, &key, file.map(Path::to_path_buf));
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
        self.wait(Duration::from_millis(400));
        let image = image_of(&window);
        window.orderOut(None);
        window.setLevel(level);
        window.setAppearance(None);
        let image = image.ok_or_else(missing)?;
        let picture = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
        save(&picture, file)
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
        let missing = || std::io::Error::other("the picker cannot be drawn");
        let window = with(|state| state.picker.as_ref().map(|panel| panel.window.clone()))
            .ok_or_else(missing)?;
        window.setAppearance(look(dark).as_deref());
        self.wait(Duration::from_millis(50));
        let view: Retained<NSView> = window.contentView().ok_or_else(missing)?;
        let written = write(&view, file);
        window.setAppearance(None);
        written
    }
}

fn look(dark: bool) -> Option<Retained<NSAppearance>> {
    // SAFETY: both names are constants of the system.
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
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
    let bounds = view.bounds();
    let picture = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .ok_or_else(missing)?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &picture);
    save(&picture, file)
}

/// The window as it is on the screen. A program may do this with its own
/// windows without asking the user.
#[expect(
    deprecated,
    reason = "ScreenCaptureKit is a whole framework for one picture in a test"
)]
fn image_of(window: &NSWindow) -> Option<CFRetained<CGImage>> {
    objc2_core_graphics::CGWindowListCreateImage(
        // The null rectangle stands for the frame of the window.
        NSRect::new(NSPoint::new(f64::INFINITY, f64::INFINITY), NSSize::ZERO),
        CGWindowListOption::OptionIncludingWindow,
        window.windowNumber() as u32,
        CGWindowImageOption::BoundsIgnoreFraming | CGWindowImageOption::BestResolution,
    )
}

fn save(picture: &NSBitmapImageRep, file: &Path) -> std::io::Result<()> {
    let missing = || std::io::Error::other("the picture cannot be written");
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

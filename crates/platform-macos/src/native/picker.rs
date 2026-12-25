//! The picker: a panel that takes the keyboard without making Viareto the
//! active app, so that the app before it stays active when it closes.
//!
//! AppKit has no such control. It is composed of a borderless `NSPanel` with
//! the material of a popover, an `NSButton` per entry, and an `NSBox` around
//! each button that marks the one with the focus. The keys are read by the
//! panel, because a button takes the focus from the keyboard only when the
//! user switched that on for the whole system.
//!
//! Several links are a list below the entries. While the panel is open its
//! upper edge and its middle stay, so that a further link moves no entry away
//! from under the pointer.

use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSApplication, NSBackingStoreType, NSBox, NSBoxType, NSButton,
    NSCellImagePosition, NSColor, NSEvent, NSEventModifierFlags, NSEventType, NSFocusRingType,
    NSFont, NSLayoutAttribute, NSLayoutConstraint, NSLineBreakMode, NSMenu, NSPanel,
    NSPopUpMenuWindowLevel, NSScreen, NSSharingServicePicker, NSStackView, NSStackViewGravity,
    NSTextAlignment, NSTextField, NSTitlePosition, NSUserInterfaceItemIdentification as _,
    NSUserInterfaceLayoutOrientation, NSView, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL,
};
use viareto_ui_model::{
    Action, Change, Check, Content, Frame, KeyName, Modifier, Picker, PickerEntry, Shortcut, Size,
    Spot, Step, Surface, Tone,
};

use super::waiting::{self, Links};
use super::{act, flags, held, images, menu, modifiers, on_main, press, text, with};

const SURFACE: Surface = Surface::Picker;
/// The distance between the pointer and the panel. Nothing of the panel is
/// below the pointer, so the second half of a double click chooses nothing.
const GAP: f64 = 12.0;
/// How long the panel holds on to the keyboard after it has opened.
const SETTLING: Duration = Duration::from_secs(2);
/// The width of the list of the links, unless the entries need more.
const LIST: f64 = 480.0;

define_class!(
    // SAFETY: NSPanel allows subclasses to override these methods, and those
    // that get an event pass on what they do not use. The class has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct KeyPanel;

    unsafe impl NSObjectProtocol for KeyPanel {}

    impl KeyPanel {
        /// A panel without a title bar refuses the keyboard otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(becomeKeyWindow))]
        fn become_key(&self) {
            // SAFETY: the method of the superclass takes nothing.
            let () = unsafe { msg_send![super(self), becomeKeyWindow] };
            show_keyboard();
        }

        /// The app that shares a link closes a sheet right after the panel
        /// has opened, and its window takes the keyboard again. The user has
        /// not asked for that without a click.
        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            // SAFETY: the method of the superclass takes nothing.
            let () = unsafe { msg_send![super(self), resignKeyWindow] };
            show_keyboard();
            if newly_opened().is_some() && NSEvent::pressedMouseButtons() == 0 {
                on_main(|mtm| {
                    let is_ours = NSApplication::sharedApplication(mtm).keyWindow().is_some();
                    if let Some(window) = newly_opened().filter(|_| !is_ours) {
                        window.makeKeyWindow();
                    }
                });
            }
        }

        /// A link can arrive while an alert of Viareto is open.
        #[unsafe(method(worksWhenModal))]
        fn works_when_modal(&self) -> bool {
            true
        }

        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            let kind = event.r#type();
            if kind == NSEventType::FlagsChanged {
                show_held(&modifiers(event.modifierFlags()));
            }
            if kind == NSEventType::KeyDown && typed(event) {
                return;
            }
            // SAFETY: the method of the superclass with the same argument.
            let () = unsafe { msg_send![super(self), sendEvent: event] };
        }

        /// A key together with Command goes to the main menu unless the
        /// window with the keyboard takes it here. Copy in that menu would
        /// copy from a table that is open behind the picker.
        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            // SAFETY: the method of the superclass with the same argument.
            typed(event) || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        #[unsafe(method(chooseEntry:))]
        fn choose_entry(&self, button: &NSButton) {
            if let Some(key) = button.identifier() {
                press(SURFACE, &key.to_string(), held());
            }
        }

        #[unsafe(method(useAction:))]
        fn use_action(&self, button: &NSButton) {
            use_action(button);
        }

        #[unsafe(method(checkLink:))]
        fn check_link(&self, button: &NSButton) {
            if let Some(key) = button.identifier().map(|key| key.to_string())
                && let Some(check) = check(|picker| {
                    let spot = picker.find(&key.as_str().into())?;
                    let Spot::Check(at) = spot else { return None };
                    picker.check_at(at).cloned()
                })
            {
                // AppKit has a state of its own after the one for "some".
                waiting::set(button, &turn(check));
            }
        }

        #[unsafe(method(pressButton:))]
        fn press_button(&self, button: &NSButton) {
            if let Some(key) = button.identifier() {
                press(SURFACE, &key.to_string(), Vec::new());
            }
        }
    }
);

struct Cell {
    #[cfg(feature = "probe")]
    entry: PickerEntry,
    /// Marks the focus.
    around: Retained<NSBox>,
    button: Retained<NSButton>,
}

pub struct Panel {
    pub window: Retained<KeyPanel>,
    pub frame: Option<Frame>,
    /// When it came to the screen.
    opened: Option<Instant>,
    cells: Vec<Cell>,
    focus: Spot,
    /// The entry that Return chooses while the focus is in the list.
    home: usize,
    in_row: usize,
    /// What is in the panel: the part above the list, and the list.
    whole: Option<Whole>,
    /// Everything above the list.
    top: Option<Retained<NSStackView>>,
    /// What is above and below the entries. It changes with every link.
    around: Vec<Retained<NSView>>,
    links: Option<Links>,
    /// The line below the entries.
    line: Option<Retained<NSTextField>>,
    actions: Vec<Retained<NSButton>>,
}

impl Panel {
    pub fn new(mtm: MainThreadMarker) -> Panel {
        let this = KeyPanel::alloc(mtm).set_ivars(());
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(320.0, 160.0));
        // SAFETY: the designated initializer of NSPanel, with its argument
        // types.
        let window: Retained<KeyPanel> = unsafe {
            msg_send![super(this), initWithContentRect: frame,
                styleMask: NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Borderless,
                backing: NSBackingStoreType::Buffered, defer: false]
        };
        window.setLevel(NSPopUpMenuWindowLevel);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setHidesOnDeactivate(false);
        // SAFETY: this struct keeps the window.
        unsafe { window.setReleasedWhenClosed(false) };
        Panel {
            window,
            frame: None,
            opened: None,
            cells: Vec::new(),
            focus: Spot::Entry(0),
            home: 0,
            in_row: 1,
            whole: None,
            top: None,
            around: Vec::new(),
            links: None,
            line: None,
            actions: Vec::new(),
        }
    }
}

impl Panel {
    /// What the panel says while it has no keyboard and nobody has asked for
    /// it.
    fn quiet(&self) -> Option<&str> {
        let Content::Picker(picker) = &self.frame.as_ref()?.content else {
            return None;
        };
        let quiet = picker.quiet.as_deref()?;
        (!self.window.isKeyWindow()).then_some(quiet)
    }
}

/// The panel has got the keyboard or lost it.
fn show_keyboard() {
    mark_focus();
    show_held(&held());
}

#[cfg(feature = "probe")]
impl Panel {
    pub fn button(&self, name: &str) -> Option<Retained<NSButton>> {
        self.cells
            .iter()
            .find(|cell| cell.entry.label == name)
            .map(|cell| cell.button.clone())
    }

    pub fn labels(&self) -> (Vec<String>, Option<String>) {
        let labels: Vec<String> = self
            .cells
            .iter()
            .filter_map(|cell| cell.button.accessibilityLabel())
            .map(|label| label.to_string())
            .collect();
        let focus = match self.focus {
            Spot::Entry(at) => labels.get(at).cloned(),
            spot => {
                let control = self.links.as_ref().and_then(|links| links.control(spot));
                control.map(|control| control.title().to_string())
            }
        };
        (labels, focus)
    }

    pub fn links(&self) -> Option<&Links> {
        self.links.as_ref()
    }

    /// The entries as left, bottom, width and height, and the size of the
    /// panel.
    pub fn layout(&self) -> (Vec<[f64; 4]>, [f64; 2]) {
        let area = |frame: NSRect| {
            [
                frame.origin.x,
                frame.origin.y,
                frame.size.width,
                frame.size.height,
            ]
        };
        let cells = self
            .cells
            .iter()
            .map(|cell| area(cell.around.convertRect_toView(cell.around.bounds(), None)))
            .collect();
        let size = self.window.frame().size;
        (cells, [size.width, size.height])
    }

    /// How far the middle of the line is from the middle of the panel.
    pub fn line_offset(&self) -> f64 {
        let Some(line) = &self.line else {
            return f64::NAN;
        };
        let area = line.convertRect_toView(line.bounds(), None);
        area.origin.x + (area.size.width - self.window.frame().size.width) / 2.0
    }

    pub fn hint(&self) -> (String, bool) {
        let line = self
            .line
            .as_ref()
            .map(|line| line.stringValue().to_string())
            .unwrap_or_default();
        (line, self.actions.iter().any(|button| !button.isHidden()))
    }
}

/// Fills the panel while nobody sees it. AppKit loads its fonts, symbols and
/// the icons of the apps for this, and has them for the first link.
pub fn prepare(picker: &Picker, mtm: MainThreadMarker) {
    let free = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.is_none().then(|| panel.window.clone())
    });
    if let Some(window) = free {
        let screen = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1280.0, 800.0));
        fill(&window, picker, None, screen, mtm);
        window.displayIfNeeded();
    }
}

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    let Content::Picker(picker) = &frame.content else {
        return;
    };
    let Some(window) = with(|state| state.picker.as_ref().map(|panel| panel.window.clone())) else {
        return;
    };
    let before = with(|state| {
        let panel = state.picker.as_ref()?;
        let frame = panel.frame.as_ref()?;
        let Content::Picker(old) = &frame.content else {
            return None;
        };
        let key = |spot| old.key_at(spot).cloned();
        let keys = (key(panel.focus), key(Spot::Entry(panel.home)));
        Some((frame.serial, keys))
    });
    let old = before.is_some().then(|| window.frame());
    let is_quiet = picker.quiet.is_some();
    // The same frame again asks for the keyboard. A change does not: the user
    // can be at work in another window, and a program sent the link.
    let comes_forward = before
        .as_ref()
        .is_none_or(|(serial, _)| *serial == frame.serial);
    let pointer = match old {
        Some(old) => NSPoint::new(old.origin.x + old.size.width / 2.0, old.origin.y),
        None => NSEvent::mouseLocation(),
    };
    let screen = screen_at(pointer, mtm);
    let filled = fill(&window, picker, old, screen, mtm);

    // An update of the open picker keeps the focus where the user put it.
    let (had_focus, had_home) = before.map_or((None, None), |(_, keys)| keys);
    let entry = |key: &viareto_ui_model::Key| match picker.find(key) {
        Some(Spot::Entry(at)) => Some(at),
        _ => None,
    };
    let home = had_home
        .and_then(|key| entry(&key))
        .or_else(|| entry(picker.focus.as_ref()?))
        .unwrap_or_default();
    let focus = had_focus
        .and_then(|key| picker.find(&key))
        .unwrap_or(Spot::Entry(home));
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.cells = filled.cells;
            panel.around = filled.around;
            panel.in_row = filled.in_row;
            panel.line = Some(filled.line);
            panel.actions = filled.actions;
            panel.focus = focus;
            panel.home = home;
            panel.frame = Some(frame);
        }
    });
    mark_focus();
    show_held(&held());

    let size = window.frame().size;
    let corner = match old {
        Some(old) => stay(old, size, screen),
        None => place(pointer, size, screen),
    };
    #[cfg(feature = "probe")]
    if with(|state| state.hidden) {
        window.setFrameOrigin(NSPoint::new(-9000.0, -9000.0));
        window.orderFrontRegardless();
        window.displayIfNeeded();
        return;
    }
    window.setFrameOrigin(corner);
    if !comes_forward {
        window.displayIfNeeded();
        return;
    }
    window.orderFrontRegardless();
    if !is_quiet {
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.opened = Some(Instant::now());
            }
        });
        window.makeKeyWindow();
    }
    // The panel is on its way to the display before anything else happens.
    window.displayIfNeeded();
}

/// The panel, while something other than the user may take its keyboard.
fn newly_opened() -> Option<Retained<KeyPanel>> {
    with(|state| {
        let panel = state.picker.as_ref()?;
        let is_new = panel.opened?.elapsed() < SETTLING;
        is_new.then(|| panel.window.clone())
    })
}

pub fn hide(_: MainThreadMarker) {
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame = None;
        panel.opened = None;
        Some(panel.window.clone())
    });
    if let Some(window) = window {
        window.orderOut(None);
    }
}

/// The part of the display with the pointer that windows may use.
fn screen_at(pointer: NSPoint, mtm: MainThreadMarker) -> NSRect {
    let has = |frame: NSRect| {
        pointer.x >= frame.origin.x
            && pointer.x <= frame.origin.x + frame.size.width
            && pointer.y >= frame.origin.y
            && pointer.y <= frame.origin.y + frame.size.height
    };
    NSScreen::screens(mtm)
        .iter()
        .find(|screen| has(screen.frame()))
        .or_else(|| NSScreen::mainScreen(mtm))
        .map_or(
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(1280.0, 800.0)),
            |screen| screen.visibleFrame(),
        )
}

/// Below the pointer, or above it where there is no room, and inside the
/// display.
fn place(pointer: NSPoint, size: NSSize, screen: NSRect) -> NSPoint {
    let (left, bottom) = (screen.origin.x, screen.origin.y);
    let right = left + screen.size.width - size.width;
    let top = bottom + screen.size.height - size.height;
    let below = pointer.y - GAP - size.height;
    let y = if below >= bottom {
        below
    } else {
        pointer.y + GAP
    };
    NSPoint::new(
        (pointer.x - size.width / 2.0).min(right).max(left).round(),
        y.min(top).max(bottom).round(),
    )
}

/// Where the open panel goes with a new size: the upper edge and the middle
/// stay as long as the display has room.
fn stay(old: NSRect, size: NSSize, screen: NSRect) -> NSPoint {
    let (left, bottom) = (screen.origin.x, screen.origin.y);
    let right = left + screen.size.width - size.width;
    let x = old.origin.x + (old.size.width - size.width) / 2.0;
    let y = old.origin.y + old.size.height - size.height;
    NSPoint::new(x.min(right).max(left).round(), y.max(bottom).round())
}

struct Filled {
    cells: Vec<Cell>,
    around: Vec<Retained<NSView>>,
    in_row: usize,
    line: Retained<NSTextField>,
    actions: Vec<Retained<NSButton>>,
}

pub fn stack(
    orientation: NSUserInterfaceLayoutOrientation,
    spacing: f64,
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::new(), mtm);
    stack.setOrientation(orientation);
    stack.setSpacing(spacing);
    stack
}

pub fn small(string: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = NSTextField::labelWithString(&text(string), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    field
}

fn fix_width(view: &NSView, width: f64) {
    view.widthAnchor()
        .constraintEqualToConstant(width)
        .setActive(true);
}

/// Ties the edges of a view to those of the one around it.
pub fn pin(inside: &NSView, around: &NSView) {
    inside.setTranslatesAutoresizingMaskIntoConstraints(false);
    for constraint in [
        inside
            .leadingAnchor()
            .constraintEqualToAnchor(&around.leadingAnchor()),
        inside
            .trailingAnchor()
            .constraintEqualToAnchor(&around.trailingAnchor()),
        inside
            .topAnchor()
            .constraintEqualToAnchor(&around.topAnchor()),
        inside
            .bottomAnchor()
            .constraintEqualToAnchor(&around.bottomAnchor()),
    ] {
        constraint.setActive(true);
    }
}

/// The entries of the open panel, if the new ones look the same.
fn same_entries(picker: &Picker, in_row: usize) -> Option<(Retained<NSStackView>, Vec<Cell>)> {
    with(|state| {
        let panel = state.picker.as_mut()?;
        let Content::Picker(old) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let look = |picker: &Picker| (picker.icon_size, picker.show_names);
        if old.entries != picker.entries || look(old) != look(picker) || panel.in_row != in_row {
            return None;
        }
        let top = panel.top.clone()?;
        for view in panel.around.drain(..) {
            view.removeFromSuperview();
        }
        Some((top, std::mem::take(&mut panel.cells)))
    })
}

/// Puts new content into the panel. `old` is where the panel is, if it is
/// open. Then the list of the links stays the one it was, and so do the
/// entries, if they can: VoiceOver reads a new one with the focus again, and on
/// macOS 15 does not say then that a further link waits.
fn fill(
    window: &KeyPanel,
    picker: &Picker,
    old: Option<NSRect>,
    screen: NSRect,
    mtm: MainThreadMarker,
) -> Filled {
    const ROW: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Horizontal;
    const COLUMN: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Vertical;
    let icon = match picker.icon_size {
        Size::Small => 32.0,
        Size::Medium => 48.0,
        Size::Large => 64.0,
    };
    let cell_width = icon + 40.0;
    let space = screen.size.width;
    let fitting = ((space * 0.9 - 32.0) / (cell_width + 4.0)).floor();
    let in_row = (fitting.max(1.0) as usize).min(picker.entries.len().max(1));

    let width = (in_row as f64 * (cell_width + 4.0)).max(240.0);
    let kept = old.and_then(|_| same_entries(picker, in_row));
    let (content, cells) = kept.unwrap_or_else(|| {
        let content = stack(COLUMN, 8.0, mtm);
        content.setAlignment(NSLayoutAttribute::CenterX);
        let mut cells = Vec::with_capacity(picker.entries.len());
        for entries in picker.entries.chunks(in_row) {
            let row = stack(ROW, 4.0, mtm);
            for entry in entries {
                let cell = cell(window, entry, picker, icon, cell_width, mtm);
                row.addArrangedSubview(&cell.around);
                cells.push(cell);
            }
            content.addArrangedSubview(&row);
        }
        (content, cells)
    });
    let mut around: Vec<Retained<NSView>> = Vec::with_capacity(2);
    if let Some(link) = &picker.link {
        let view = small(link, mtm);
        view.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        view.setToolTip(Some(&text(link)));
        view.widthAnchor()
            .constraintLessThanOrEqualToConstant(width.max(320.0))
            .setActive(true);
        content.insertArrangedSubview_atIndex(&view, 0);
        around.push(view.into_super().into_super());
    }

    let foot = stack(ROW, 6.0, mtm);
    let line = small(" ", mtm);
    line.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    line.setAlignment(NSTextAlignment::Center);
    foot.addView_inGravity(&line, NSStackViewGravity::Center);
    let actions: Vec<_> = picker
        .actions
        .iter()
        .map(|action| {
            let button = action_button(window, action, mtm);
            foot.addView_inGravity(&button, NSStackViewGravity::Center);
            button
        })
        .collect();
    // Room for the longest text that can stand here.
    let longest = picker
        .held
        .iter()
        .map(|held| held.label.as_str())
        .chain(picker.note.as_ref().map(|(_, note)| note.as_str()))
        .chain(picker.quiet.as_deref())
        .map(|words| small(words, mtm).fittingSize().width)
        .fold(0.0, f64::max);
    fix_width(&line, (longest + 4.0).min(width.max(320.0)));
    // The room of the buttons stays while they are hidden, so the panel does
    // not change its size under the pointer. The line is in the middle of it.
    let room = foot.fittingSize();
    foot.setDetachesHiddenViews(true);
    fix_width(&foot, room.width);
    foot.heightAnchor()
        .constraintEqualToConstant(room.height)
        .setActive(true);
    content.addArrangedSubview(&foot);
    around.push(foot.into_super());
    show_parts(window, picker, &content, width, old, screen, mtm);
    Filled {
        cells,
        around,
        in_row,
        line,
        actions,
    }
}

/// Puts what is above the list into the panel, and brings the list up to date.
fn show_parts(
    window: &KeyPanel,
    picker: &Picker,
    top: &Retained<NSStackView>,
    width: f64,
    old: Option<NSRect>,
    screen: NSRect,
    mtm: MainThreadMarker,
) {
    let kept = with(|state| {
        let panel = state.picker.as_mut()?;
        let above = panel.top.replace(top.clone());
        Some((panel.whole.take(), above, panel.links.take()))
    });
    let (whole, above, links) = kept.unwrap_or_default();
    let width = if picker.waiting.is_some() {
        width.max(LIST.min(screen.size.width * 0.9))
    } else {
        width
    };
    window.setTitle(&text(&picker.label));
    window.setAccessibilityLabel(Some(&text(&picker.label)));

    let whole = whole.filter(|_| old.is_some());
    let whole = whole.unwrap_or_else(|| Whole::new(window, mtm));
    if above.as_ref() != Some(top) {
        if let Some(above) = above {
            above.removeFromSuperview();
        }
        whole.view.insertArrangedSubview_atIndex(top, 0);
    }
    let links = match (&picker.waiting, links.filter(|_| old.is_some())) {
        (Some(waiting), Some(mut links)) => {
            links.update(window, waiting, mtm);
            Some(links)
        }
        (Some(waiting), None) => {
            let links = Links::new(window, waiting, width, mtm);
            whole.view.addArrangedSubview(&links.view);
            whole.fit(width, true);
            Some(links)
        }
        (None, links) => {
            if let Some(links) = links {
                links.view.removeFromSuperview();
            }
            whole.fit(width, false);
            None
        }
    };
    let mut size = window
        .contentView()
        .map_or(NSSize::ZERO, |view| view.fittingSize());
    if let Some(links) = &links {
        // The entries stay where they are, and the list gets what is left.
        // Its display can be gone.
        let top = old.map(|old| old.origin.y + old.size.height - screen.origin.y);
        let room = top
            .filter(|top| (0.0..=screen.size.height).contains(top))
            .unwrap_or(screen.size.height - 2.0 * GAP);
        if size.height > room
            && let Some(view) = window.contentView()
        {
            links.shrink(size.height - room);
            size = view.fittingSize();
        }
    }
    window.setContentSize(size);
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.whole = Some(whole);
            panel.links = links;
        }
    });
}

/// The stack with everything in the panel.
struct Whole {
    view: Retained<NSStackView>,
    width: Retained<NSLayoutConstraint>,
}

impl Whole {
    /// Takes the place of what is in the panel.
    fn new(window: &KeyPanel, mtm: MainThreadMarker) -> Whole {
        let view = stack(NSUserInterfaceLayoutOrientation::Vertical, 8.0, mtm);
        view.setAlignment(NSLayoutAttribute::CenterX);
        let width = view
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(0.0);
        width.setActive(true);

        let back = NSVisualEffectView::new(mtm);
        back.setMaterial(NSVisualEffectMaterial::Popover);
        back.setState(NSVisualEffectState::Active);
        // The shadow of the window takes this shape too. It stays a rectangle
        // when only a layer is round.
        back.setMaskImage(Some(&images::round(14.0)));
        back.addSubview(&view);
        pin(&view, &back);
        window.setContentView(Some(&back));
        Whole { view, width }
    }

    fn fit(&self, width: f64, has_links: bool) {
        // Centered rows ignore the insets at the sides.
        self.width.setConstant(width + 32.0);
        self.view.setEdgeInsets(NSEdgeInsets {
            top: 14.0,
            left: 16.0,
            bottom: if has_links { 14.0 } else { 10.0 },
            right: 16.0,
        });
    }
}

fn cell(
    window: &KeyPanel,
    entry: &PickerEntry,
    picker: &Picker,
    size: f64,
    width: f64,
    mtm: MainThreadMarker,
) -> Cell {
    // SAFETY: the panel lives as long as the program and has the method.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(
            &text(&entry.name),
            Some(window),
            Some(sel!(chooseEntry:)),
            mtm,
        )
    };
    button.setIdentifier(Some(&text(entry.key.as_str())));
    button.setAccessibilityLabel(Some(&text(&entry.label)));
    button.setToolTip(Some(&text(&entry.label)));
    button.setBordered(false);
    button.setFocusRingType(NSFocusRingType::None);
    button.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    let mut image = images::image(&entry.icon, size);
    if let Some(badge) = &entry.badge {
        image = image.map(|image| images::with_badge(image, badge));
    }
    button.setImage(image.as_deref());
    button.setImagePosition(if picker.show_names {
        NSCellImagePosition::ImageAbove
    } else {
        NSCellImagePosition::ImageOnly
    });
    fix_width(&button, width - 8.0);
    if !entry.menu.is_empty()
        && let Some(delegate) = with(|state| state.delegate.clone())
    {
        let context = NSMenu::new(mtm);
        context.setAutoenablesItems(false);
        menu::fill(&context, &entry.menu, SURFACE, &delegate, mtm);
        // SAFETY: a view keeps its menu.
        unsafe { button.setMenu(Some(&context)) };
    }

    let keys = entry.keys();
    // Without it the tooltip is the help, and that is the name once more.
    button.setAccessibilityHelp(Some(&text(&keys.join(", "))));
    let inside = stack(NSUserInterfaceLayoutOrientation::Vertical, 2.0, mtm);
    inside.setAlignment(NSLayoutAttribute::CenterX);
    inside.setEdgeInsets(NSEdgeInsets {
        top: 6.0,
        left: 4.0,
        bottom: 4.0,
        right: 4.0,
    });
    inside.addArrangedSubview(&button);
    let hint = small(&keys.join("  "), mtm);
    // The screen reader has the keys already.
    hint.setAccessibilityElement(false);
    inside.addArrangedSubview(&hint);

    let around = NSBox::new(mtm);
    around.setBoxType(NSBoxType::Custom);
    around.setTitlePosition(NSTitlePosition::NoTitle);
    around.setCornerRadius(8.0);
    around.setBorderWidth(2.0);
    around.setBorderColor(&NSColor::clearColor());
    around.setContentViewMargins(NSSize::new(0.0, 0.0));
    around.setContentView(Some(&inside));
    // A box does not take its size from what is in it.
    pin(&inside, &around);
    Cell {
        #[cfg(feature = "probe")]
        entry: entry.clone(),
        around,
        button,
    }
}

fn action_button(
    window: &KeyPanel,
    action: &viareto_ui_model::PickerAction,
    mtm: MainThreadMarker,
) -> Retained<NSButton> {
    let label = text(&action.button.label);
    // SAFETY: the panel lives as long as the program and has the method.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(&label, Some(window), Some(sel!(useAction:)), mtm)
    };
    button.setIdentifier(Some(&text(action.button.key.as_str())));
    button.setAccessibilityLabel(Some(&label));
    button.setToolTip(Some(&label));
    button.setEnabled(action.button.enabled);
    if let Some(icon) = &action.button.icon {
        button.setImage(images::image(icon, images::MENU).as_deref());
        button.setImagePosition(NSCellImagePosition::ImageOnly);
    }
    button
}

/// Marks the entry with the focus, for the eye and for the screen reader.
fn mark_focus() {
    let marked = with(|state| {
        let panel = state.picker.as_ref()?;
        let is_quiet = panel.quiet().is_some();
        let cells: Vec<_> = panel
            .cells
            .iter()
            .map(|cell| (cell.around.clone(), cell.button.clone()))
            .collect();
        let control = match panel.focus {
            Spot::Entry(at) => cells.get(at).map(|(_, button)| button.clone()),
            spot => panel.links.as_ref()?.control(spot).cloned(),
        };
        let window = panel.window.clone();
        Some((window, cells, panel.focus, panel.home, control, is_quiet))
    });
    let Some((window, cells, focus, home, control, is_quiet)) = marked else {
        return;
    };
    for (index, (around, _)) in cells.iter().enumerate() {
        let has_focus = focus == Spot::Entry(index) && !is_quiet;
        // Return chooses this one from the list too.
        let is_next = home == index && matches!(focus, Spot::Check(_)) && !is_quiet;
        let is_next = has_focus || is_next;
        let border = if has_focus {
            NSColor::controlAccentColor()
        } else {
            NSColor::clearColor()
        };
        let back = if is_next {
            NSColor::unemphasizedSelectedContentBackgroundColor()
        } else {
            NSColor::clearColor()
        };
        around.setBorderColor(&border);
        around.setFillColor(&back);
    }
    if let Some(control) = control {
        window.makeFirstResponder(Some(&control));
    }
}

/// A check box of the open picker.
fn check(find: impl FnOnce(&Picker) -> Option<Check>) -> Option<Check> {
    with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        find(picker)
    })
}

/// The user has turned a check box. The one for all links that stands for
/// some of them turns on. Returns how it is now.
fn turn(mut check: Check) -> Check {
    let on = check.on != Some(true);
    act(
        SURFACE,
        Action::Used(check.key.clone(), Change::Switched(on)),
    );
    check.on = Some(on);
    check
}

/// Says what the held keys do, and shows the buttons that belong to them.
fn show_held(held: &[Modifier]) {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let active = picker
            .held
            .iter()
            .find(|description| held.contains(&description.modifier));
        let (tone, words) = match (active, panel.quiet(), &picker.note) {
            (Some(active), _, _) => (Tone::Secondary, active.label.clone()),
            (None, Some(quiet), _) => (Tone::Secondary, quiet.to_owned()),
            (None, None, Some((tone, note))) => (*tone, note.clone()),
            (None, None, None) => (Tone::Secondary, " ".to_owned()),
        };
        // Without a key that shows the buttons they are always there.
        let always = !picker.held.iter().any(|held| held.shows_actions);
        let actions = always || active.is_some_and(|active| active.shows_actions);
        Some((
            panel.line.clone()?,
            tone,
            words,
            panel.actions.clone(),
            actions,
        ))
    });
    if let Some((line, tone, words, buttons, actions)) = shown {
        line.setStringValue(&text(&words));
        line.setTextColor(Some(&images::color(tone)));
        for button in buttons {
            button.setHidden(!actions);
        }
    }
}

/// What a key means in the picker.
#[derive(Debug, Eq, PartialEq)]
enum Meaning {
    Close,
    Move(Step),
    /// Return.
    ChooseFocused,
    /// The space bar.
    UseFocused,
    Choose(usize),
    Action(usize),
    /// A button below the list.
    Button(usize),
    CheckAll,
}

/// The digits of the upper row by the place of the key. On some keyboards,
/// such as the Czech and the French one, that row types digits only together
/// with Shift.
fn digit_of(key: u16) -> Option<char> {
    const ROW: [u16; 9] = [18, 19, 20, 21, 23, 22, 26, 28, 25];
    ROW.iter()
        .position(|code| *code == key)
        .and_then(|index| char::from_digit(index as u32 + 1, 10))
}

/// `typed` is what the key types without the modifiers, `latin` the same on
/// a Latin keyboard layout.
fn meaning(
    code: u16,
    typed: Option<char>,
    latin: Option<char>,
    held: NSEventModifierFlags,
    picker: &Picker,
) -> Option<Meaning> {
    let shift = held.contains(NSEventModifierFlags::Shift);
    match code {
        53 => return Some(Meaning::Close),
        36 | 76 => return Some(Meaning::ChooseFocused),
        49 => return Some(Meaning::UseFocused),
        48 if shift => return Some(Meaning::Move(Step::Previous)),
        48 => return Some(Meaning::Move(Step::Next)),
        123 => return Some(Meaning::Move(Step::Left)),
        124 => return Some(Meaning::Move(Step::Right)),
        126 => return Some(Meaning::Move(Step::Up)),
        125 => return Some(Meaning::Move(Step::Down)),
        _ => {}
    }
    let lower = |key: Option<char>| key.and_then(|key| key.to_lowercase().next());
    let candidates = [lower(typed), lower(latin)];
    let is = |wanted: char| {
        let wanted = lower(Some(wanted));
        candidates.contains(&wanted)
    };
    let is_pressed = |shortcut: &Shortcut| {
        let is_key = match shortcut.key {
            KeyName::Character(key) => is(key),
            KeyName::Backspace => code == 51,
            _ => false,
        };
        is_key && held_only(held) == flags(&shortcut.modifiers)
    };
    let action = picker
        .actions
        .iter()
        .position(|action| action.button.shortcut.as_ref().is_some_and(is_pressed));
    if let Some(action) = action {
        return Some(Meaning::Action(action));
    }
    if let Some(waiting) = &picker.waiting {
        let button = waiting
            .buttons
            .iter()
            .position(|button| button.shortcut.as_ref().is_some_and(is_pressed));
        if let Some(button) = button {
            return Some(Meaning::Button(button));
        }
        if is_pressed(&Shortcut::new(
            &[Modifier::Command],
            KeyName::Character('a'),
        )) {
            return Some(Meaning::CheckAll);
        }
    }
    // A letter of the user goes before the place of a digit key.
    let entry = |matches: &dyn Fn(&PickerEntry) -> bool| {
        picker.entries.iter().position(matches).map(Meaning::Choose)
    };
    entry(&|entry| entry.letter.is_some_and(is))
        .or_else(|| entry(&|entry| entry.digit.is_some_and(is)))
        .or_else(|| {
            let digit = digit_of(code)?;
            entry(&|entry| entry.digit == Some(digit))
        })
}

/// Without Caps Lock and the like.
fn held_only(held: NSEventModifierFlags) -> NSEventModifierFlags {
    flags(&modifiers(held))
}

fn first(characters: Option<Retained<NSString>>) -> Option<char> {
    characters?.to_string().chars().next()
}

/// A key was pressed. Returns whether the picker used it.
fn typed(event: &NSEvent) -> bool {
    let held = event.modifierFlags();
    let characters = first(event.charactersIgnoringModifiers());
    let latin = first(event.charactersByApplyingModifiers(NSEventModifierFlags::Command));
    let code = event.keyCode();
    let used = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let meaning = meaning(code, characters, latin, held, picker)?;
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        Some(match (meaning, panel.focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Move(step), focus) => {
                let to = picker.step(focus, step, panel.in_row, panel.home);
                Some(Doing::Go(to))
            }
            (Meaning::Choose(index), _) => press(Spot::Entry(index)),
            (Meaning::Button(index), _) => press(Spot::Button(index)),
            (Meaning::Action(index), _) => panel.actions.get(index).cloned().map(Doing::Act),
            (Meaning::CheckAll, _) => picker.check_at(0).cloned().map(|mut all| {
                all.on = Some(false);
                Doing::Turn(all)
            }),
            (Meaning::UseFocused, Spot::Check(at)) => picker.check_at(at).cloned().map(Doing::Turn),
            // The links are checked, and Return opens them.
            (Meaning::ChooseFocused, Spot::Check(_)) => press(Spot::Entry(panel.home)),
            (Meaning::ChooseFocused | Meaning::UseFocused, spot) => press(spot),
        })
    });
    let Some(doing) = used else {
        return false;
    };
    match doing {
        Some(Doing::Go(spot)) => {
            with(|state| {
                if let Some(panel) = &mut state.picker {
                    panel.focus = spot;
                    if let Spot::Entry(at) = spot {
                        panel.home = at;
                    }
                }
            });
            mark_focus();
        }
        // A key that is held down chooses once, not in the next question too.
        _ if event.isARepeat() => {}
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Press(key)) => press(SURFACE, key.as_str(), modifiers(held)),
        Some(Doing::Act(button)) => use_action(&button),
        Some(Doing::Turn(check)) => {
            turn(check);
        }
        None => {}
    }
    true
}

/// What the picker does for a key.
enum Doing {
    Close,
    Go(Spot),
    Press(viareto_ui_model::Key),
    Act(Retained<NSButton>),
    Turn(Check),
}

fn use_action(button: &NSButton) {
    let Some(key) = button.identifier() else {
        return;
    };
    let key = key.to_string();
    let share = with(|state| {
        let panel = state.picker.as_ref()?;
        let Content::Picker(picker) = &panel.frame.as_ref()?.content else {
            return None;
        };
        let action = picker
            .actions
            .iter()
            .find(|action| action.button.key.as_str() == key)?;
        action.share.clone()
    });
    if let Some(links) = share {
        let links: Vec<Retained<AnyObject>> = links
            .iter()
            .filter_map(|link| NSURL::URLWithString(&text(link)))
            .map(|link| Retained::<AnyObject>::from(Retained::into_super(link)))
            .collect();
        // SAFETY: the array has links only, which the picker takes.
        let picker = unsafe {
            NSSharingServicePicker::initWithItems(
                NSSharingServicePicker::alloc(),
                &NSArray::from_retained_slice(&links),
            )
        };
        picker.showRelativeToRect_ofView_preferredEdge(button.bounds(), button, NSRectEdge::MinY);
    }
    press(SURFACE, &key, held());
}

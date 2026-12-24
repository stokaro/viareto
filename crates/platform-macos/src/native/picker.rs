//! The picker: a panel that takes the keyboard without making Viareto the
//! active app, so that the app before it stays active when it closes.
//!
//! AppKit has no such control. It is composed of a borderless `NSPanel` with
//! the material of a popover, an `NSButton` per entry, and an `NSBox` around
//! each button that marks the one with the focus. The keys are read by the
//! panel, because a button takes the focus from the keyboard only when the
//! user switched that on for the whole system.

use std::time::{Duration, Instant};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{AnyThread as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSApplication, NSBackingStoreType, NSBox, NSBoxType, NSButton,
    NSCellImagePosition, NSColor, NSEvent, NSEventModifierFlags, NSEventType, NSFocusRingType,
    NSFont, NSLayoutAttribute, NSLineBreakMode, NSMenu, NSPanel, NSPopUpMenuWindowLevel, NSScreen,
    NSSharingServicePicker, NSStackView, NSTextAlignment, NSTextField, NSTitlePosition,
    NSUserInterfaceItemIdentification as _, NSUserInterfaceLayoutOrientation, NSView,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindowCollectionBehavior,
    NSWindowStyleMask,
};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL,
};
use viareto_ui_model::{
    Action, Content, Frame, KeyName, Modifier, Picker, PickerEntry, Shortcut, Size, Surface, Tone,
};

use super::{act, flags, held, images, menu, modifiers, on_main, press, text, with};

const SURFACE: Surface = Surface::Picker;
/// The distance between the pointer and the panel. Nothing of the panel is
/// below the pointer, so the second half of a double click chooses nothing.
const GAP: f64 = 12.0;
/// How long the panel holds on to the keyboard after it has opened.
const SETTLING: Duration = Duration::from_secs(2);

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

        /// The app that shares a link closes a sheet right after the panel
        /// has opened, and its window takes the keyboard again. The user has
        /// not asked for that without a click.
        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            // SAFETY: the method of the superclass takes nothing.
            let () = unsafe { msg_send![super(self), resignKeyWindow] };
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
    }
);

struct Cell {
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
    focus: usize,
    in_row: usize,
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
            focus: 0,
            in_row: 1,
            line: None,
            actions: Vec::new(),
        }
    }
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
        let focus = labels.get(self.focus).cloned();
        (labels, focus)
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
        fill(&window, picker, 1280.0, mtm);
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
    let was_open = with(|state| {
        state
            .picker
            .as_ref()
            .is_some_and(|panel| panel.frame.is_some())
    });
    let pointer = NSEvent::mouseLocation();
    let screen = screen_at(pointer, mtm);
    let filled = fill(&window, picker, screen.size.width, mtm);

    let had_focus = with(|state| {
        let panel = state.picker.as_ref()?;
        Some(panel.cells.get(panel.focus)?.entry.key.clone())
    });
    // An update of the open picker keeps the focus where the user put it.
    let wanted = had_focus.filter(|_| was_open).or(picker.focus.clone());
    let focus = wanted
        .and_then(|key| filled.cells.iter().position(|cell| cell.entry.key == key))
        .unwrap_or_default();
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.cells = filled.cells;
            panel.in_row = filled.in_row;
            panel.line = Some(filled.line);
            panel.actions = filled.actions;
            panel.focus = focus;
            panel.frame = Some(frame);
        }
    });
    mark_focus();
    show_held(&held());

    let size = window.frame().size;
    let corner = if was_open {
        // The upper edge stays when the height changes.
        let old = window.frame();
        old.origin
    } else {
        place(pointer, size, screen)
    };
    #[cfg(feature = "probe")]
    if with(|state| state.hidden) {
        window.setFrameOrigin(NSPoint::new(-9000.0, -9000.0));
        window.orderFrontRegardless();
        window.displayIfNeeded();
        return;
    }
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.opened = Some(Instant::now());
        }
    });
    window.setFrameOrigin(corner);
    window.orderFrontRegardless();
    window.makeKeyWindow();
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

struct Filled {
    cells: Vec<Cell>,
    in_row: usize,
    line: Retained<NSTextField>,
    actions: Vec<Retained<NSButton>>,
}

fn stack(
    orientation: NSUserInterfaceLayoutOrientation,
    spacing: f64,
    mtm: MainThreadMarker,
) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::new(), mtm);
    stack.setOrientation(orientation);
    stack.setSpacing(spacing);
    stack
}

fn small(string: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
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
fn pin(inside: &NSView, around: &NSView) {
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

/// Puts new content into the panel.
fn fill(window: &KeyPanel, picker: &Picker, space: f64, mtm: MainThreadMarker) -> Filled {
    const ROW: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Horizontal;
    const COLUMN: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Vertical;
    let icon = match picker.icon_size {
        Size::Small => 32.0,
        Size::Medium => 48.0,
        Size::Large => 64.0,
    };
    let cell_width = icon + 40.0;
    let fitting = ((space * 0.9 - 32.0) / (cell_width + 4.0)).floor();
    let in_row = (fitting.max(1.0) as usize).min(picker.entries.len().max(1));

    let content = stack(COLUMN, 8.0, mtm);
    content.setAlignment(NSLayoutAttribute::CenterX);
    let width = (in_row as f64 * (cell_width + 4.0)).max(240.0);
    // Centered rows ignore the insets at the sides.
    content
        .widthAnchor()
        .constraintGreaterThanOrEqualToConstant(width + 32.0)
        .setActive(true);
    if let Some(link) = &picker.link {
        let view = small(link, mtm);
        view.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        view.setToolTip(Some(&text(link)));
        view.widthAnchor()
            .constraintLessThanOrEqualToConstant(width.max(320.0))
            .setActive(true);
        content.addArrangedSubview(&view);
    }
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

    let foot = stack(ROW, 6.0, mtm);
    // The buttons keep their room while they are hidden, so the panel does
    // not change its size under the pointer.
    foot.setDetachesHiddenViews(false);
    let line = small(" ", mtm);
    line.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    line.setAlignment(NSTextAlignment::Center);
    foot.addArrangedSubview(&line);
    let actions: Vec<_> = picker
        .actions
        .iter()
        .map(|action| {
            let button = action_button(window, action, mtm);
            foot.addArrangedSubview(&button);
            button
        })
        .collect();
    // Room for the longest text that can stand here.
    let longest = picker
        .held
        .iter()
        .map(|held| held.label.as_str())
        .chain(picker.note.as_ref().map(|(_, note)| note.as_str()))
        .map(|words| small(words, mtm).fittingSize().width)
        .fold(0.0, f64::max);
    fix_width(&line, (longest + 4.0).min(width.max(320.0)));
    content.addArrangedSubview(&foot);
    content.setEdgeInsets(NSEdgeInsets {
        top: 14.0,
        left: 16.0,
        bottom: 10.0,
        right: 16.0,
    });

    let back = NSVisualEffectView::new(mtm);
    back.setMaterial(NSVisualEffectMaterial::Popover);
    back.setState(NSVisualEffectState::Active);
    // The shadow of the window takes this shape too. It stays a rectangle when
    // only a layer is round.
    back.setMaskImage(Some(&images::round(14.0)));
    back.addSubview(&content);
    pin(&content, &back);
    let size = content.fittingSize();
    window.setTitle(&text(&picker.label));
    window.setAccessibilityLabel(Some(&text(&picker.label)));
    window.setContentView(Some(&back));
    window.setContentSize(size);
    Filled {
        cells,
        in_row,
        line,
        actions,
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

    let keys: Vec<String> = entry
        .digit
        .into_iter()
        .chain(entry.letter)
        .map(|key| key.to_uppercase().to_string())
        .collect();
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
    // The screen reader has the name already.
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
    let (window, cells, focus) = with(|state| {
        let panel = state.picker.as_ref();
        (
            panel.map(|panel| panel.window.clone()),
            panel
                .iter()
                .flat_map(|panel| &panel.cells)
                .map(|cell| (cell.around.clone(), cell.button.clone()))
                .collect::<Vec<_>>(),
            panel.map_or(0, |panel| panel.focus),
        )
    });
    for (index, (around, button)) in cells.iter().enumerate() {
        let has_focus = index == focus;
        if has_focus {
            around.setBorderColor(&NSColor::controlAccentColor());
            around.setFillColor(&NSColor::unemphasizedSelectedContentBackgroundColor());
            if let Some(window) = &window {
                window.makeFirstResponder(Some(button));
            }
        } else {
            around.setBorderColor(&NSColor::clearColor());
            around.setFillColor(&NSColor::clearColor());
        }
    }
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
        let (tone, words) = match (active, &picker.note) {
            (Some(active), _) => (Tone::Secondary, active.label.clone()),
            (None, Some((tone, note))) => (*tone, note.clone()),
            (None, None) => (Tone::Secondary, " ".to_owned()),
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
    Move(isize),
    Row(isize),
    ChooseFocused,
    Choose(usize),
    Action(usize),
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
        36 | 76 | 49 => return Some(Meaning::ChooseFocused),
        48 => return Some(Meaning::Move(if shift { -1 } else { 1 })),
        123 => return Some(Meaning::Move(-1)),
        124 => return Some(Meaning::Move(1)),
        126 => return Some(Meaning::Row(-1)),
        125 => return Some(Meaning::Row(1)),
        _ => {}
    }
    let lower = |key: Option<char>| key.and_then(|key| key.to_lowercase().next());
    let candidates = [lower(typed), lower(latin)];
    let is = |wanted: char| {
        let wanted = lower(Some(wanted));
        candidates.contains(&wanted)
    };
    let action = picker.actions.iter().position(|action| {
        matches!(&action.button.shortcut,
            Some(Shortcut { modifiers, key: KeyName::Character(key) })
                if is(*key) && held_only(held) == flags(modifiers))
    });
    if let Some(action) = action {
        return Some(Meaning::Action(action));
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
        let key = |index: usize| panel.cells.get(index).map(|cell| cell.entry.key.clone());
        Some(match meaning {
            Meaning::Choose(index) => (Meaning::Choose(index), key(index), None),
            Meaning::ChooseFocused => (Meaning::ChooseFocused, key(panel.focus), None),
            Meaning::Action(index) => {
                let button = panel.actions.get(index).cloned();
                (Meaning::Action(index), None, button)
            }
            other => (other, None, None),
        })
    });
    let Some((meaning, key, button)) = used else {
        return false;
    };
    match meaning {
        // A key that is held down chooses once, not in the next question too.
        Meaning::Choose(_) | Meaning::ChooseFocused | Meaning::Action(_) | Meaning::Close
            if event.isARepeat() => {}
        Meaning::Close => act(SURFACE, Action::Dismissed),
        Meaning::Choose(_) | Meaning::ChooseFocused => {
            if let Some(key) = key {
                press(SURFACE, key.as_str(), modifiers(held));
            }
        }
        Meaning::Action(_) => {
            if let Some(button) = button {
                use_action(&button);
            }
        }
        Meaning::Move(step) => move_focus(step),
        Meaning::Row(step) => {
            let in_row = with(|state| state.picker.as_ref().map_or(1, |panel| panel.in_row));
            move_focus(step * in_row.cast_signed());
        }
    }
    true
}

/// Moves the focus. A step to the side goes around at the ends, one to
/// another row does not.
fn move_focus(step: isize) {
    with(|state| {
        let Some(panel) = &mut state.picker else {
            return;
        };
        let count = panel.cells.len().cast_signed();
        if count == 0 {
            return;
        }
        let to = panel.focus.cast_signed() + step;
        if step.abs() == 1 {
            panel.focus = to.rem_euclid(count).cast_unsigned();
        } else if (0..count).contains(&to) {
            panel.focus = to.cast_unsigned();
        }
    });
    mark_focus();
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

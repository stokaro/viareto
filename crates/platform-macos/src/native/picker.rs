//! The picker: a panel that takes the keyboard without making Viareto the
//! active app, so that the app before it stays active when it closes.
//!
//! AppKit has no such control. It is composed of a borderless `NSPanel` with
//! a system glass background, an `NSButton` per entry, and an `NSBox` around
//! each button for the highlight. The keys are read by the
//! panel, because a button takes the focus from the keyboard only when the
//! user switched that on for the whole system. A key that belongs to nothing
//! else goes into the search field, wherever the focus is.
//!
//! The panel opens unmarked with the pointer in an empty corner. Even on
//! a crowded screen, another click in place chooses nothing.
//!
//! Several links are a list below the entries. While the panel is open its
//! upper edge and its middle stay, so that a further link moves no entry away
//! from under the pointer.

use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAccessibility as _, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSCellImagePosition,
    NSColor, NSEvent, NSEventModifierFlags, NSEventType, NSFont, NSGlassEffectView,
    NSGlassEffectViewStyle, NSImage, NSImageSymbolConfiguration, NSLayoutAttribute,
    NSLayoutConstraint, NSLayoutPriorityDefaultHigh, NSLineBreakMode, NSPanel,
    NSPopUpMenuWindowLevel, NSPopover, NSResponder, NSScreen, NSSearchField, NSSharingService,
    NSSharingServicePicker, NSSharingServicePickerDelegate, NSStackView, NSStackViewGravity,
    NSTextAlignment, NSTextField, NSTextInputClient, NSTextView, NSTrackingArea,
    NSTrackingAreaOptions, NSUserInterfaceItemIdentification as _,
    NSUserInterfaceLayoutOrientation, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial,
    NSVisualEffectState, NSVisualEffectView, NSWindowAnimationBehavior, NSWindowCollectionBehavior,
    NSWindowStyleMask, NSWorkspace,
};
use objc2_core_foundation::{CFRetained, CFRunLoop, CFRunLoopTimer, kCFRunLoopCommonModes};
use objc2_foundation::{
    NSArray, NSEdgeInsets, NSPoint, NSRange, NSRect, NSRectEdge, NSSize, NSString, NSURL,
};
use viareto_ui_model::{
    Action, Area, Change, Check, Code, Content, Frame, Key, KeyName, Layout, Modifier, Opening,
    Picker, PickerEntry, Point, Serial, Shortcut, Spot, Step, Surface,
};

use super::choices::Choices;
use super::controls::prepare_search;
use super::link::{self, LinkLine};
use super::waiting::{self, Links};
use super::{act, flags, held, images, modifiers, on_main, press, text, with};

const SURFACE: Surface = Surface::Picker;
const ESCAPE: u16 = 53;
/// How far the pointer may move between the clicks of a double click. AppKit
/// tells only the time.
const SLIP: f64 = 4.0;
/// Space for a readable address between the two pairs of link buttons.
const NARROWEST: f64 = 368.0;
/// The width of the list of links, unless the entries need more.
const LIST: f64 = 480.0;
/// Leave the six-point opening position clear of the buttons on every side.
const MARGIN: f64 = 8.0;
/// Where the words of a check box begin.
const BESIDE_BOX: f64 = 20.0;
pub const ROW: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Horizontal;
pub const COLUMN: NSUserInterfaceLayoutOrientation = NSUserInterfaceLayoutOrientation::Vertical;

define_class!(
    // SAFETY: NSPanel allows subclasses to override these methods, and those
    // that get an event pass on what they do not use. The class has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct KeyPanel;

    unsafe impl NSObjectProtocol for KeyPanel {}

    // SAFETY: AppKit reports the choice to the panel on its main thread.
    unsafe impl NSSharingServicePickerDelegate for KeyPanel {
        #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
        fn finished_sharing(&self, picker: &NSSharingServicePicker, _: Option<&NSSharingService>) {
            let closed = with(|state| {
                state.picker.as_mut()?.sharing.take_if(|shown| **shown == *picker)
            });
            if closed.is_some() && !self.isKeyWindow() {
                check_keyboard();
            }
        }
    }

    impl KeyPanel {
        /// A panel without a title bar refuses the keyboard otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            !self.ignoresMouseEvents()
        }

        #[unsafe(method(becomeKeyWindow))]
        fn become_key(&self) {
            // SAFETY: the method of the superclass takes nothing.
            let () = unsafe { msg_send![super(self), becomeKeyWindow] };
            with(|state| {
                if let Some(panel) = &mut state.picker {
                    panel.lost_key = None;
                }
            });
            show_keyboard();
        }

        #[unsafe(method(resignKeyWindow))]
        fn resign_key(&self) {
            // SAFETY: the method of the superclass takes nothing.
            let () = unsafe { msg_send![super(self), resignKeyWindow] };
            check_keyboard();
        }

        /// AppKit can deliver Escape as a responder command instead of a
        /// key event. Both paths close the innermost interaction first.
        #[unsafe(method(cancelOperation:))]
        fn cancel_operation(&self, _: Option<&AnyObject>) {
            handle_key(ESCAPE, [None; 2], NSEventModifierFlags::empty(), false);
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
            if kind == NSEventType::LeftMouseDown && ignore_click(NSEvent::mouseLocation()) {
                return;
            }
            if kind == NSEventType::KeyDown {
                if typed(event) {
                    return;
                }
                // The field gets the key that the user has pressed for it.
                find(event);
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

        /// The app in front is another one, and only a tracking area hears of
        /// the pointer then.
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            pointed(Some(event.locationInWindow()));
        }

        #[unsafe(method(mouseEntered:))]
        fn mouse_entered(&self, event: &NSEvent) {
            pointed(Some(event.locationInWindow()));
        }

        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _: &NSEvent) {
            pointed(None);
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

        #[unsafe(method(checkAlways:))]
        fn check_always(&self, button: &NSButton) {
            if let Some(check) = check(|picker| Some(picker.always.as_ref()?.check.clone())) {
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

pub struct Panel {
    pub window: Retained<KeyPanel>,
    pub frame: Option<Frame>,
    /// Only the current fade can change the opacity or hide the shared panel.
    fading: Option<Fade>,
    /// The frame that lost the keyboard, until AppKit settles the new focus.
    lost_key: Option<Serial>,
    /// The share menu may temporarily take the panel's keyboard.
    sharing: Option<Retained<NSSharingServicePicker>>,
    /// Where the pointer was then.
    opening: Option<Opening>,
    /// The user has moved the pointer since then.
    has_moved: bool,
    /// An opening or a pointer exit leaves the keyboard choice unpainted.
    mark_hidden: bool,
    /// A temporary mark while another window has the keyboard. It never
    /// changes the entry for Return or the first responder.
    hovered: Option<usize>,
    focus: Spot,
    /// The entry that Return chooses.
    home: usize,
    /// Return was pressed before the entries for the text came.
    waits: Option<Vec<Modifier>>,
    /// Everything in the panel. What the user can be in stays the same
    /// control while the question changes.
    whole: Retained<NSStackView>,
    width: Retained<NSLayoutConstraint>,
    search: Retained<NSSearchField>,
    choices: Choices,
    /// Makes a list as wide as the panel.
    list_width: Retained<NSLayoutConstraint>,
    /// The link, when it is more than a text or the line says something else.
    link: LinkLine,
    /// The code of the link, while it is open.
    code: Option<Retained<NSPopover>>,
    foot: Foot,
    always: Always,
    links: Option<Links>,
}

/// The line below the entries, and the buttons beside it.
struct Foot {
    view: Retained<NSStackView>,
    line: Retained<NSTextField>,
    /// Leaves the room for the buttons at both sides, so that the line is in
    /// the middle.
    room: Retained<NSLayoutConstraint>,
    actions: Vec<Retained<NSButton>>,
    /// The ordinary buttons. Share reads the current links at click time.
    ordinary: Option<Vec<(viareto_ui_model::Button, bool)>>,
}

/// The check box that makes a rule of the choice.
struct Always {
    view: Retained<NSStackView>,
    check: Retained<NSButton>,
    /// Holds the remark, which begins below the words of the check box.
    holder: Retained<NSView>,
    detail: Retained<NSTextField>,
    below: Retained<NSLayoutConstraint>,
}

impl Panel {
    fn new(mtm: MainThreadMarker) -> Panel {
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
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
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

        let (whole, width) = whole(&window, mtm);
        let search = NSSearchField::new(mtm);
        let choices = Choices::new(mtm);
        let line = NSBox::new(mtm);
        line.setBoxType(NSBoxType::Separator);
        let link = LinkLine::new(mtm);
        let foot = Foot::new(mtm);
        let always = Always::new(&window, mtm);
        let parts: [&NSView; 6] = [
            &search,
            &choices.view,
            &line,
            &link.view,
            &foot.view,
            &always.view,
        ];
        for part in parts {
            whole.addArrangedSubview(part);
        }
        let wide: [&NSView; 5] = [&search, &line, &link.view, &foot.view, &always.view];
        for part in wide {
            part.widthAnchor()
                .constraintEqualToAnchor_constant(&whole.widthAnchor(), -2.0 * MARGIN)
                .setActive(true);
        }
        // Even a small picker leaves room for the warning and both buttons.
        link.field
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(96.0)
            .setActive(true);
        let list_width = choices
            .view
            .widthAnchor()
            .constraintEqualToAnchor_constant(&whole.widthAnchor(), -2.0 * MARGIN);
        Panel {
            window,
            frame: None,
            fading: None,
            lost_key: None,
            sharing: None,
            opening: None,
            has_moved: false,
            mark_hidden: true,
            hovered: None,
            focus: Spot::Entry(0),
            home: 0,
            waits: None,
            whole,
            width,
            search,
            choices,
            list_width,
            link,
            code: None,
            foot,
            always,
            links: None,
        }
    }

    /// The question in it.
    fn picker(&self) -> Option<&Picker> {
        match &self.frame.as_ref()?.content {
            Content::Picker(picker) => Some(picker),
            _ => None,
        }
    }

    /// What the panel says while it has no keyboard and nobody has asked for
    /// it.
    fn quiet(&self) -> Option<&str> {
        let quiet = self.picker()?.quiet.as_deref()?;
        (!self.window.isKeyWindow()).then_some(quiet)
    }

    fn buttons(&self) -> impl Iterator<Item = &Retained<NSButton>> {
        self.foot
            .actions
            .iter()
            .chain(self.links.iter().flat_map(Links::buttons))
    }

    /// Tint the symbol and use AppKit's own button highlight.
    fn highlight_buttons(&self, at: Option<NSPoint>) {
        for button in self.buttons() {
            let over = at.is_some_and(|point| contains(button, point) && button.isEnabled());
            if button.isHighlighted() != over {
                button.highlight(over);
            }
            // AppKit clears the highlight after a click. The symbol can
            // still be tinted when the pointer leaves the button.
            if button.image().is_some() && button.symbolConfiguration().is_some() != over {
                let tint = over.then(|| {
                    NSImageSymbolConfiguration::configurationWithHierarchicalColor(
                        &NSColor::controlAccentColor(),
                    )
                });
                button.setSymbolConfiguration(tint.as_deref());
            }
        }
    }

    /// What the user has typed. It can be newer than the entries.
    fn typed(&self) -> String {
        self.search.stringValue().to_string()
    }

    /// Where the keyboard is. A click in the field takes it there without a
    /// word to the panel.
    fn focused(&self) -> Spot {
        if self.link.is_edited() {
            return Spot::Link;
        }
        match (self.search.currentEditor(), self.focus) {
            (Some(_), _) => Spot::Filter,
            (None, Spot::Filter | Spot::Link) => Spot::Entry(self.home),
            (None, focus) => focus,
        }
    }

    /// An input method is composing a character, and every key is for it.
    fn composes(&self) -> bool {
        let editor = self.search.currentEditor();
        let editor = editor.as_ref().and_then(|it| it.downcast_ref());
        editor.is_some_and(NSTextView::hasMarkedText) || self.link.composes()
    }

    /// The field of a list is always there. The one of a row comes with the
    /// first letter and goes when it is empty and the user has left it.
    fn shows_field(&self, picker: &Picker) -> bool {
        let filter = picker.filter.as_ref();
        filter.is_some_and(|filter| {
            filter.stays || self.focused() == Spot::Filter || !self.typed().is_empty()
        })
    }

    fn control(&self, spot: Spot) -> Option<Retained<NSResponder>> {
        let button = match spot {
            Spot::Filter => return Some(as_responder(&self.search)),
            Spot::Link => return Some(as_responder(&self.link.field)),
            Spot::Entry(at) => self.choices.button(at)?,
            Spot::Always => &self.always.check,
            spot => self.links.as_ref()?.control(spot)?,
        };
        Some(as_responder(button))
    }

    /// The entry for a Return that came before the entries for the text.
    fn chosen_late(&mut self, picker: &Picker) -> Option<(Key, Vec<Modifier>)> {
        let is_ready = picker.has_found(&self.typed());
        let held = self.waits.take_if(|_| is_ready)?;
        let key = picker.key_at(Spot::Entry(self.home))?;
        Some((key.clone(), held))
    }

    /// Puts new content into the panel, which may use this part of the
    /// screen. Nothing hears of it, because there is no question in this
    /// moment.
    fn fill(&mut self, picker: &Picker, old: Option<&Picker>, area: Area, mtm: MainThreadMarker) {
        self.hovered = None;
        self.highlight_buttons(None);
        self.window.setTitle(&text(&picker.label));
        self.window
            .setAccessibilityLabel(Some(&text(&picker.label)));
        if let Some(filter) = &picker.filter {
            let has_key = self.search.identifier();
            if has_key.is_none_or(|key| key.to_string() != filter.key.as_str()) {
                prepare_search(&self.search, &filter.key, &filter.label, &filter.label, mtm);
            }
            // The user may have typed on since then.
            if old.is_none() {
                self.search.setStringValue(&text(&filter.text));
            } else if old.is_some_and(|before| !before.has_found(&filter.text)) {
                // A new search selects its first result even if the pointer
                // left the panel. An unrelated refresh keeps the mark off.
                self.mark_hidden = false;
            }
        }
        self.search.setHidden(!self.shows_field(picker));
        let space = area.width * 0.9 - 2.0 * MARGIN;
        self.list_width.setActive(false);
        self.choices.fill(&self.window, picker, old, space, mtm);

        self.choices.enable(!picker.is_blocked());
        self.link.fill(picker, old, mtm);
        self.foot.fill(&self.window, &self.link, picker, mtm);
        self.always.show(picker);

        let entries = self.choices.view.fittingSize().width;
        self.list_width.setActive(picker.layout == Layout::List);
        // Even a key hint can contain the host. Size the panel from the
        // controls so a change of address cannot move the buttons.
        let width = match picker.waiting {
            Some(_) => entries.max(LIST),
            None => entries.max(NARROWEST),
        };
        let width = width.min(space);
        match (&picker.waiting, &mut self.links) {
            (Some(waiting), Some(links)) => links.update(&self.window, waiting, mtm),
            (Some(waiting), none) => {
                let links = Links::new(&self.window, waiting, width, mtm);
                self.whole.addArrangedSubview(&links.view);
                *none = Some(links);
            }
            (None, links) => {
                if let Some(links) = links.take() {
                    links.view.removeFromSuperview();
                }
            }
        }
        self.width.setConstant(width + 2.0 * MARGIN);
        self.whole.setEdgeInsets(NSEdgeInsets {
            top: MARGIN,
            left: MARGIN,
            bottom: MARGIN,
            right: MARGIN,
        });
    }

    /// Gives the panel the size of its content. `top` is the upper edge of an
    /// open one. The entries keep their room as long as they can, and the list
    /// of the links gets what is left.
    fn fit(&self, area: Area, top: Option<f64>) -> NSSize {
        let size = || self.whole.fittingSize();
        // Its display can be gone.
        let top = top.filter(|top| (area.top..=area.bottom()).contains(top));
        let room = area.bottom() - top.unwrap_or(area.top);
        if let Some(links) = self.links.as_ref().filter(|_| size().height > room) {
            links.shrink(size().height - room);
        }
        if size().height > room {
            self.choices.shrink(size().height - room);
        }
        let size = size();
        self.window.setContentSize(size);
        if let Some(view) = self.window.contentView() {
            view.layoutSubtreeIfNeeded();
        }
        size
    }

    /// The part of the screen that it takes, from the top.
    fn area(&self) -> Area {
        from_top(self.window.frame())
    }
}

fn as_responder<T: objc2::Message + AsRef<NSResponder>>(
    view: &Retained<T>,
) -> Retained<NSResponder> {
    let responder: &NSResponder = (**view).as_ref();
    objc2::Message::retain(responder)
}

/// AppKit counts from the bottom, and the rest of Viareto from the top.
fn from_top(area: NSRect) -> Area {
    Area {
        left: area.origin.x,
        top: -(area.origin.y + area.size.height),
        width: area.size.width,
        height: area.size.height,
    }
}

fn point(of: NSPoint) -> Point {
    (of.x, -of.y)
}

impl Foot {
    fn new(mtm: MainThreadMarker) -> Foot {
        let view = stack(ROW, 4.0, mtm);
        let line = small(" ", mtm);
        line.setAlignment(NSTextAlignment::Center);
        view.addView_inGravity(&line, NSStackViewGravity::Center);
        let room = line
            .widthAnchor()
            .constraintLessThanOrEqualToAnchor_constant(&view.widthAnchor(), 0.0);
        room.setActive(true);
        Foot {
            view,
            line,
            room,
            actions: Vec::new(),
            ordinary: None,
        }
    }

    fn fill(&mut self, window: &KeyPanel, link: &LinkLine, picker: &Picker, mtm: MainThreadMarker) {
        let beside_field = |key: &Key| {
            let edit = picker.edit.as_ref()?;
            let apply = edit.apply.as_ref()?;
            if key == apply {
                Some("checkmark")
            } else if key == &edit.cancel {
                Some("xmark")
            } else {
                None
            }
        };
        // Edit controls also belong to the link field and change as the
        // text is validated. Rebuild them whenever that field is present.
        let buttons = picker.edit.is_none().then(|| {
            picker
                .actions
                .iter()
                .map(|action| (action.button.clone(), action.before))
                .collect()
        });
        if buttons.is_none() || self.ordinary != buttons {
            self.ordinary = buttons;
            for button in self.actions.drain(..) {
                button.removeFromSuperview();
            }
            self.actions = picker
                .actions
                .iter()
                .map(|action| {
                    let button = action_button(window, action, mtm);
                    if let Some(symbol) = beside_field(&action.button.key) {
                        let name = text(symbol);
                        if let Some(icon) =
                            NSImage::imageWithSystemSymbolName_accessibilityDescription(&name, None)
                        {
                            button.setImage(Some(&icon));
                            button.setImagePosition(NSCellImagePosition::ImageOnly);
                        }
                        link.view
                            .addView_inGravity(&button, NSStackViewGravity::Center);
                    } else {
                        let side = match action.before {
                            true => NSStackViewGravity::Leading,
                            false => NSStackViewGravity::Trailing,
                        };
                        self.view.addView_inGravity(&button, side);
                    }
                    button
                })
                .collect();
        }
        let side = |before: bool| {
            let all = picker.actions.iter().zip(&self.actions);
            let here = all.filter(|(action, _)| {
                action.before == before && beside_field(&action.button.key).is_none()
            });
            here.map(|(_, button)| button.fittingSize().width + self.view.spacing())
                .sum::<f64>()
        };
        let sides = 2.0 * side(true).max(side(false));
        self.room.setConstant(-sides);
    }
}

impl Always {
    fn new(window: &KeyPanel, mtm: MainThreadMarker) -> Always {
        // SAFETY: the panel lives as long as the program and has the method.
        let check = unsafe {
            NSButton::checkboxWithTitle_target_action(
                &text(""),
                Some(window),
                Some(sel!(checkAlways:)),
                mtm,
            )
        };
        check.setTag(super::controls::SWITCH);
        check.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        let detail = small("", mtm);
        detail.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        // The check box says it.
        detail.setAccessibilityElement(false);
        let view = stack(COLUMN, 2.0, mtm);
        view.addArrangedSubview(&check);
        let holder = NSView::new(mtm);
        holder.addSubview(&detail);
        detail.setTranslatesAutoresizingMaskIntoConstraints(false);
        let below = detail
            .leadingAnchor()
            .constraintEqualToAnchor(&holder.leadingAnchor());
        for constraint in [
            below.clone(),
            detail
                .trailingAnchor()
                .constraintEqualToAnchor(&holder.trailingAnchor()),
            detail
                .topAnchor()
                .constraintEqualToAnchor(&holder.topAnchor()),
            detail
                .bottomAnchor()
                .constraintEqualToAnchor(&holder.bottomAnchor()),
        ] {
            constraint.setActive(true);
        }
        view.addArrangedSubview(&holder);
        let texts: [&NSView; 2] = [&check, &holder];
        for text in texts {
            text.widthAnchor()
                .constraintLessThanOrEqualToAnchor(&view.widthAnchor())
                .setActive(true);
        }
        Always {
            view,
            check,
            holder,
            detail,
            below,
        }
    }

    fn show(&self, picker: &Picker) {
        self.view.setHidden(picker.always.is_none());
        let Some(always) = &picker.always else { return };
        self.check
            .setIdentifier(Some(&text(always.check.key.as_str())));
        self.check.setTitle(&text(&always.check.label));
        let detail = always.detail.as_deref();
        self.check
            .setAccessibilityHelp(Some(&text(detail.unwrap_or_default())));
        self.detail
            .setStringValue(&text(detail.unwrap_or_default()));
        self.holder.setHidden(detail.is_none());
        let is_list = picker.layout == Layout::List;
        self.view.setAlignment(if is_list {
            NSLayoutAttribute::Leading
        } else {
            NSLayoutAttribute::CenterX
        });
        // The words of both begin at one line.
        self.below
            .setConstant(if is_list { BESIDE_BOX } else { 0.0 });
        waiting::set(&self.check, &always.check);
    }
}

/// The panel has got the keyboard or lost it.
fn show_keyboard() {
    mark_focus();
    show_held(&held());
}

#[cfg(feature = "probe")]
impl Panel {
    pub fn choices(&self) -> &Choices {
        &self.choices
    }

    pub fn labels(&self) -> (Vec<String>, Option<String>) {
        let labels = self.choices.labels();
        let focus = match self.focused() {
            Spot::Entry(at) => labels.get(at).cloned(),
            Spot::Filter => Some("filter".to_owned()),
            Spot::Link => Some("link".to_owned()),
            Spot::Always => Some("always".to_owned()),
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

    pub fn search(&self) -> Option<Retained<NSSearchField>> {
        (!self.search.isHidden()).then(|| self.search.clone())
    }

    pub fn always(&self) -> Option<(Retained<NSButton>, String)> {
        let is_there = !self.always.view.isHidden();
        let detail = self.always.detail.stringValue().to_string();
        is_there.then(|| (self.always.check.clone(), detail))
    }

    /// The entries as left, bottom, width and height, and the size of the
    /// panel.
    pub fn layout(&self) -> (Vec<[f64; 4]>, [f64; 2]) {
        let size = self.window.frame().size;
        (self.choices.areas(), [size.width, size.height])
    }

    /// How far the middle of the line is from the middle of the panel.
    pub fn line_offset(&self) -> f64 {
        let line = &self.foot.line;
        let area = line.convertRect_toView(line.bounds(), None);
        area.origin.x + (area.size.width - self.window.frame().size.width) / 2.0
    }

    pub fn hint(&self) -> (String, usize) {
        let line = self.foot.line.stringValue().to_string();
        (line, self.foot.actions.len())
    }

    /// The link that has a line of its own.
    pub fn link(&self) -> Option<String> {
        self.link.read()
    }

    pub fn link_offset(&self) -> f64 {
        self.link
            .offset_when_wide(self.window.frame().size.width - 2.0 * MARGIN)
    }

    pub fn action(&self, key: &str) -> Option<Retained<NSButton>> {
        let mut actions = self.buttons();
        let is = |button: &&Retained<NSButton>| {
            button.identifier().is_some_and(|it| it.to_string() == key)
        };
        actions.find(is).cloned()
    }

    pub fn code_window(&self) -> Option<Retained<objc2_app_kit::NSWindow>> {
        self.code.as_ref()?.contentViewController()?.view().window()
    }

    pub fn shown_code(&self) -> Option<(String, f64)> {
        let code = self.code.as_ref().filter(|code| code.isShown())?;
        link::read_code(code)
    }

    /// Where the pointer was when it opened.
    pub fn opening(&self) -> Option<Opening> {
        self.opening
    }
}

/// The question can be ready before this reaches the main loop.
pub(super) fn warm(mtm: MainThreadMarker) {
    with(|state| {
        state.picker.get_or_insert_with(|| Panel::new(mtm));
    });
}

/// Let the menu start before building a window. Either the browser list
/// or a link can arrive first.
fn take_panel(mtm: MainThreadMarker) -> Panel {
    with(|state| state.picker.take()).unwrap_or_else(|| Panel::new(mtm))
}

/// Fills the panel while nobody sees it. AppKit loads its fonts, symbols and
/// the icons of the apps for this, and has them for the first link.
pub fn prepare(picker: &Picker, mtm: MainThreadMarker) {
    let mut panel = take_panel(mtm);
    if panel.frame.is_none() && !panel.window.isVisible() {
        let area = Area {
            width: 1280.0,
            height: 800.0,
            ..Area::default()
        };
        panel.fill(picker, None, area, mtm);
        panel.fit(area, None);
        panel.window.displayIfNeeded();
    }
    with(|state| state.picker = Some(panel));
}

pub fn show(frame: Frame, mtm: MainThreadMarker) {
    let Content::Picker(picker) = &frame.content else {
        return;
    };
    let mut panel = take_panel(mtm);
    let window = panel.window.clone();
    let old = panel.frame.take();
    let before = old.as_ref().and_then(|old| match &old.content {
        Content::Picker(old) => Some(old),
        _ => None,
    });
    let had_focus = panel.focused();
    let area = before.is_some().then(|| panel.area());
    // An open panel stays on its display, and that one can change.
    let place = match area {
        Some(area) => NSPoint::new(area.left + area.width / 2.0, -area.bottom()),
        None => NSEvent::mouseLocation(),
    };
    let screen = from_top(screen_at(place, mtm));
    let mut opening = panel
        .opening
        .filter(|_| area.is_some())
        .unwrap_or_else(|| Opening::new(point(place), screen, 1.0));
    opening.area = screen;
    if before.is_none() {
        super::menu::dismiss();
        panel.fading = None;
        window.setIgnoresMouseEvents(false);
        panel.has_moved = false;
        // A default for Return is not a hover. Only a search in progress
        // already has a choice the user has made.
        panel.mark_hidden = picker
            .filter
            .as_ref()
            .is_none_or(|filter| filter.text.is_empty());
        panel.waits = None;
        // A new list starts at its top.
        if let Some(links) = panel.links.take() {
            links.view.removeFromSuperview();
        }
        // The text of the question before is not for this one.
        window.makeFirstResponder(None);
    }
    panel.opening = Some(opening);
    panel.fill(picker, before, screen, mtm);
    if let Some(root) = window.contentView() {
        super::controls::direction(&root, frame.is_rtl);
    }
    let start = picker.start();
    let (focus, home) = before.map_or((Spot::Entry(start), start), |old| {
        picker.after(old, Some(had_focus), panel.home)
    });
    panel.focus = focus;
    panel.home = home;
    let code = picker.new_code(before).map(|(code, at)| {
        // The button before it is gone.
        (code.clone(), panel.foot.actions[at].clone())
    });
    let size = panel.fit(screen, area.map(|area| area.top));
    panel.choices.show(home);
    let chosen = panel.chosen_late(picker);
    // The same frame again asks for the keyboard. A change does not: the user
    // can be at work in another window, and a program sent the link.
    let comes_forward = old.as_ref().is_none_or(|old| old.serial == frame.serial);
    if comes_forward {
        panel.lost_key = None;
    }
    let is_quiet = picker.quiet.is_some();
    let (left, top) = opening.near_pointer((size.width, size.height), area);
    let corner = NSPoint::new(left.round(), (-top - size.height).round());
    panel.frame = Some(frame);
    with(|state| state.picker = Some(panel));
    if focus == Spot::Link && before.is_some_and(|old| old.edit.is_none()) {
        enter_link();
    }
    mark_focus();
    show_held(&held());
    if let Some((key, held)) = chosen {
        press(SURFACE, key.as_str(), held);
    }

    // Even a link that leaves the keyboard alone can bring the URL
    // handler's other windows forward.
    if comes_forward {
        super::window::put_settings_away();
    }
    let hidden = super::is_hidden();
    window.setFrameOrigin(if hidden {
        NSPoint::new(-9000.0, -9000.0)
    } else {
        corner
    });
    if !comes_forward {
        window.displayIfNeeded();
        show_code(code, mtm);
        return;
    }
    let appear = area.is_none() && animate();
    if area.is_none() {
        window.setAlphaValue(if appear { 0.5 } else { 1.0 });
    }
    window.orderFrontRegardless();
    if !is_quiet && !hidden {
        window.makeKeyWindow();
        if !window.isKeyWindow() {
            check_keyboard();
        }
    }
    // The panel is on its way to the display before anything else happens.
    window.displayIfNeeded();
    if appear {
        fade(&window, 1.0, 0.07);
    }
    if hidden {
        show_code(code, mtm);
        return;
    }
    with(|state| {
        let opening = state.picker.as_mut().and_then(|it| it.opening.as_mut());
        if let Some(opening) = opening.filter(|_| area.is_none()) {
            opening.show(Instant::now());
        }
    });
}

/// A different arrival supersedes a share even if it needs no picker.
pub(super) fn sharing_from(host: Option<i32>) {
    with(|state| state.share_host = host.map(|pid| (pid, Instant::now())));
}

/// Wait one turn for a temporary AppKit focus change to finish.
fn check_keyboard() {
    let lost = with(|state| {
        let panel = state.picker.as_mut()?;
        let serial = panel.frame.as_ref()?.serial;
        panel.waits = None;
        if panel.sharing.is_some() {
            return None;
        }
        panel.lost_key = Some(serial);
        Some(serial)
    });
    let Some(lost) = lost else { return };
    let clicked = NSEvent::pressedMouseButtons() != 0;
    on_main(move |_| {
        let lost = with(|state| {
            let panel = state.picker.as_mut()?;
            if panel.lost_key != Some(lost) {
                return None;
            }
            panel.lost_key = None;
            if panel.window.isKeyWindow()
                || panel.sharing.is_some()
                || panel.code.as_ref().is_some_and(|code| code.isShown())
            {
                return None;
            }
            Some((panel.window.clone(), state.share_host.take()))
        });
        let Some((window, host)) = lost else { return };
        // At most once, when an incoming Share sheet restores its own app.
        // Never reclaim focus after a click or an application switch.
        if !clicked
            && let Some((pid, sent)) = host
            && sent.elapsed() < Duration::from_secs(2)
            && NSWorkspace::sharedWorkspace()
                .frontmostApplication()
                .is_some_and(|app| app.processIdentifier() == pid)
        {
            window.makeKeyWindow();
            if window.isKeyWindow() {
                return;
            }
        }
        act(SURFACE, Action::FocusLost);
    });
}

/// A large panel can cover the original click even after fitting it to the
/// screen. Wait for deliberate movement there, even after a double click.
pub fn ignore_click(at: NSPoint) -> bool {
    let time = Duration::try_from_secs_f64(NSEvent::doubleClickInterval()).unwrap_or_default();
    with(|state| {
        let panel = state.picker.as_ref()?;
        let opening = panel.opening?;
        Some(
            (!panel.has_moved && opening.is_at_rest(point(at)))
                || opening.is_second_click(point(at), time, SLIP),
        )
    })
    .unwrap_or_default()
}

/// Hit testing uses window coordinates in both picker layouts.
pub(super) fn contains(view: &NSView, place: NSPoint) -> bool {
    let area = view.convertRect_toView(view.bounds(), None);
    let (x, y) = (place.x - area.origin.x, place.y - area.origin.y);
    (0.0..area.size.width).contains(&x) && (0.0..area.size.height).contains(&y)
}

/// The mark follows the pointer until it leaves the panel. Only a
/// picker with the keyboard also moves the choice for Return.
fn pointed(at: Option<NSPoint>) {
    let is_new = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.frame.as_ref()?;
        if let Some(at) = at {
            let on_screen = point(panel.window.convertPointToScreen(at));
            panel.has_moved |= !panel.opening?.is_at_rest(on_screen);
            if !panel.has_moved {
                return None;
            }
        }
        panel.highlight_buttons(at);
        let entry = at.and_then(|point| panel.choices.at(point));
        if panel.quiet().is_some() {
            if panel.hovered != entry {
                panel.hovered = entry;
                panel.choices.mark(entry);
            }
            return None;
        }
        if at.is_none() {
            panel.mark_hidden = true;
            panel.choices.mark(None);
            return None;
        }
        let entry = entry?;
        // A field and a check box keep the keyboard.
        if matches!(panel.focused(), Spot::Entry(_)) {
            panel.focus = Spot::Entry(entry);
        }
        let changed = std::mem::replace(&mut panel.home, entry) != entry;
        let hidden = std::mem::take(&mut panel.mark_hidden);
        (changed || hidden).then_some(())
    });
    if is_new.is_some() {
        mark_focus();
    }
}

fn animate() -> bool {
    #[cfg(feature = "probe")]
    if super::is_hidden() {
        return with(|state| state.animate_offscreen);
    }
    !NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
}

struct Fade(CFRetained<CFRunLoopTimer>);

impl Drop for Fade {
    fn drop(&mut self) {
        self.0.invalidate();
    }
}

fn opacity(window: &KeyPanel, alpha: f64) {
    window.setAlphaValue(alpha);
    if alpha == 0.0 {
        window.orderOut(None);
    }
}

/// The window animator can stall even as the main loop processes input.
/// Use elapsed time so a delayed tick skips straight to the right opacity.
fn fade(window: &KeyPanel, target: f64, seconds: f64) {
    let from = window.alphaValue();
    let start = Instant::now();
    let tick = RcBlock::new(move |source: *mut CFRunLoopTimer| {
        let left = (1.0 - start.elapsed().as_secs_f64() / seconds).max(0.0);
        let current = with(|state| {
            let panel = state.picker.as_mut()?;
            if !std::ptr::eq(&*panel.fading.as_ref()?.0, source) {
                return None;
            }
            if left == 0.0 {
                panel.fading = None;
            }
            Some(panel.window.clone())
        });
        if let Some(window) = current {
            opacity(&window, target + (from - target) * left * left);
        }
    });
    // SAFETY: the default allocator is valid. The main loop owns the timer
    // and calls its block on this thread. The pointer only identifies it.
    let timer = unsafe { CFRunLoopTimer::with_handler(None, 0.0, 1.0 / 120.0, 0, 0, Some(&tick)) };
    if let (Some(main), Some(timer)) = (CFRunLoop::main(), timer) {
        // SAFETY: the modes are a system constant.
        main.add_timer(Some(&timer), unsafe { kCFRunLoopCommonModes });
        let fade = Fade(timer);
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.fading = Some(fade);
            }
        });
    } else {
        opacity(window, target);
    }
}

/// Whether the user is asked about a link.
#[cfg(feature = "updates")]
pub fn is_open() -> bool {
    with(|state| {
        state
            .picker
            .as_ref()
            .is_some_and(|panel| panel.frame.is_some())
    })
}

pub fn hide(_: MainThreadMarker) {
    close_code();
    let animate = animate();
    let closing = with(|state| {
        state.share_host = None;
        let panel = state.picker.as_mut()?;
        panel.frame.take()?;
        panel.lost_key = None;
        panel.sharing = None;
        panel.opening = None;
        panel.fading = None;
        Some(panel.window.clone())
    });
    let Some(window) = closing else {
        return;
    };
    if !animate {
        window.orderOut(None);
        return;
    }
    // Give up both kinds of input now. Reorder a key panel as a passive
    // window in this turn of the run loop, before the next display update.
    window.setIgnoresMouseEvents(true);
    if window.isKeyWindow() {
        window.orderOut(None);
        window.orderFrontRegardless();
    }
    fade(&window, 0.0, 0.12);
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

pub fn fix_width(view: &NSView, width: f64) {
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

/// The whole picker floats on one system material. AppKit adapts the
/// background to the desktop, appearance and accessibility settings.
fn backdrop(content: &NSView, mtm: MainThreadMarker) -> Retained<NSView> {
    // Match the corners of a regular titled window in each appearance.
    if objc2::available!(macos = 26.0) {
        let glass = NSGlassEffectView::new(mtm);
        glass.setStyle(NSGlassEffectViewStyle::Regular);
        glass.setCornerRadius(18.0);
        glass.setContentView(Some(content));
        pin(content, &glass);
        glass.into_super()
    } else {
        let hud = NSVisualEffectView::new(mtm);
        hud.setMaterial(NSVisualEffectMaterial::HUDWindow);
        hud.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        hud.setState(NSVisualEffectState::Active);
        // The window shadow follows a mask, unlike a rounded layer.
        hud.setMaskImage(Some(&images::round(10.0)));
        hud.addSubview(content);
        pin(content, &hud);
        hud.into_super()
    }
}

/// The stack for everything in the panel, and its preferred width.
fn whole(
    window: &KeyPanel,
    mtm: MainThreadMarker,
) -> (Retained<NSStackView>, Retained<NSLayoutConstraint>) {
    let view = stack(COLUMN, 4.0, mtm);
    view.setAlignment(NSLayoutAttribute::CenterX);
    // Truncate text before growing the panel. Required constraints such as
    // the minimum width of the editor still take precedence.
    let width = view.widthAnchor().constraintEqualToConstant(0.0);
    width.setPriority(NSLayoutPriorityDefaultHigh + 1.0);
    width.setActive(true);

    let back = backdrop(&view, mtm);
    // SAFETY: the owner is the window of the view and lives as long.
    let moves = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            NSRect::ZERO,
            NSTrackingAreaOptions::MouseMoved
                | NSTrackingAreaOptions::MouseEnteredAndExited
                | NSTrackingAreaOptions::ActiveAlways
                | NSTrackingAreaOptions::InVisibleRect,
            Some(window),
            None,
        )
    };
    back.addTrackingArea(&moves);
    window.setContentView(Some(&back));
    (view, width)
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

/// Marks the entry that Return opens, and gives the focus to the control that
/// has it, for the screen reader.
fn mark_focus() {
    let marked = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let focus = panel.focused();
        let is_marked =
            !panel.mark_hidden && panel.quiet().is_none() && picker.is_for_return(focus);
        let home = is_marked.then_some(panel.home);
        panel.choices.mark(home);
        if home.is_some() {
            panel.choices.show(panel.home);
        }
        let has_field = panel.shows_field(picker);
        // The field has it, with the cursor where the user put it.
        let control = match focus {
            Spot::Filter | Spot::Link => None,
            spot => panel.control(spot),
        };
        let field = panel.search.clone();
        Some((panel.window.clone(), control, field, has_field))
    });
    let Some((window, control, field, has_field)) = marked else {
        return;
    };
    if let Some(control) = control {
        window.makeFirstResponder(Some(&control));
    }
    if field.isHidden() == has_field {
        field.setHidden(!has_field);
        refit();
    }
}

/// The search field of a row came or went.
fn refit() {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        panel.frame.as_ref()?;
        let old = panel.area();
        let opening = panel.opening?;
        let size = panel.fit(opening.area, Some(old.top));
        let corner = opening.near_pointer((size.width, size.height), Some(old));
        let corner = NSPoint::new(corner.0.round(), (-corner.1 - size.height).round());
        Some((panel.window.clone(), corner))
    });
    if let Some((window, corner)) = found {
        #[cfg(feature = "probe")]
        if with(|state| state.hidden) {
            return;
        }
        window.setFrameOrigin(corner);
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

/// Says what the held keys do.
fn show_held(held: &[Modifier]) {
    let shown = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let (tone, words) = picker.line(held, panel.quiet().is_some());
        // The end of a link says as much as its beginning.
        let is_link = picker.link_text() == Some(words);
        let whole = picker.link.as_deref().filter(|_| is_link);
        let line = panel.foot.line.clone();
        Some((line, tone, text(words), whole.map(text)))
    });
    if let Some((line, tone, words, link)) = shown {
        line.setLineBreakMode(match link {
            Some(_) => NSLineBreakMode::ByTruncatingMiddle,
            None => NSLineBreakMode::ByTruncatingTail,
        });
        line.setStringValue(&words);
        line.setToolTip(link.as_deref());
        line.setTextColor(Some(&images::color(tone)));
    }
}

/// What a key means in the picker.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Meaning {
    Close,
    /// Takes the text out of the field.
    Clear,
    /// Brings the link back as it was.
    GiveUp,
    /// Goes into the field.
    Find,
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

/// A key with everything that its meaning depends on.
struct Pressed<'a> {
    /// Its place on the keyboard.
    code: u16,
    /// What it types without the modifiers, and the same on a Latin keyboard
    /// layout.
    types: [Option<char>; 2],
    held: NSEventModifierFlags,
    focus: Spot,
    /// The text in the field.
    text: &'a str,
}

/// `None` for a key that belongs to the field or to nothing.
fn meaning(pressed: &Pressed<'_>, picker: &Picker) -> Option<Meaning> {
    let &Pressed {
        code,
        types,
        held,
        focus,
        text,
    } = pressed;
    let shift = held.contains(NSEventModifierFlags::Shift);
    let in_field = matches!(focus, Spot::Filter | Spot::Link);
    let is_filtering = picker.is_filtering(focus, text);
    match code {
        ESCAPE if focus == Spot::Link => return Some(Meaning::GiveUp),
        // The text is a link there, and the arrows go through it.
        123 | 124 if focus == Spot::Link => return None,
        ESCAPE if !text.is_empty() => return Some(Meaning::Clear),
        ESCAPE => return Some(Meaning::Close),
        36 | 76 => return Some(Meaning::ChooseFocused),
        49 if in_field => return None,
        49 => return Some(Meaning::UseFocused),
        48 if shift => return Some(Meaning::Move(Step::Previous)),
        48 => return Some(Meaning::Move(Step::Next)),
        // These go through the text. Entries side by side need them more.
        123 | 124 if in_field && (picker.layout == Layout::List || !held_only(held).is_empty()) => {
            return None;
        }
        123 => return Some(Meaning::Move(Step::Left)),
        124 => return Some(Meaning::Move(Step::Right)),
        126 => return Some(Meaning::Move(Step::Up)),
        125 => return Some(Meaning::Move(Step::Down)),
        _ => {}
    }
    let lower = |key: Option<char>| key.and_then(|key| key.to_lowercase().next());
    let candidates = types.map(lower);
    let is = |wanted: char| {
        let wanted = lower(Some(wanted));
        candidates.contains(&wanted)
    };
    let is_pressed = |shortcut: &Shortcut| {
        let is_key = match shortcut.key {
            KeyName::Character(key) => is(key),
            KeyName::Backspace => code == BACKSPACE,
            _ => false,
        };
        is_key && held_only(held) == flags(&shortcut.modifiers)
    };
    let command = |key| Shortcut::new(&[Modifier::Command], KeyName::Character(key));
    let action = picker
        .actions
        .iter()
        .position(|action| action.button.shortcut.as_ref().is_some_and(is_pressed));
    // A selected part of the link can be copied.
    let is_native = |at: usize| {
        let shortcut = picker.actions[at].button.shortcut.as_ref();
        focus == Spot::Link && shortcut == Some(&command('c'))
    };
    if let Some(action) = action.filter(|at| !is_native(*at)) {
        return Some(Meaning::Action(action));
    }
    if focus == Spot::Link {
        let is_find = picker.filter.is_some() && is_pressed(&command('f'));
        return is_find.then_some(Meaning::Find);
    }
    // In the field these keys change the text.
    if let Some(waiting) = picker.waiting.as_ref().filter(|_| !in_field) {
        let button = waiting
            .buttons
            .iter()
            .position(|button| button.shortcut.as_ref().is_some_and(is_pressed));
        if let Some(button) = button {
            return Some(Meaning::Button(button));
        }
        if is_pressed(&command('a')) {
            return Some(Meaning::CheckAll);
        }
    }
    // A letter of the user goes before the place of a digit key. What such a
    // key types without Shift can be a letter for the field.
    let entry = |matches: &dyn Fn(&PickerEntry) -> bool| {
        picker.entries.iter().position(matches).map(Meaning::Choose)
    };
    let types_letter = types.into_iter().flatten().any(char::is_alphabetic);
    entry(&|entry| !is_filtering && entry.letter.is_some_and(is))
        .or_else(|| entry(&|entry| entry.digit.is_some_and(is)))
        .or_else(|| {
            let digit = digit_of(code).filter(|_| !is_filtering || !types_letter)?;
            entry(&|entry| entry.digit == Some(digit))
        })
        .or_else(|| {
            let is_find = picker.filter.is_some() && is_pressed(&command('f'));
            is_find.then_some(Meaning::Find)
        })
}

/// Without Caps Lock and the like.
fn held_only(held: NSEventModifierFlags) -> NSEventModifierFlags {
    flags(&modifiers(held))
}

fn first(characters: Option<Retained<NSString>>) -> Option<char> {
    characters?.to_string().chars().next()
}

const BACKSPACE: u16 = 51;

/// Whether a key that has no other meaning goes into the field: one that types
/// something, and the one that deletes. `typed` is what it types with the
/// modifiers, and `plain` what it types without them. The first key of several
/// for a character types nothing yet.
fn is_text(
    code: u16,
    typed: Option<char>,
    plain: Option<char>,
    held: NSEventModifierFlags,
    text: &str,
) -> bool {
    if held.intersects(NSEventModifierFlags::Command | NSEventModifierFlags::Control) {
        return false;
    }
    if code == BACKSPACE {
        return !text.is_empty();
    }
    // AppKit has characters of its own for the keys that type nothing.
    let types = |key: char| !key.is_control() && !('\u{f700}'..='\u{f8ff}').contains(&key);
    typed.or(plain).is_some_and(types)
}

/// Puts the keyboard into the field for a key that belongs there.
fn find(event: &NSEvent) {
    let held = event.modifierFlags();
    let typed = first(event.characters());
    let plain = first(event.charactersIgnoringModifiers());
    let code = event.keyCode();
    let is_wanted = with(|state| {
        let panel = state.picker.as_ref()?;
        let has_filter = panel.picker()?.filter.is_some();
        let is_elsewhere = !matches!(panel.focused(), Spot::Filter | Spot::Link);
        let is_text = || is_text(code, typed, plain, held, &panel.typed());
        (has_filter && is_elsewhere && is_text()).then_some(())
    });
    if is_wanted.is_some() {
        enter();
    }
}

/// Puts the keyboard into the field, after its text.
fn enter() {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        Some((panel.window.clone(), panel.search.clone()))
    });
    if let Some((window, field)) = found {
        // A hidden control takes no keyboard.
        field.setHidden(false);
        window.makeFirstResponder(Some(&field));
        if let Some(editor) = field.currentEditor() {
            let end = editor.string().length();
            editor.setSelectedRange(NSRange::new(end, 0));
        }
        refit();
        mark_focus();
    }
}

/// Puts the keyboard into the field with the link.
fn enter_link() {
    let found = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.picker()?.edit.as_ref()?;
        panel.focus = Spot::Link;
        Some((panel.window.clone(), panel.link.field.clone()))
    });
    let Some((window, field)) = found else { return };
    window.makeFirstResponder(Some(&field));
    with(|state| {
        if let Some(panel) = &state.picker {
            panel.link.go_to_end();
        }
    });
    mark_focus();
}

/// Shows the code beside its button.
fn show_code(code: Option<(Code, Retained<NSButton>)>, mtm: MainThreadMarker) {
    close_code();
    let Some((code, button)) = code else { return };
    let shown = link::show_code(&code, &button, mtm);
    with(|state| {
        if let Some(panel) = &mut state.picker {
            panel.code = Some(shown);
        }
    });
}

/// Takes the code off the screen. Returns whether there was one.
fn close_code() -> bool {
    let code = with(|state| state.picker.as_mut()?.code.take());
    let open = code.filter(|code| code.isShown());
    if let Some(code) = &open {
        code.close();
    }
    open.is_some()
}

/// A key was pressed. Returns whether the picker used it.
fn typed(event: &NSEvent) -> bool {
    let held = event.modifierFlags();
    let characters = first(event.charactersIgnoringModifiers());
    let latin = first(event.charactersByApplyingModifiers(NSEventModifierFlags::Command));
    handle_key(
        event.keyCode(),
        [characters, latin],
        held,
        event.isARepeat(),
    )
}

fn handle_key(
    code: u16,
    types: [Option<char>; 2],
    held: NSEventModifierFlags,
    repeat: bool,
) -> bool {
    if code == ESCAPE {
        if repeat || close_code() {
            return true;
        }
        // A queued Return for a filter that has just been canceled must
        // never apply to the unfiltered entries.
        with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.waits = None;
            }
        });
    }
    let used = with(|state| {
        let panel = state.picker.as_ref()?;
        let picker = panel.picker()?;
        let focus = panel.focused();
        if matches!(focus, Spot::Filter | Spot::Link) && panel.composes() {
            return None;
        }
        let text = panel.typed();
        let pressed = Pressed {
            code,
            types,
            held,
            focus,
            text: &text,
        };
        let meaning = meaning(&pressed, picker)?;
        let press = |spot| picker.key_at(spot).cloned().map(Doing::Press);
        let doing = match (meaning, focus) {
            (Meaning::Close, _) => Some(Doing::Close),
            (Meaning::Clear, _) => Some(Doing::Clear),
            (Meaning::GiveUp, _) => {
                let edit = picker.edit.as_ref();
                edit.map(|edit| Doing::Press(edit.cancel.clone()))
            }
            (Meaning::Find, _) => Some(Doing::Enter),
            (Meaning::Move(step), focus) => {
                let in_row = panel.choices.in_row();
                Some(Doing::Go(picker.step(focus, step, in_row, panel.home)))
            }
            (Meaning::Choose(index), _) => press(Spot::Entry(index)),
            (Meaning::Button(index), _) => press(Spot::Button(index)),
            (Meaning::Action(index), _) => panel.foot.actions.get(index).cloned().map(Doing::Act),
            (Meaning::CheckAll, _) => picker.check_at(0).cloned().map(|mut all| {
                all.on = Some(false);
                Doing::Turn(all)
            }),
            (Meaning::UseFocused, Spot::Check(at)) => picker.check_at(at).cloned().map(Doing::Turn),
            (Meaning::UseFocused, Spot::Always) => {
                let always = picker.always.as_ref();
                let check = always.map(|always| (panel.always.check.clone(), always.check.clone()));
                check.map(|(button, check)| Doing::TurnAlways(button, check))
            }
            (Meaning::ChooseFocused, _) if !picker.has_found(&text) => Some(Doing::Wait),
            // The links are checked, and Return opens them.
            (Meaning::ChooseFocused, Spot::Filter | Spot::Link | Spot::Always | Spot::Check(_)) => {
                press(Spot::Entry(panel.home))
            }
            (Meaning::ChooseFocused | Meaning::UseFocused, spot) => press(spot),
        };
        // With the keyboard in the field, Shift is there to type the digit.
        let types_digit = types[0].is_some_and(|key| key.is_ascii_digit());
        Some((doing, focus == Spot::Filter && types_digit))
    });
    let Some((doing, is_for_digit)) = used else {
        return false;
    };
    let mut held = modifiers(held);
    if is_for_digit {
        held.retain(|modifier| *modifier != Modifier::Shift);
    }
    match doing {
        Some(Doing::Go(spot)) => go(spot),
        Some(Doing::Enter) => enter(),
        // A key that is held down chooses once, not in the next question too.
        _ if repeat => {}
        Some(Doing::Close) => act(SURFACE, Action::Dismissed),
        Some(Doing::Clear) => clear(),
        Some(Doing::Wait) => with(|state| {
            if let Some(panel) = &mut state.picker {
                panel.waits = Some(held);
            }
        }),
        Some(Doing::Press(key)) => press(SURFACE, key.as_str(), held),
        Some(Doing::Act(button)) => use_action(&button),
        Some(Doing::Turn(check)) => {
            turn(check);
        }
        Some(Doing::TurnAlways(button, check)) => waiting::set(&button, &turn(check)),
        None => {}
    }
    true
}

fn go(spot: Spot) {
    match spot {
        Spot::Filter => return enter(),
        Spot::Link => return enter_link(),
        _ => {}
    }
    let window = with(|state| {
        let panel = state.picker.as_mut()?;
        panel.focus = spot;
        panel.mark_hidden = false;
        if let Spot::Entry(at) = spot {
            panel.home = at;
        }
        Some(panel.window.clone())
    });
    if let Some(window) = window {
        // The field lets go of the keyboard. Until then it has the focus.
        window.makeFirstResponder(None);
        mark_focus();
    }
}

/// Takes the text out of the field and goes back to the entry.
fn clear() {
    let found = with(|state| {
        let panel = state.picker.as_ref()?;
        let key = panel.picker()?.filter.as_ref()?.key.clone();
        Some((panel.search.clone(), key, panel.home))
    });
    if let Some((field, key, home)) = found {
        field.setStringValue(&text(""));
        go(Spot::Entry(home));
        act(SURFACE, Action::Used(key, Change::Typed(String::new())));
    }
}

/// What the picker does for a key.
enum Doing {
    Close,
    /// Empties the field and goes back to the entry.
    Clear,
    Enter,
    /// Chooses once the entries for the text are there.
    Wait,
    Go(Spot),
    Press(Key),
    Act(Retained<NSButton>),
    Turn(Check),
    TurnAlways(Retained<NSButton>, Check),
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
        if let Some(window) = with(|state| {
            let panel = state.picker.as_mut()?;
            panel.sharing = Some(picker.clone());
            Some(panel.window.clone())
        }) {
            picker.setDelegate(Some(ProtocolObject::from_ref(&*window)));
            picker.showRelativeToRect_ofView_preferredEdge(
                button.bounds(),
                button,
                NSRectEdge::MinY,
            );
        }
    }
    press(SURFACE, &key, held());
}

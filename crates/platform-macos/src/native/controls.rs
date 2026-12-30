//! One control of AppKit per kind, and the object that all of them report to.
//!
//! The identifier of a view is the key of its control, so a control is found
//! again without a second list.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, Message as _, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility as _, NSBorderType, NSButton, NSCellImagePosition, NSColor, NSControl,
    NSControlStateValueOff, NSControlStateValueOn, NSControlTextEditingDelegate, NSDatePicker,
    NSDatePickerElementFlags, NSDatePickerStyle, NSFont, NSFontWeightRegular, NSImageView,
    NSLayoutAttribute, NSLayoutPriorityDefaultHigh, NSMenu, NSMenuItem, NSPopUpButton,
    NSSearchField, NSStackView, NSStackViewDistribution, NSTextDelegate, NSTextField,
    NSTextFieldDelegate, NSTextView, NSTextViewDelegate, NSUserInterfaceItemIdentification as _,
    NSUserInterfaceLayoutOrientation, NSView,
};
use objc2_foundation::{NSArray, NSDate, NSNotification, NSObjectProtocol, NSTimeZone};
use viareto_ui_model::{
    Action, Button, ButtonLook, ButtonRole, Change, Choice, Control, Key, Size, Symbol, TextField,
    TextKind, Time, Tone,
};

use super::recorder::{self, RecordButton};
use super::{act, flags, held, images, list, menu, on_main, text, window};

/// The width that text wraps at.
const WORDS: f64 = 360.0;
const FIELD: f64 = 260.0;
/// The `tag` of a control tells what a look at its class does not.
pub(super) const SWITCH: isize = 1;
const LETTER: isize = 2;

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`. The methods have the signatures of their protocols.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(act:))]
        fn act(&self, sender: &AnyObject) {
            if let Some(control) = sender.downcast_ref::<NSControl>() {
                acted(control);
            }
        }
    }

    unsafe impl NSControlTextEditingDelegate for Target {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, notification: &NSNotification) {
            let field = notification.object();
            if let Some(field) = field.as_ref().and_then(|field| field.downcast_ref()) {
                typed(field);
            }
        }

        /// While the user types, the field keeps the text as typed. The
        /// application may store it in another way.
        #[unsafe(method(controlTextDidEndEditing:))]
        fn text_ended(&self, _: &NSNotification) {
            on_main(window::settle);
        }
    }

    unsafe impl NSTextFieldDelegate for Target {}

    unsafe impl NSTextDelegate for Target {
        #[unsafe(method(textDidChange:))]
        fn lines_changed(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(view) = object.downcast_ref::<NSTextView>() else { return };
            report(view, Change::Typed(view.string().to_string()));
        }
    }

    unsafe impl NSTextViewDelegate for Target {}
);

impl Target {
    /// The one object for all controls. A control does not keep its target
    /// alive, so this one lives as long as the program.
    pub fn shared(mtm: MainThreadMarker) -> &'static Target {
        thread_local! {
            static SHARED: std::cell::OnceCell<&'static Target> =
                const { std::cell::OnceCell::new() };
        }
        SHARED.with(|shared| {
            *shared.get_or_init(|| {
                let this = Target::alloc(mtm).set_ivars(());
                // SAFETY: `init` is the designated initializer of NSObject.
                let this: Retained<Target> = unsafe { msg_send![super(this), init] };
                let () = this.ivars();
                Box::leak(Box::new(this))
            })
        })
    }
}

/// Tells the application what the user did with the control of this view.
/// Nothing is told about a view that is being changed by the shell itself,
/// because its window is not in the state then.
pub fn report(view: &NSView, change: Change) {
    if let (Some(surface), Some(key)) = (window::surface_of(view), view.identifier()) {
        act(surface, Action::Used(Key::new(key.to_string()), change));
    }
}

fn acted(control: &NSControl) {
    if let Some(field) = control.downcast_ref::<NSSearchField>() {
        // The button in the field that clears it.
        report(field, Change::Typed(field.stringValue().to_string()));
    } else if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
        let chosen = popup.selectedItem().and_then(|item| item.identifier());
        if let Some(chosen) = chosen {
            report(control, Change::Chosen(Key::new(chosen.to_string())));
        }
    } else if let Some(picker) = control.downcast_ref::<NSDatePicker>() {
        report(control, Change::Timed(shown_time(picker)));
    } else if control.tag() == SWITCH {
        let is_on = control
            .downcast_ref::<NSButton>()
            .is_some_and(|button| button.state() == NSControlStateValueOn);
        report(control, Change::Switched(is_on));
    } else {
        report(control, Change::Pressed(held()));
    }
}

fn typed(field: &NSTextField) {
    let mut value = field.stringValue().to_string();
    if field.tag() == LETTER && value.chars().count() > 1 {
        let editor = field.currentEditor();
        // A character that is being composed is not a second one.
        let composes = editor
            .as_ref()
            .and_then(|editor| editor.downcast_ref::<NSTextView>())
            .is_some_and(objc2_app_kit::NSTextInputClient::hasMarkedText);
        if composes {
            return;
        }
        // The new letter takes the place of the old one.
        value = value
            .chars()
            .next_back()
            .map(String::from)
            .unwrap_or_default();
        match editor {
            Some(editor) => editor.setString(&text(&value)),
            None => field.setStringValue(&text(&value)),
        }
    }
    report(field, Change::Typed(value));
}

/// The view of a control in this one, which may be the control itself.
pub fn find(root: &NSView, key: &str) -> Option<Retained<NSView>> {
    let is_it = root
        .identifier()
        .is_some_and(|identifier| identifier.to_string() == key);
    if is_it {
        return Some(root.retain());
    }
    root.subviews().iter().find_map(|view| find(&view, key))
}

fn connect(control: &NSControl, key: &Key, label: &str, mtm: MainThreadMarker) {
    control.setIdentifier(Some(&text(key.as_str())));
    control.setAccessibilityLabel(Some(&text(label)));
    // SAFETY: the target lives as long as the program and has the method.
    unsafe {
        control.setTarget(Some(Target::shared(mtm)));
        control.setAction(Some(sel!(act:)));
    }
}

pub fn label(string: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(&text(string), mtm)
}

pub fn heading(string: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let title = label(string, mtm);
    title.setFont(Some(
        &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
    ));
    title
}

/// Smaller text that wraps.
pub fn note(string: &str, tone: Tone, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&text(string), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    field.setTextColor(Some(&images::color(tone)));
    field.setSelectable(false);
    field.setPreferredMaxLayoutWidth(WORDS);
    field
}

pub fn row(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = NSStackView::stackViewWithViews(&NSArray::from_slice(views), mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setDistribution(NSStackViewDistribution::GravityAreas);
    stack.setSpacing(spacing);
    stack
}

pub fn column(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = row(views, spacing, mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack
}

pub fn fix_width(view: &NSView, width: f64) {
    view.widthAnchor()
        .constraintEqualToConstant(width)
        .setActive(true);
}

pub fn button(description: &Button, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: no target is set here.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(&text(&description.label), None, None, mtm)
    };
    connect(&button, &description.key, &description.label, mtm);
    button.setEnabled(description.enabled);
    match description.role {
        ButtonRole::Default => button.setKeyEquivalent(&text("\r")),
        ButtonRole::Cancel => button.setKeyEquivalent(&text("\u{1b}")),
        ButtonRole::Destructive => button.setHasDestructiveAction(true),
        ButtonRole::Normal => {}
    }
    if let Some(shortcut) = &description.shortcut
        && let Some(key) = menu::equivalent(shortcut.key)
    {
        button.setKeyEquivalent(&key);
        button.setKeyEquivalentModifierMask(flags(&shortcut.modifiers));
    }
    match description.look {
        ButtonLook::Button => {}
        ButtonLook::Link => {
            button.setBordered(false);
            button.setContentTintColor(Some(&NSColor::linkColor()));
        }
        ButtonLook::Icon => {
            if let Some(icon) = &description.icon {
                button.setImage(images::image(icon, images::MENU).as_deref());
                button.setImagePosition(NSCellImagePosition::ImageOnly);
            }
            button.setToolTip(Some(&text(&description.label)));
        }
    }
    button
}

/// A check box. AppKit keeps the switch for what turns a whole feature on,
/// outside of a grid of options.
fn switch(key: &Key, name: &str, title: &str, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: no target is set here.
    let button =
        unsafe { NSButton::checkboxWithTitle_target_action(&text(title), None, None, mtm) };
    connect(&button, key, name, mtm);
    button.setTag(SWITCH);
    button
}

fn popup(
    key: &Key,
    name: &str,
    options: &[Choice],
    mtm: MainThreadMarker,
) -> Retained<NSPopUpButton> {
    let popup =
        NSPopUpButton::initWithFrame_pullsDown(mtm.alloc(), objc2_foundation::NSRect::ZERO, false);
    if let Some(list) = popup.menu() {
        list.setAutoenablesItems(false);
        fill_popup(&list, options, mtm);
    }
    connect(&popup, key, name, mtm);
    popup
}

/// A destination menu follows the browser list. Moving its item keeps both
/// the popup and the rest of the form alive. A different set of options or
/// heading structure needs fresh entries in the same popup.
pub fn replace_options(root: &NSView, key: &Key, old: &[Choice], new: &[Choice]) {
    let Some(view) = find(root, key.as_str()) else {
        return;
    };
    let Some(popup) = view.downcast_ref::<NSPopUpButton>() else {
        return;
    };
    let Some(menu) = popup.menu() else { return };
    if old.iter().all(|choice| choice.group.is_none())
        && let Some((from, to)) = list::one_move(old, new)
        && let Some(item) = menu.itemAtIndex(from.cast_signed())
    {
        menu.removeItem(&item);
        menu.insertItem_atIndex(&item, to.cast_signed());
    } else {
        menu.removeAllItems();
        fill_popup(&menu, new, popup.mtm());
    }
}

fn fill_popup(list: &NSMenu, options: &[Choice], mtm: MainThreadMarker) {
    let mut group: Option<&str> = None;
    for option in options {
        if option.group.as_deref() != group {
            group = option.group.as_deref();
            if let Some(group) = group {
                list.addItem(&menu::heading(group, mtm));
            }
        }
        let item = NSMenuItem::new(mtm);
        item.setTitle(&text(&option.label));
        item.setIdentifier(Some(&text(option.key.as_str())));
        item.setEnabled(option.enabled);
        if let Some(icon) = &option.icon {
            item.setImage(images::image(icon, images::MENU).as_deref());
            if matches!(icon, viareto_ui_model::Icon::App { .. }) {
                menu::show_icon(&item);
            }
        }
        list.addItem(&item);
    }
}

fn choose(popup: &NSPopUpButton, chosen: Option<&Key>) {
    let item = chosen.and_then(|chosen| {
        popup.itemArray().iter().find(|item| {
            item.identifier()
                .is_some_and(|key| key.to_string() == chosen.as_str())
        })
    });
    popup.selectItem(item.as_deref());
}

/// A time of day, with the hours the way the system writes them.
fn clock(key: &Key, name: &str, mtm: MainThreadMarker) -> Retained<NSDatePicker> {
    let picker = NSDatePicker::new(mtm);
    picker.setDatePickerStyle(NSDatePickerStyle::TextFieldAndStepper);
    picker.setDatePickerElements(NSDatePickerElementFlags::HourMinute);
    // It holds a moment. This zone makes the time of day in it plain.
    picker.setTimeZone(Some(&NSTimeZone::timeZoneForSecondsFromGMT(0)));
    connect(&picker, key, name, mtm);
    picker
}

fn show_time(picker: &NSDatePicker, time: Time) {
    let seconds = (f64::from(time.hour) * 60.0 + f64::from(time.minute)) * 60.0;
    picker.setDateValue(&NSDate::dateWithTimeIntervalSinceReferenceDate(seconds));
}

/// Changes the time the way the user does.
#[cfg(feature = "probe")]
pub fn pick_time(picker: &NSDatePicker, time: Time) -> bool {
    show_time(picker, time);
    // SAFETY: the action and its target are the ones of the control.
    unsafe { picker.sendAction_to(picker.action(), picker.target().as_deref()) }
}

pub fn shown_time(picker: &NSDatePicker) -> Time {
    // A day begins at zero, and the control changes nothing but the time.
    let seconds = picker.dateValue().timeIntervalSinceReferenceDate();
    let minutes = seconds.div_euclid(60.0).rem_euclid(24.0 * 60.0);
    // Both parts are far below 256.
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let part = |part: f64| part as u8;
    Time {
        hour: part(minutes.div_euclid(60.0)),
        minute: part(minutes.rem_euclid(60.0)),
    }
}

fn field(key: &Key, name: &str, value: &TextField, mtm: MainThreadMarker) -> Retained<NSView> {
    // SAFETY of the delegates below: the target lives as long as the program.
    let target = Target::shared(mtm);
    let lines = match value.kind {
        TextKind::Lines(size) => Some((size, false)),
        TextKind::Code(size) => Some((size, true)),
        TextKind::Line | TextKind::Letter | TextKind::Search => None,
    };
    if let Some((size, is_code)) = lines {
        let scroll = NSTextView::scrollableTextView(mtm);
        let document = scroll.documentView();
        if let Some(view) = document
            .as_ref()
            .and_then(|view| view.downcast_ref::<NSTextView>())
        {
            if is_code {
                view.setFont(Some(&fixed_width(NSFont::systemFontSize())));
            }
            // The lines are arguments and code, never prose. The system would
            // make one dash of two, and other quotation marks.
            view.setAutomaticQuoteSubstitutionEnabled(false);
            view.setAutomaticDashSubstitutionEnabled(false);
            view.setAutomaticTextReplacementEnabled(false);
            view.setAutomaticSpellingCorrectionEnabled(false);
            view.setAutomaticLinkDetectionEnabled(false);
            view.setAutomaticDataDetectionEnabled(false);
            view.setAutomaticTextCompletionEnabled(false);
            view.setContinuousSpellCheckingEnabled(false);
            view.setGrammarCheckingEnabled(false);
            view.setSmartInsertDeleteEnabled(false);
            view.setRichText(false);
            view.setAllowsUndo(true);
            view.setIdentifier(Some(&text(key.as_str())));
            view.setAccessibilityLabel(Some(&text(name)));
            view.setDelegate(Some(ProtocolObject::from_ref(target)));
        }
        scroll.setBorderType(NSBorderType::BezelBorder);
        // About 70 letters of code.
        let is_wide = is_code && size == Size::Large;
        fix_width(&scroll, if is_wide { 560.0 } else { 440.0 });
        scroll
            .heightAnchor()
            .constraintEqualToConstant(match size {
                Size::Small => 64.0,
                Size::Medium => 140.0,
                Size::Large => 260.0,
            })
            .setActive(true);
        return scroll.into_super();
    }
    if value.kind == TextKind::Search {
        let field = NSSearchField::new(mtm);
        prepare_search(&field, key, name, &value.example, mtm);
        fix_width(&field, FIELD);
        return field.into_super().into_super().into_super();
    }
    let field = NSTextField::textFieldWithString(&text(""), mtm);
    field.setPlaceholderString(Some(&text(&value.example)));
    field.setIdentifier(Some(&text(key.as_str())));
    field.setAccessibilityLabel(Some(&text(name)));
    // SAFETY: see above.
    unsafe { field.setDelegate(Some(ProtocolObject::from_ref(target))) };
    if value.kind == TextKind::Letter {
        field.setTag(LETTER);
        field.setAlignment(objc2_app_kit::NSTextAlignment::Center);
        fix_width(&field, 32.0);
    } else {
        // A list makes it narrower.
        let width = field.widthAnchor().constraintEqualToConstant(FIELD);
        width.setPriority(NSLayoutPriorityDefaultHigh);
        width.setActive(true);
    }
    field.into_super().into_super()
}

/// Connects a search field, which can also be the one of a toolbar.
pub fn prepare_search(
    field: &NSSearchField,
    key: &Key,
    name: &str,
    example: &str,
    mtm: MainThreadMarker,
) {
    connect(field, key, name, mtm);
    field.setPlaceholderString(Some(&text(example)));
    // SAFETY: the target lives as long as the program.
    unsafe {
        NSTextField::setDelegate(field, Some(ProtocolObject::from_ref(Target::shared(mtm))));
    }
}

fn fixed_width(size: f64) -> Retained<NSFont> {
    // SAFETY: a constant of the system.
    NSFont::monospacedSystemFontOfSize_weight(size, unsafe { NSFontWeightRegular })
}

/// The control of a row without a value; [`set`] gives it one. `title` is the
/// text of a check box, which has its label on the right.
pub fn control(
    key: &Key,
    name: &str,
    title: &str,
    control: &Control,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    match control {
        Control::Switch(_) => switch(key, name, title, mtm).into_super().into_super(),
        Control::Choice { options, .. } => popup(key, name, options, mtm)
            .into_super()
            .into_super()
            .into_super(),
        Control::Text(value) => field(key, name, value, mtm),
        Control::Time(_) => clock(key, name, mtm).into_super().into_super(),
        Control::Value { code, .. } => {
            let field = NSTextField::wrappingLabelWithString(&text(""), mtm);
            if *code {
                field.setFont(Some(&fixed_width(NSFont::smallSystemFontSize())));
            }
            field.setIdentifier(Some(&text(key.as_str())));
            field.setPreferredMaxLayoutWidth(WORDS);
            field.into_super().into_super()
        }
        Control::Shortcut(texts) => recorder::view(key, name, texts, mtm),
        Control::Buttons(buttons) => {
            let views: Vec<_> = buttons
                .iter()
                .map(|description| button(description, mtm))
                .collect();
            let views: Vec<&NSView> = views.iter().map(|view| &***view as &NSView).collect();
            row(&views, 8.0, mtm).into_super()
        }
        Control::Items(items) => list::view(key, name, items, mtm),
        Control::Note {
            tone,
            spoken,
            text: explanation,
            buttons,
        } => {
            let words = column(
                &[
                    &heading(name, mtm),
                    &note(explanation, Tone::Secondary, mtm),
                ],
                2.0,
                mtm,
            );
            let symbol = match tone {
                Tone::Success => Symbol::Success,
                Tone::Warning => Symbol::Warning,
                Tone::Error => Symbol::Error,
                Tone::Plain | Tone::Secondary | Tone::Info => Symbol::Info,
            };
            let sign = NSImageView::new(mtm);
            sign.setImage(
                images::spoken_symbol(symbol, spoken.as_deref().unwrap_or_default()).as_deref(),
            );
            sign.setContentTintColor(Some(&images::color(*tone)));
            // For a screen reader the picture is the cell and not the view.
            if let Some(cell) = sign.cell() {
                cell.setAccessibilityElement(spoken.is_some());
            }
            let line = row(&[&sign, &words], 8.0, mtm);
            if !buttons.is_empty() {
                // The buttons of several notes stand below each other.
                fix_width(&words, WORDS);
            }
            for description in buttons {
                line.addArrangedSubview(&button(description, mtm));
            }
            line.into_super()
        }
    }
}

/// Text that the user has typed and the frame does not have.
pub type Late = Vec<(Key, String)>;

/// Brings the control of a row to the state of the description. `root` is a
/// view around it.
pub fn set(root: &NSView, key: &Key, enabled: bool, control: &Control, late: &mut Late) {
    let view = find(root, key.as_str());
    let buttons = |buttons: &[Button]| {
        for description in buttons {
            let button = find(root, description.key.as_str());
            if let Some(button) = button
                .as_ref()
                .and_then(|view| view.downcast_ref::<NSButton>())
            {
                button.setEnabled(enabled && description.enabled);
            }
        }
    };
    match control {
        Control::Buttons(descriptions)
        | Control::Note {
            buttons: descriptions,
            ..
        } => {
            buttons(descriptions);
            return;
        }
        Control::Items(items) => {
            buttons(&items.buttons);
            if let Some(view) = &view {
                list::set(view, items, enabled, late);
            }
            return;
        }
        _ => {}
    }
    let Some(view) = view else { return };
    if let Some(control) = view.downcast_ref::<NSControl>() {
        control.setEnabled(enabled);
    }
    match control {
        Control::Switch(is_on) => {
            if let Some(button) = view.downcast_ref::<NSButton>() {
                button.setState(if *is_on {
                    NSControlStateValueOn
                } else {
                    NSControlStateValueOff
                });
            }
        }
        Control::Choice { chosen, .. } => {
            if let Some(popup) = view.downcast_ref::<NSPopUpButton>() {
                choose(popup, chosen.as_ref());
            }
        }
        Control::Text(value) => set_text(&view, key, &value.text, late),
        Control::Time(time) => {
            if let Some(picker) = view.downcast_ref::<NSDatePicker>()
                && shown_time(picker) != *time
            {
                show_time(picker, *time);
            }
        }
        Control::Value {
            text: value, tone, ..
        } => {
            if let Some(field) = view.downcast_ref::<NSTextField>() {
                field.setStringValue(&text(value));
                field.setTextColor(Some(&images::color(*tone)));
            }
        }
        Control::Shortcut(recorder) => {
            if let Some(button) = view.downcast_ref::<RecordButton>() {
                button.set(recorder.shortcut.as_ref());
                button.enable(enabled);
            }
        }
        Control::Buttons(_) | Control::Items(_) | Control::Note { .. } => {}
    }
}

/// A field with the focus keeps what the user typed.
fn set_text(view: &NSView, key: &Key, value: &str, late: &mut Late) {
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        let shown = field.stringValue().to_string();
        if shown == value {
            return;
        }
        if field.currentEditor().is_some() {
            late.push((key.clone(), shown));
        } else {
            field.setStringValue(&text(value));
        }
    } else if let Some(lines) = view.downcast_ref::<NSTextView>() {
        let shown = lines.string().to_string();
        if shown == value {
            return;
        }
        let has_focus = lines
            .window()
            .and_then(|window| window.firstResponder())
            .is_some_and(|first| first.downcast_ref::<NSView>() == Some(view));
        if has_focus {
            late.push((key.clone(), shown));
        } else {
            lines.setString(&text(value));
        }
    }
}

/// A language chosen in the window can differ from AppKit's. A stack
/// and its controls have their own reading directions.
pub fn direction(root: &NSView, rtl: bool) {
    use objc2_app_kit::{NSControl, NSTextAlignment, NSUserInterfaceLayoutDirection as Direction};

    fn arrange(view: &NSView, direction: Direction) {
        if view.userInterfaceLayoutDirection() != direction {
            view.setUserInterfaceLayoutDirection(direction);
            if let Some(field) = view.downcast_ref::<NSTextField>()
                && !field.isEditable()
                && field.alignment() != NSTextAlignment::Center
            {
                field.setAlignment(if direction == Direction::RightToLeft {
                    NSTextAlignment::Right
                } else {
                    NSTextAlignment::Left
                });
            }
        }
        // The view positions the control. Its cell positions the check
        // mark and the title inside it, separately on macOS 26.
        if let Some(control) = view.downcast_ref::<NSControl>() {
            if let Some(cell) = control.cell()
                && cell.userInterfaceLayoutDirection() != direction
            {
                cell.setUserInterfaceLayoutDirection(direction);
            }
            // On macOS 26 ImageLeading can still follow the language of
            // the desktop when the window uses another one.
            if control.tag() == SWITCH
                && let Some(button) = control.downcast_ref::<NSButton>()
            {
                button.setImagePosition(if direction == Direction::RightToLeft {
                    NSCellImagePosition::ImageRight
                } else {
                    NSCellImagePosition::ImageLeft
                });
            }
        } else {
            for child in view.subviews() {
                arrange(&child, direction);
            }
        }
    }

    let direction = if rtl {
        Direction::RightToLeft
    } else {
        Direction::LeftToRight
    };
    if rtl || root.userInterfaceLayoutDirection() != direction {
        arrange(root, direction);
    }
}

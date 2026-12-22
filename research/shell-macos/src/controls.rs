//! One control per kind, and the object that all of them report to.

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, ProtocolObject};
use objc2::{DefinedClass as _, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::*;
use objc2_foundation::{NSNotification, NSObjectProtocol, NSSize, NSString};
use viareto_ui_model::{
    Badge, Button, ButtonLook, ButtonRole, Change, Choice, Control, Icon, KeyName, Modifier,
    Shortcut, Symbol, TextKind, Tone,
};

use crate::used;

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and the class has no
    // `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ()]
    pub struct Target;

    unsafe impl NSObjectProtocol for Target {}

    impl Target {
        #[unsafe(method(act:))]
        fn act(&self, sender: &AnyObject) {
            let Some(control) = sender.downcast_ref::<NSControl>() else { return };
            let Some(key) = control.identifier() else { return };
            let change = if let Some(popup) = control.downcast_ref::<NSPopUpButton>() {
                let Some(chosen) = popup.selectedItem().and_then(|item| item.identifier()) else {
                    return;
                };
                Change::Chosen(chosen.to_string().as_str().into())
            } else if let Some(switch) = control.downcast_ref::<NSSwitch>() {
                Change::Switched(switch.state() == NSControlStateValueOn)
            } else {
                Change::Pressed(Vec::new())
            };
            used(&key.to_string(), change);
        }
    }

    unsafe impl NSControlTextEditingDelegate for Target {
        #[unsafe(method(controlTextDidChange:))]
        fn text_changed(&self, notification: &NSNotification) {
            let Some(object) = notification.object() else { return };
            let Some(field) = object.downcast_ref::<NSTextField>() else { return };
            if let Some(key) = field.identifier() {
                used(&key.to_string(), Change::Typed(field.stringValue().to_string()));
            }
        }
    }

    unsafe impl NSTextFieldDelegate for Target {}
);

impl Target {
    /// The one object for all controls. A control does not keep its target
    /// alive, so this one lives as long as the program.
    pub fn shared(mtm: MainThreadMarker) -> &'static Target {
        thread_local! {
            static SHARED: std::cell::OnceCell<&'static Target> = const { std::cell::OnceCell::new() };
        }
        SHARED.with(|shared| {
            *shared.get_or_init(|| {
                let this = Target::alloc(mtm).set_ivars(());
                // SAFETY: `init` of NSObject is the designated initializer.
                let this: Retained<Target> = unsafe { msg_send![super(this), init] };
                let _: &() = this.ivars();
                Box::leak(Box::new(this))
            })
        })
    }
}

pub fn text(string: &str) -> Retained<NSString> {
    NSString::from_str(string)
}

fn connect(control: &NSControl, key: &str, label: &str, mtm: MainThreadMarker) {
    control.setIdentifier(Some(&text(key)));
    control.setAccessibilityLabel(Some(&text(label)));
    // SAFETY: the target lives as long as the program and has the method.
    unsafe {
        control.setTarget(Some(Target::shared(mtm)));
        control.setAction(Some(sel!(act:)));
    }
}

pub fn symbol(symbol: Symbol) -> &'static str {
    match symbol {
        Symbol::Add => "plus",
        Symbol::Remove => "minus",
        Symbol::Edit => "pencil",
        Symbol::Duplicate => "plus.square.on.square",
        Symbol::Copy => "doc.on.doc",
        Symbol::Share => "square.and.arrow.up",
        Symbol::Open => "arrow.up.forward.app",
        Symbol::Ask => "questionmark.circle",
        Symbol::PrivateWindow => "eyeglasses",
        Symbol::NewWindow => "macwindow.badge.plus",
        Symbol::Browser => "globe",
        Symbol::App => "app",
        Symbol::Rule => "arrow.triangle.branch",
        Symbol::Script => "curlybraces",
        Symbol::Link => "link",
        Symbol::Keyboard => "keyboard",
        Symbol::History => "clock",
        Symbol::Log => "list.bullet.rectangle",
        Symbol::Settings => "gearshape",
        Symbol::Advanced => "slider.horizontal.3",
        Symbol::Info => "info.circle",
        Symbol::Success => "checkmark.circle",
        Symbol::Warning => "exclamationmark.triangle",
        Symbol::Error => "xmark.octagon",
    }
}

fn system_symbol(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(&text(name), None)
}

/// The samples name apps that do not exist, so the prototype takes two that
/// every Mac has.
pub fn image(icon: &Icon, size: f64) -> Option<Retained<NSImage>> {
    let image = match icon {
        Icon::App { id, .. } => {
            let stand_in = match id.as_str() {
                "firefox" => "/System/Applications/Utilities/Terminal.app",
                "chrome" => "/System/Applications/Preview.app",
                _ => "/System/Applications/TextEdit.app",
            };
            let image = NSWorkspace::sharedWorkspace().iconForFile(&text(stand_in));
            image.setSize(NSSize::new(size, size));
            image
        }
        Icon::File(file) => NSImage::initWithContentsOfFile(
            <NSImage as objc2::AnyThread>::alloc(),
            &text(&file.to_string_lossy()),
        )?,
        Icon::Symbol(meaning) => system_symbol(symbol(*meaning))?,
        Icon::Viareto(_) => system_symbol("arrow.triangle.branch")?,
    };
    Some(image)
}

pub fn color(tone: Tone) -> Retained<NSColor> {
    match tone {
        Tone::Plain => NSColor::labelColor(),
        Tone::Secondary | Tone::Info => NSColor::secondaryLabelColor(),
        Tone::Success => NSColor::systemGreenColor(),
        Tone::Warning => NSColor::systemOrangeColor(),
        Tone::Error => NSColor::systemRedColor(),
    }
}

pub fn label(string: &str, mtm: MainThreadMarker) -> Retained<NSTextField> {
    NSTextField::labelWithString(&text(string), mtm)
}

/// Smaller text that wraps.
pub fn note(string: &str, tone: Tone, mtm: MainThreadMarker) -> Retained<NSTextField> {
    let field = NSTextField::wrappingLabelWithString(&text(string), mtm);
    field.setFont(Some(&NSFont::systemFontOfSize(
        NSFont::smallSystemFontSize(),
    )));
    field.setTextColor(Some(&color(tone)));
    field.setSelectable(false);
    field.setPreferredMaxLayoutWidth(340.0);
    field
}

fn flags(modifiers: &[Modifier]) -> NSEventModifierFlags {
    modifiers
        .iter()
        .fold(NSEventModifierFlags::empty(), |flags, modifier| {
            flags
                | match modifier {
                    Modifier::Control => NSEventModifierFlags::Control,
                    Modifier::Alt => NSEventModifierFlags::Option,
                    Modifier::Shift => NSEventModifierFlags::Shift,
                    Modifier::Command => NSEventModifierFlags::Command,
                    Modifier::Fn => NSEventModifierFlags::Function,
                }
        })
}

pub fn button(description: &Button, mtm: MainThreadMarker) -> Retained<NSButton> {
    // SAFETY: no target is set here.
    let button = unsafe {
        NSButton::buttonWithTitle_target_action(&text(&description.label), None, None, mtm)
    };
    connect(&button, description.key.as_str(), &description.label, mtm);
    button.setEnabled(description.enabled);
    match description.role {
        ButtonRole::Default => button.setKeyEquivalent(&text("\r")),
        ButtonRole::Cancel => button.setKeyEquivalent(&text("\u{1b}")),
        ButtonRole::Destructive => button.setHasDestructiveAction(true),
        ButtonRole::Normal => {}
    }
    if let Some(Shortcut {
        modifiers,
        key: KeyName::Character(key),
    }) = &description.shortcut
    {
        button.setKeyEquivalent(&text(&key.to_string()));
        button.setKeyEquivalentModifierMask(flags(modifiers));
    }
    match description.look {
        ButtonLook::Button => {}
        ButtonLook::Link => {
            button.setBordered(false);
            button.setContentTintColor(Some(&NSColor::linkColor()));
        }
        ButtonLook::Icon => {
            if let Some(icon) = &description.icon {
                button.setImage(image(icon, 16.0).as_deref());
                button.setImagePosition(NSCellImagePosition::ImageOnly);
            }
            button.setToolTip(Some(&text(&description.label)));
        }
    }
    button
}

pub fn row(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let views = objc2_foundation::NSArray::from_slice(views);
    let stack = NSStackView::stackViewWithViews(&views, mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Horizontal);
    stack.setSpacing(spacing);
    stack
}

pub fn column(views: &[&NSView], spacing: f64, mtm: MainThreadMarker) -> Retained<NSStackView> {
    let stack = row(views, spacing, mtm);
    stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
    stack.setAlignment(NSLayoutAttribute::Leading);
    stack
}

pub fn width(view: &NSView, width: f64) {
    view.widthAnchor()
        .constraintEqualToConstant(width)
        .setActive(true);
}

pub fn height(view: &NSView, height: f64) {
    view.heightAnchor()
        .constraintEqualToConstant(height)
        .setActive(true);
}

fn popup(
    key: &str,
    name: &str,
    options: &[Choice],
    chosen: Option<&str>,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    let popup = NSPopUpButton::initWithFrame_pullsDown(
        NSPopUpButton::alloc(mtm),
        Default::default(),
        false,
    );
    let menu = popup.menu().expect("a pop-up button has a menu");
    menu.setAutoenablesItems(false);
    let mut group: Option<&str> = None;
    for option in options {
        if option.group.as_deref() != group {
            group = option.group.as_deref();
            if let Some(group) = group {
                menu.addItem(&NSMenuItem::sectionHeaderWithTitle(&text(group), mtm));
            }
        }
        let item = NSMenuItem::new(mtm);
        item.setTitle(&text(&option.label));
        item.setIdentifier(Some(&text(option.key.as_str())));
        item.setEnabled(option.enabled);
        if let Some(icon) = &option.icon {
            item.setImage(image(icon, 16.0).as_deref());
        }
        menu.addItem(&item);
        if chosen == Some(option.key.as_str()) {
            popup.selectItem(Some(&item));
        }
    }
    connect(&popup, key, name, mtm);
    popup.into_super().into_super().into_super()
}

/// The control of a row, without its label.
pub fn control(
    key: &str,
    name: &str,
    enabled: bool,
    control: &Control,
    mtm: MainThreadMarker,
) -> Retained<NSView> {
    match control {
        Control::Switch(on) => {
            let switch = NSSwitch::new(mtm);
            switch.setState(if *on {
                NSControlStateValueOn
            } else {
                NSControlStateValueOff
            });
            switch.setControlSize(NSControlSize::Small);
            switch.setEnabled(enabled);
            connect(&switch, key, name, mtm);
            switch.into_super().into_super()
        }
        Control::Choice { options, chosen } => popup(
            key,
            name,
            options,
            chosen.as_ref().map(|key| key.as_str()),
            mtm,
        ),
        Control::App {
            apps,
            chosen,
            manual,
        } => {
            let list = popup(
                key,
                name,
                apps,
                chosen.as_ref().map(|key| key.as_str()),
                mtm,
            );
            match manual {
                Some(manual) => {
                    let field = line("", manual, TextKind::Line, mtm);
                    row(&[&list, &field], 8.0, mtm).into_super()
                }
                None => list,
            }
        }
        Control::Text(field) => match field.kind {
            TextKind::Lines(_) | TextKind::Code(_) => {
                let scroll = NSTextView::scrollableTextView(mtm);
                if let Some(view) = scroll.documentView()
                    && let Some(view) = view.downcast_ref::<NSTextView>()
                {
                    view.setString(&text(&field.text));
                    if matches!(field.kind, TextKind::Code(_)) {
                        view.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(
                            NSFont::systemFontSize(),
                            // SAFETY: a constant of the system.
                            unsafe { NSFontWeightRegular },
                        )));
                        view.setAutomaticQuoteSubstitutionEnabled(false);
                        view.setAutomaticDashSubstitutionEnabled(false);
                    }
                    view.setAccessibilityLabel(Some(&text(name)));
                }
                scroll.setBorderType(NSBorderType::BezelBorder);
                width(&scroll, 420.0);
                height(&scroll, 140.0);
                scroll.into_super()
            }
            kind => {
                let view = line(&field.text, &field.example, kind, mtm);
                view.setIdentifier(Some(&text(key)));
                view.setAccessibilityLabel(Some(&text(name)));
                view.setEnabled(enabled);
                view.into_super().into_super()
            }
        },
        Control::Value {
            text: value,
            tone,
            code,
        } => {
            let field = NSTextField::wrappingLabelWithString(&text(value), mtm);
            field.setTextColor(Some(&color(*tone)));
            if *code {
                field.setFont(Some(&NSFont::monospacedSystemFontOfSize_weight(
                    NSFont::smallSystemFontSize(),
                    // SAFETY: a constant of the system.
                    unsafe { NSFontWeightRegular },
                )));
            }
            field.setPreferredMaxLayoutWidth(420.0);
            field.into_super().into_super()
        }
        Control::Buttons(buttons) => {
            let views: Vec<_> = buttons
                .iter()
                .map(|description| {
                    let view = button(description, mtm);
                    view.setEnabled(enabled && description.enabled);
                    view
                })
                .collect();
            let views: Vec<&NSView> = views.iter().map(|view| &***view as &NSView).collect();
            row(&views, 8.0, mtm).into_super()
        }
        Control::Shortcut(recorder) => {
            // A field of the system for this does not exist. The prototype
            // shows the state without recording.
            let value = recorder
                .shortcut
                .as_ref()
                .map_or_else(|| recorder.empty.clone(), written);
            let field = line(&value, "", TextKind::Line, mtm);
            field.setAccessibilityLabel(Some(&text(name)));
            field.into_super().into_super()
        }
        Control::Items(items) => crate::list::view(key, name, items, mtm),
        Control::Note {
            tone,
            text: explanation,
            buttons,
        } => {
            let title = label(name, mtm);
            title.setFont(Some(
                &NSFont::boldSystemFontOfSize(NSFont::systemFontSize()),
            ));
            let body = column(
                &[&title, &note(explanation, Tone::Secondary, mtm)],
                2.0,
                mtm,
            );
            let sign = match tone {
                Tone::Success => Symbol::Success,
                Tone::Warning => Symbol::Warning,
                Tone::Error => Symbol::Error,
                _ => Symbol::Info,
            };
            let sign_view = NSImageView::new(mtm);
            sign_view.setImage(system_symbol(symbol(sign)).as_deref());
            sign_view.setContentTintColor(Some(&color(*tone)));
            let line = row(&[&sign_view, &body], 8.0, mtm);
            for description in buttons {
                line.addArrangedSubview(&button(description, mtm));
            }
            line.into_super()
        }
    }
}

fn line(
    value: &str,
    example: &str,
    kind: TextKind,
    mtm: MainThreadMarker,
) -> Retained<NSTextField> {
    let field = if kind == TextKind::Search {
        NSSearchField::new(mtm).into_super()
    } else {
        NSTextField::textFieldWithString(&text(""), mtm)
    };
    field.setStringValue(&text(value));
    field.setPlaceholderString(Some(&text(example)));
    // SAFETY: the delegate lives as long as the program.
    unsafe { field.setDelegate(Some(ProtocolObject::from_ref(Target::shared(mtm)))) };
    width(
        &field,
        if kind == TextKind::Letter {
            32.0
        } else {
            260.0
        },
    );
    field
}

/// A combination of keys the way macOS writes it.
fn written(shortcut: &Shortcut) -> String {
    let mut text = String::new();
    for (modifier, sign) in [
        (Modifier::Control, '⌃'),
        (Modifier::Alt, '⌥'),
        (Modifier::Shift, '⇧'),
        (Modifier::Command, '⌘'),
    ] {
        if shortcut.modifiers.contains(&modifier) {
            text.push(sign);
        }
    }
    match shortcut.key {
        KeyName::Character(key) => text.extend(key.to_uppercase()),
        KeyName::Function(number) => text.push_str(&format!("F{number}")),
        other => text.push_str(&format!("{other:?}")),
    }
    text
}

/// The initials of a profile on a small disc.
pub fn badge(badge: &Badge, mtm: MainThreadMarker) -> Option<Retained<NSTextField>> {
    let Badge::Initials(initials) = badge else {
        return None;
    };
    let field = label(initials, mtm);
    field.setFont(Some(&NSFont::boldSystemFontOfSize(9.0)));
    field.setTextColor(Some(&NSColor::secondaryLabelColor()));
    Some(field)
}

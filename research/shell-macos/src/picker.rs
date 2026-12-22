//! The picker: a panel that takes the keyboard without making Viareto the
//! active app.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::*;
use objc2_foundation::{NSEdgeInsets, NSObjectProtocol, NSPoint, NSRect, NSSize};
use viareto_ui_model::{Button, Picker, PickerEntry, Size, Tone};

use crate::controls::{button, column, image, label, note, row, text, width};

define_class!(
    // SAFETY: the two methods only answer a question or report a key, which
    // NSPanel allows. The class has no `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    struct Panel;

    unsafe impl NSObjectProtocol for Panel {}

    impl Panel {
        /// A panel without a title bar refuses the keyboard otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(cancelOperation:))]
        fn cancel(&self, _: Option<&objc2::runtime::AnyObject>) {
            println!("Dismissed");
            self.orderOut(None);
        }
    }
);

pub fn window(mtm: MainThreadMarker, picker: &Picker) -> Retained<NSWindow> {
    let this = Panel::alloc(mtm).set_ivars(());
    let frame = NSRect::new(NSPoint::new(400.0, 400.0), NSSize::new(320.0, 160.0));
    // SAFETY: the designated initializer of NSPanel, with its argument types.
    let panel: Retained<Panel> = unsafe {
        msg_send![super(this), initWithContentRect: frame,
            styleMask: NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Borderless,
            backing: NSBackingStoreType::Buffered, defer: false]
    };
    panel.setLevel(NSPopUpMenuWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(true);
    // SAFETY: the caller keeps the panel.
    unsafe { panel.setReleasedWhenClosed(false) };
    let window = panel.into_super().into_super();
    fill(mtm, &window, picker);
    window
}

/// Puts new content into the panel.
pub fn fill(mtm: MainThreadMarker, window: &NSWindow, picker: &Picker) {
    let entries = row(&[], 4.0, mtm);
    let mut first = None;
    for entry in &picker.entries {
        let (cell, choose) = cell(entry, picker, mtm);
        entries.addArrangedSubview(&cell);
        if picker.focus.as_ref() == Some(&entry.key) {
            first = Some(choose);
        }
    }
    let content = column(&[], 8.0, mtm);
    content.setAlignment(NSLayoutAttribute::CenterX);
    if let Some(link) = &picker.link {
        let view = label(link, mtm);
        view.setTextColor(Some(&NSColor::secondaryLabelColor()));
        view.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        content.addArrangedSubview(&view);
    }
    content.addArrangedSubview(&entries);
    let foot = row(&[], 6.0, mtm);
    if let Some((tone, words)) = &picker.note {
        foot.addArrangedSubview(&note(words, *tone, mtm));
    }
    for action in &picker.actions {
        foot.addArrangedSubview(&button(&action.button, mtm));
    }
    content.addArrangedSubview(&foot);
    content.setEdgeInsets(NSEdgeInsets {
        top: 14.0,
        left: 16.0,
        bottom: 12.0,
        right: 16.0,
    });

    let back = NSVisualEffectView::new(mtm);
    back.setMaterial(NSVisualEffectMaterial::Popover);
    back.setState(NSVisualEffectState::Active);
    back.setWantsLayer(true);
    if let Some(layer) = back.layer() {
        // SAFETY: both methods take the value that is passed.
        unsafe {
            let () = msg_send![&layer, setCornerRadius: 14.0_f64];
            let () = msg_send![&layer, setMasksToBounds: true];
        }
    }
    back.setAccessibilityLabel(Some(&text(&picker.label)));
    content.setTranslatesAutoresizingMaskIntoConstraints(false);
    back.addSubview(&content);
    for (one, other) in [
        (content.leadingAnchor(), back.leadingAnchor()),
        (content.trailingAnchor(), back.trailingAnchor()),
    ] {
        one.constraintEqualToAnchor(&other).setActive(true);
    }
    for (one, other) in [
        (content.topAnchor(), back.topAnchor()),
        (content.bottomAnchor(), back.bottomAnchor()),
    ] {
        one.constraintEqualToAnchor(&other).setActive(true);
    }
    let size = content.fittingSize();
    window.setContentView(Some(&back));
    window.setContentSize(size);
    if let Some(first) = first {
        window.setInitialFirstResponder(Some(&first));
        window.makeFirstResponder(Some(&first));
    }
}

fn cell(
    entry: &PickerEntry,
    picker: &Picker,
    mtm: MainThreadMarker,
) -> (Retained<NSView>, Retained<NSButton>) {
    let size = match picker.icon_size {
        Size::Small => 32.0,
        Size::Medium => 48.0,
        Size::Large => 64.0,
    };
    let mut description = Button::new(entry.key.clone(), entry.label.clone());
    description.enabled = true;
    let choose = button(&description, mtm);
    choose.setBordered(false);
    choose.setTitle(&text(&entry.name));
    choose.setImage(image(&entry.icon, size).as_deref());
    choose.setImagePosition(if picker.show_names {
        NSCellImagePosition::ImageAbove
    } else {
        NSCellImagePosition::ImageOnly
    });
    choose.setToolTip(Some(&text(&entry.label)));
    if let Some(digit) = entry.digit {
        choose.setKeyEquivalent(&text(&digit.to_string()));
        choose.setKeyEquivalentModifierMask(NSEventModifierFlags::empty());
    }
    width(&choose, size + 40.0);
    let hint: Vec<String> = entry
        .digit
        .into_iter()
        .chain(entry.letter)
        .map(|key| key.to_uppercase().to_string())
        .collect();
    let cell = column(
        &[&choose, &note(&hint.join("  "), Tone::Secondary, mtm)],
        2.0,
        mtm,
    );
    cell.setAlignment(NSLayoutAttribute::CenterX);
    (cell.into_super(), choose)
}

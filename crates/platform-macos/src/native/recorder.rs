//! The control for a shortcut: a button that takes the next keys.
//!
//! macOS has such a field in its own settings, but not in AppKit. This is a
//! push button with the keys as its title, and a small one that removes them.

use std::cell::{OnceCell, RefCell};
use std::ptr::{NonNull, null_mut};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol};
use objc2::{
    DefinedClass as _, MainThreadMarker, MainThreadOnly, Message as _, define_class, msg_send, sel,
};
use objc2_app_kit::{
    NSAccessibility as _, NSBezelStyle, NSButton, NSButtonType, NSCellImagePosition, NSColor,
    NSEvent, NSEventMask, NSEventType, NSImage, NSUserInterfaceItemIdentification as _, NSView,
};
use viareto_ui_model::{Change, Key, KeyName, Recorder, Shortcut};

use super::{controls, hot_keys, keyboard, modifiers, text, with};

const WIDTH: f64 = 160.0;

pub struct Parts {
    /// What the shortcut is for.
    name: String,
    /// The texts of the control.
    texts: Recorder,
    shortcut: RefCell<Option<Shortcut>>,
    remove: OnceCell<Retained<NSButton>>,
}

define_class!(
    // SAFETY: NSButton allows subclasses, and the class has no `Drop`. NSView
    // documents `viewDidMoveToWindow` for overriding.
    #[unsafe(super(NSButton))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Parts]
    pub struct RecordButton;

    unsafe impl NSObjectProtocol for RecordButton {}

    impl RecordButton {
        #[unsafe(method(record:))]
        fn record(&self, _: Option<&AnyObject>) {
            let is_recording = self.is_recording();
            stop(self.mtm());
            if !is_recording {
                self.start();
            }
        }

        #[unsafe(method(remove:))]
        fn remove(&self, _: Option<&AnyObject>) {
            stop(self.mtm());
            self.set(None);
            controls::report(self, Change::Recorded(None));
        }

        /// A page that goes away must not keep the keys.
        #[unsafe(method(viewDidMoveToWindow))]
        fn moved(&self) {
            // SAFETY: NSView has the method.
            let () = unsafe { msg_send![super(self), viewDidMoveToWindow] };
            if self.window().is_none() && self.is_recording() {
                stop(self.mtm());
            }
        }
    }
);

/// The keyboard goes to a button.
pub struct Recording {
    button: Retained<RecordButton>,
    monitor: Retained<AnyObject>,
    /// The keys that are down now, with the number of the last one.
    pressed: Option<(u16, Shortcut)>,
}

/// The control of a row, without its value.
pub fn view(key: &Key, name: &str, texts: &Recorder, mtm: MainThreadMarker) -> Retained<NSView> {
    let button = RecordButton::alloc(mtm).set_ivars(Parts {
        name: name.to_owned(),
        texts: texts.clone(),
        shortcut: RefCell::default(),
        remove: OnceCell::new(),
    });
    // SAFETY: `init` is an initializer that the class has from NSButton.
    let button: Retained<RecordButton> = unsafe { msg_send![super(button), init] };
    button.setButtonType(NSButtonType::MomentaryPushIn);
    button.setBezelStyle(NSBezelStyle::Push);
    button.setIdentifier(Some(&text(key.as_str())));
    // SAFETY: the button has the method. It does not keep itself alive.
    unsafe {
        button.setTarget(Some(&button));
        button.setAction(Some(sel!(record:)));
    }
    controls::fix_width(&button, WIDTH);

    let sign = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &text("xmark.circle.fill"),
        None,
    );
    // SAFETY: no target is set here.
    let remove =
        unsafe { NSButton::buttonWithTitle_target_action(&text(&texts.clear), None, None, mtm) };
    remove.setImage(sign.as_deref());
    remove.setImagePosition(NSCellImagePosition::ImageOnly);
    remove.setBordered(false);
    remove.setContentTintColor(Some(&NSColor::secondaryLabelColor()));
    remove.setToolTip(Some(&text(&texts.clear)));
    remove.setAccessibilityLabel(Some(&text(&format!("{}: {}", texts.clear, name))));
    remove.setIdentifier(Some(&text(&remove_key(key))));
    // SAFETY: the button for recording has the method. Both are in one row,
    // and a target is not kept alive.
    unsafe {
        remove.setTarget(Some(&button));
        remove.setAction(Some(sel!(remove:)));
    }
    let row = controls::row(&[&button, &remove], 6.0, mtm);
    let _ = button.ivars().remove.set(remove);
    button.draw();
    row.into_super()
}

/// The identifier of the button that removes the shortcut.
pub fn remove_key(key: &Key) -> String {
    format!("remove:{key}")
}

/// Ends the recording without a result.
pub fn stop(mtm: MainThreadMarker) {
    if let Some(recording) = with(|state| state.recording.take()) {
        // SAFETY: the monitor is the one that the system gave.
        unsafe { NSEvent::removeMonitor(&recording.monitor) };
        recording.button.draw();
        hot_keys::resume(mtm);
    }
}

impl RecordButton {
    /// Shows this shortcut, once nobody records another one.
    pub fn set(&self, shortcut: Option<&Shortcut>) {
        self.ivars().shortcut.replace(shortcut.cloned());
        self.draw();
    }

    pub fn enable(&self, enabled: bool) {
        self.setEnabled(enabled);
        if let Some(remove) = self.ivars().remove.get() {
            remove.setEnabled(enabled);
        }
        if !enabled && self.is_recording() {
            stop(self.mtm());
        }
    }

    fn is_recording(&self) -> bool {
        with(|state| {
            let recording = state.recording.as_ref();
            recording.is_some_and(|recording| std::ptr::eq(&*recording.button, self))
        })
    }

    fn draw(&self) {
        let parts = self.ivars();
        let shortcut = parts.shortcut.borrow();
        if !self.is_recording() {
            self.title(&match &*shortcut {
                Some(shortcut) => keyboard::written(shortcut, self.mtm()),
                None => parts.texts.empty.clone(),
            });
        }
        if let Some(remove) = parts.remove.get() {
            remove.setHidden(shortcut.is_none());
        }
    }

    fn title(&self, title: &str) {
        self.setTitle(&text(title));
        let label = format!("{}: {title}", self.ivars().name);
        self.setAccessibilityLabel(Some(&text(&label)));
    }

    fn start(&self) {
        let mtm = self.mtm();
        let seen = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: the system passes an event that lives for the call.
            let is_ours = saw(unsafe { event.as_ref() }, mtm);
            if is_ours { null_mut() } else { event.as_ptr() }
        });
        let wanted = NSEventMask::KeyDown
            | NSEventMask::KeyUp
            | NSEventMask::FlagsChanged
            | NSEventMask::LeftMouseDown
            | NSEventMask::RightMouseDown
            | NSEventMask::OtherMouseDown;
        // SAFETY: the block returns null or the event that it got.
        let monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(wanted, &seen) };
        let Some(monitor) = monitor else { return };
        // The keys of a shortcut that is set can be recorded again.
        hot_keys::pause();
        with(|state| {
            state.recording = Some(Recording {
                button: self.retain(),
                monitor,
                pressed: None,
            });
        });
        if let Some(window) = self.window() {
            window.makeFirstResponder(Some(self));
        }
        self.title(&self.ivars().texts.waiting);
    }
}

/// Something happened in this application while a button records. Whether it
/// was for the button.
fn saw(event: &NSEvent, mtm: MainThreadMarker) -> bool {
    let recording = with(|state| {
        let recording = state.recording.as_ref()?;
        Some((recording.button.clone(), recording.pressed.clone()))
    });
    let Some((button, pressed)) = recording else {
        return false;
    };
    let kind = event.r#type();
    if kind == NSEventType::FlagsChanged {
        if pressed.is_none() {
            let held = keyboard::held(&modifiers(event.modifierFlags()));
            button.title(if held.is_empty() {
                &button.ivars().texts.waiting
            } else {
                &held
            });
        }
        return false;
    }
    if kind == NSEventType::KeyUp {
        // The keys count when they are up again. Until then the keyboard
        // repeats them, and the system would take that for a press of the new
        // shortcut.
        let Some((_, shortcut)) = pressed.filter(|(code, _)| *code == event.keyCode()) else {
            return false;
        };
        stop(mtm);
        button.set(Some(&shortcut));
        controls::report(&button, Change::Recorded(Some(shortcut)));
        return true;
    }
    if kind != NSEventType::KeyDown {
        // A click on the button itself ends the recording as well.
        if !is_on(event, &button, mtm) {
            stop(mtm);
        }
        return false;
    }
    if event.isARepeat() {
        return true;
    }
    let held = modifiers(event.modifierFlags());
    let Some(key) = keyboard::key(event.keyCode()) else {
        return true;
    };
    match key {
        KeyName::Place("Escape") if held.is_empty() => stop(mtm),
        KeyName::Place("Backspace" | "Delete") if held.is_empty() => {
            // SAFETY: no sender is passed.
            unsafe { msg_send![&*button, remove: Option::<&AnyObject>::None] }
        }
        // The focus goes on.
        KeyName::Place("Tab") if held.is_empty() || held == [viareto_ui_model::Modifier::Shift] => {
            stop(mtm);
            return false;
        }
        _ => {
            let shortcut = Shortcut::new(&held, key);
            button.title(&keyboard::written(&shortcut, mtm));
            with(|state| {
                if let Some(recording) = &mut state.recording {
                    recording.pressed = Some((event.keyCode(), shortcut));
                }
            });
        }
    }
    true
}

fn is_on(event: &NSEvent, button: &NSButton, mtm: MainThreadMarker) -> bool {
    let same_window = event.window(mtm).is_some_and(|window| {
        button
            .window()
            .is_some_and(|of| std::ptr::eq(&*window, &*of))
    });
    let place = button.convertPoint_fromView(event.locationInWindow(), None);
    let area = button.bounds();
    same_window
        && (0.0..area.size.width).contains(&(place.x - area.origin.x))
        && (0.0..area.size.height).contains(&(place.y - area.origin.y))
}

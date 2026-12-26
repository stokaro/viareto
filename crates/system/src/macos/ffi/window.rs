//! The title of a window of another app, through the accessibility interface.
//! The user has to allow it, and nothing else in Viareto uses it.
//! <https://developer.apple.com/documentation/applicationservices/axuielement_h>
//!
//! The rules it keeps:
//!
//! - The interface asks the other app and waits for its answer, so every
//!   element gets a limit before the first question.
//! - A function named `Copy` writes an owned object into a pointer of ours. The
//!   object is checked for its type before it is read as that type.

use std::ptr::{self, NonNull};

use objc2_application_services::{
    AXError, AXIsProcessTrusted, AXIsProcessTrustedWithOptions, AXUIElement,
    kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, ConcreteType,
};

/// In seconds. The user waits for the link, and an app that is busy answers
/// nobody.
const PATIENCE: f32 = 0.25;

/// Whether the user allows this program to read the windows of other apps.
pub fn is_allowed() -> bool {
    // SAFETY: the function takes nothing.
    unsafe { AXIsProcessTrusted() }
}

/// Shows the question of the system, unless the user has allowed it. The
/// answer comes later, and nobody tells it.
pub fn ask() {
    // SAFETY: the system defines this text for as long as the program runs.
    let name = unsafe { kAXTrustedCheckOptionPrompt };
    let options = CFDictionary::from_slices(&[name], &[CFBoolean::new(true)]);
    // SAFETY: the dictionary has a text for its key and the value that the
    // function expects for it.
    unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) };
}

/// The title of the window in which the user was last in this app.
pub fn title(process: i32) -> Option<String> {
    // SAFETY: the function takes any number, also one without a process.
    let app = unsafe { AXUIElement::new_application(process) };
    let window = attribute::<AXUIElement>(&app, "AXFocusedWindow")
        .or_else(|| attribute(&app, "AXMainWindow"))
        .or_else(|| {
            let windows = attribute::<CFArray>(&app, "AXWindows")?;
            // SAFETY: the array has objects of Core Foundation, and `CFType`
            // stands for any of them.
            let windows = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(windows) };
            windows.get(0)?.downcast::<AXUIElement>().ok()
        })?;
    let title = attribute::<CFString>(&window, "AXTitle")?.to_string();
    (!title.is_empty()).then_some(title)
}

fn attribute<T: ConcreteType>(of: &AXUIElement, name: &str) -> Option<CFRetained<T>> {
    let name = CFString::from_str(name);
    let mut value: *const CFType = ptr::null();
    // SAFETY: the pointer is ours. The object in it is owned, because the
    // function copies.
    let value = unsafe {
        of.set_messaging_timeout(PATIENCE);
        if of.copy_attribute_value(&name, NonNull::from(&mut value)) != AXError::Success {
            return None;
        }
        CFRetained::from_raw(NonNull::new(value.cast_mut())?)
    };
    value.downcast::<T>().ok()
}

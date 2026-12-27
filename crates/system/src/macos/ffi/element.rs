//! The windows and the menu of another app, through the accessibility
//! interface. The user has to allow it. Viareto reads the title of a window
//! for a rule, and opens profiles of Safari with its menu.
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

/// Whether the user allows this program to use the windows of other apps.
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
    let app = Element::app(process, PATIENCE);
    let first = |attribute| app.parts(attribute).into_iter().next();
    let window = first("AXFocusedWindow")
        .or_else(|| first("AXMainWindow"))
        .or_else(|| first("AXWindows"))?;
    window.text("AXTitle").filter(|title| !title.is_empty())
}

/// An app, or a part of it.
#[derive(Clone, Debug)]
pub struct Element {
    element: CFRetained<AXUIElement>,
    /// How long one question may take, in seconds.
    patience: f32,
}

impl Element {
    pub fn app(process: i32, patience: f32) -> Element {
        Element {
            // SAFETY: the function takes any number, also one without a process.
            element: unsafe { AXUIElement::new_application(process) },
            patience,
        }
    }

    pub fn text(&self, attribute: &str) -> Option<String> {
        self.value::<CFString>(attribute)
            .map(|text| text.to_string())
    }

    pub fn is(&self, attribute: &str) -> bool {
        self.value::<CFBoolean>(attribute)
            .is_some_and(|value| value.as_bool())
    }

    /// The elements in an attribute that has one or a list of them.
    pub fn parts(&self, attribute: &str) -> Vec<Element> {
        let Some(value) = self.any(attribute) else {
            return Vec::new();
        };
        let elements = match value.downcast::<CFArray>() {
            Ok(list) => {
                // SAFETY: the array has objects of Core Foundation, and `CFType`
                // stands for any of them.
                let list = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(list) };
                list.iter()
                    .filter_map(|value| value.downcast::<AXUIElement>().ok())
                    .collect()
            }
            Err(value) => value
                .downcast::<AXUIElement>()
                .into_iter()
                .collect::<Vec<_>>(),
        };
        let patience = self.patience;
        let elements = elements.into_iter();
        elements
            .map(|element| Element { element, patience })
            .collect()
    }

    /// Whether the app has taken the value.
    pub fn set(&self, attribute: &str, on: bool) -> bool {
        self.limit();
        // SAFETY: the attributes that this is for have such a value, and the
        // app refuses any other one.
        let result = unsafe {
            self.element
                .set_attribute_value(&CFString::from_str(attribute), CFBoolean::new(on))
        };
        result == AXError::Success
    }

    /// Whether the app has done it.
    pub fn act(&self, action: &str) -> bool {
        self.limit();
        // SAFETY: the function takes any text for the name of an action.
        let result = unsafe { self.element.perform_action(&CFString::from_str(action)) };
        result == AXError::Success
    }

    fn limit(&self) {
        // SAFETY: the function takes any number of seconds from zero on.
        unsafe { self.element.set_messaging_timeout(self.patience) };
    }

    fn value<T: ConcreteType>(&self, attribute: &str) -> Option<CFRetained<T>> {
        self.any(attribute)?.downcast::<T>().ok()
    }

    fn any(&self, attribute: &str) -> Option<CFRetained<CFType>> {
        self.limit();
        let name = CFString::from_str(attribute);
        let mut value: *const CFType = ptr::null();
        // SAFETY: the pointer is ours. The object in it is owned, because the
        // function copies.
        unsafe {
            if self
                .element
                .copy_attribute_value(&name, NonNull::from(&mut value))
                != AXError::Success
            {
                return None;
            }
            Some(CFRetained::from_raw(NonNull::new(value.cast_mut())?))
        }
    }
}

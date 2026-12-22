//! The calls into Launch Services and Core Graphics.
//!
//! This is the only module of the crate with unsafe code on macOS. The rules
//! it keeps:
//!
//! - Every pointer passed for an error is null, which each of these functions
//!   permits. A failure is the missing result.
//! - A function named `Copy` returns an owned object, and the bindings release
//!   it. Nothing here keeps a borrowed object past its owner.
//! - Elements of an array or dictionary are checked for their type before
//!   they are read as that type.
//! - The functions are safe to call on any thread and need no run loop.
//!
//! Launch Services marks these functions as deprecated in favor of
//! `NSWorkspace`. That class is part of AppKit, which the command-line program
//! does not load.
#![allow(unsafe_code)]
#![expect(deprecated, reason = "the replacements are in AppKit")]

use std::path::PathBuf;
use std::ptr;

use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType, CFURL,
};
use objc2_core_graphics::{
    CGEventFlags, CGEventSource, CGEventSourceStateID, CGSessionCopyCurrentDictionary,
};
use objc2_core_services::{
    LSCopyApplicationURLsForBundleIdentifier, LSCopyApplicationURLsForURL,
    LSCopyDefaultHandlerForURLScheme, LSRolesMask,
};

fn paths(array: Option<CFRetained<CFArray>>) -> Vec<PathBuf> {
    let Some(array) = array else {
        return Vec::new();
    };
    // SAFETY: every element of a Core Foundation array these functions return
    // is a Core Foundation object, and `CFType` stands for any of them.
    let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
    array
        .iter()
        .filter_map(|element| element.downcast_ref::<CFURL>()?.to_file_path())
        .collect()
}

/// The bundles of every app that opens this link's scheme.
pub fn apps_for(link: &str) -> Vec<PathBuf> {
    let text = CFString::from_str(link);
    let Some(url) = CFURL::from_string(None, &text, None) else {
        return Vec::new();
    };
    // SAFETY: the URL is valid for the call.
    paths(unsafe { LSCopyApplicationURLsForURL(&url, LSRolesMask::All) })
}

/// The bundles with this identifier, the one the system prefers first.
pub fn apps_with_id(id: &str) -> Vec<PathBuf> {
    // SAFETY: the error pointer may be null.
    paths(unsafe {
        LSCopyApplicationURLsForBundleIdentifier(&CFString::from_str(id), ptr::null_mut())
    })
}

/// The identifier of the app that opens links with this scheme.
pub fn default_app(scheme: &str) -> Option<String> {
    // SAFETY: the scheme is valid for the call.
    unsafe { LSCopyDefaultHandlerForURLScheme(&CFString::from_str(scheme)) }
        .map(|id| id.to_string())
}

/// The modifier keys that are down, from every keyboard of the session.
pub fn held_flags() -> CGEventFlags {
    CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState)
}

/// Whether the screen is locked, or `None` for a process outside a window
/// session, such as one started over SSH.
pub fn is_screen_locked() -> Option<bool> {
    let session = CGSessionCopyCurrentDictionary()?;
    // SAFETY: the keys of this dictionary are strings and its values are Core
    // Foundation objects.
    let session = unsafe { CFRetained::cast_unchecked::<CFDictionary<CFString, CFType>>(session) };
    let locked = session.get(&CFString::from_static_str("CGSSessionScreenIsLocked"));
    Some(locked.is_some_and(|value| {
        value
            .downcast_ref::<CFBoolean>()
            .is_some_and(CFBoolean::as_bool)
    }))
}

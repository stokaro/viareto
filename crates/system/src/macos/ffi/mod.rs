//! The calls into Launch Services, Core Graphics, Service Management, the
//! Pasteboard Manager, the accessibility interface and the scripts of the user.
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
//! - The functions are safe to call on any thread and need no run loop. Only
//!   those of the Pasteboard Manager are not, see [`pasteboard`].
//! - `SMAppService` came with macOS 13. Every use looks for the class first,
//!   because the bindings panic when it is missing.
//!
//! Launch Services marks these functions as deprecated in favor of
//! `NSWorkspace`. That class is part of AppKit, which the command-line program
//! does not load.
#![allow(unsafe_code)]
#![expect(deprecated, reason = "the replacements are in AppKit")]

#[cfg(feature = "mac-app-sandbox")]
pub(crate) mod bookmarks;
pub mod element;
pub mod launch;
pub mod pasteboard;
#[cfg(feature = "mac-app-sandbox")]
pub mod script;
pub mod windows;

use std::path::PathBuf;
use std::ptr;
use std::time::{SystemTime, UNIX_EPOCH};

use objc2::runtime::AnyClass;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDateFormatter, CFDateFormatterStyle, CFDictionary, CFLocale, CFNumber,
    CFNumberFormatter, CFNumberFormatterStyle, CFPreferencesAppSynchronize,
    CFPreferencesAppValueIsForced, CFPreferencesCopyAppValue, CFPropertyListCreateData,
    CFPropertyListFormat, CFRetained, CFString, CFType, CFURL,
};
use objc2_core_graphics::{
    CGEventFlags, CGEventSource, CGEventSourceStateID, CGSessionCopyCurrentDictionary,
};
use objc2_core_services::{
    LSCopyApplicationURLsForBundleIdentifier, LSCopyApplicationURLsForURL,
    LSCopyDefaultHandlerForURLScheme, LSRolesMask,
};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

/// The user's choices, in order, including a language set for this app.
pub fn languages() -> Vec<String> {
    let Some(array) = CFLocale::preferred_languages() else {
        return Vec::new();
    };
    // SAFETY: CFLocaleCopyPreferredLanguages returns Core Foundation objects.
    // Check the type of each element before reading it as a string.
    let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
    array
        .iter()
        .filter_map(|element| Some(element.downcast_ref::<CFString>()?.to_string()))
        .collect()
}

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

/// A whole number with the separators of the current region.
pub fn integer(value: u64) -> Option<String> {
    let locale = CFLocale::current()?;
    let number = CFNumber::new_i64(value.try_into().ok()?);
    // SAFETY: the allocator may be absent. The objects belong to this call
    // and outlive their use by the decimal formatter.
    unsafe {
        let formatter =
            CFNumberFormatter::new(None, Some(&locale), CFNumberFormatterStyle::DecimalStyle)?;
        let text =
            CFNumberFormatter::new_string_with_number(None, Some(&formatter), Some(&number))?;
        Some(text.to_string())
    }
}

/// A moment in the user's format and time zone. The application names today
/// and yesterday in the language selected in General.
fn written(
    at: SystemTime,
    date: CFDateFormatterStyle,
    time: CFDateFormatterStyle,
) -> Option<String> {
    // Core Foundation counts from the first day of 2001.
    const EPOCH: f64 = 978_307_200.0;
    let seconds = match at.duration_since(UNIX_EPOCH) {
        Ok(after) => after.as_secs_f64(),
        Err(before) => -before.duration().as_secs_f64(),
    };
    let locale = CFLocale::current()?;
    // SAFETY: the allocator may be absent. The locale and formatter both
    // live until the call using them returns.
    unsafe {
        let formatter = CFDateFormatter::new(None, Some(&locale), date, time)?;
        CFDateFormatter::new_string_with_absolute_time(None, Some(&formatter), seconds - EPOCH)
    }
    .map(|text| text.to_string())
}

pub fn day(at: SystemTime) -> Option<String> {
    written(
        at,
        CFDateFormatterStyle::LongStyle,
        CFDateFormatterStyle::NoStyle,
    )
}

pub fn time(at: SystemTime, with_seconds: bool) -> Option<String> {
    let style = if with_seconds {
        CFDateFormatterStyle::MediumStyle
    } else {
        CFDateFormatterStyle::ShortStyle
    };
    written(at, CFDateFormatterStyle::NoStyle, style)
}

/// The modifier keys that are down, from every keyboard of the session.
pub fn held_flags() -> CGEventFlags {
    CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState)
}

/// Whether the Fn key itself is down. Some keyboards report it as a key
/// without the flag that belongs to it.
pub fn is_fn_down() -> bool {
    /// `kVK_Function` in `HIToolbox/Events.h`.
    const FN: u16 = 0x3F;
    CGEventSource::key_state(CGEventSourceStateID::HIDSystemState, FN)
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

/// What the system says about the bundle of this program as a login item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoginStatus {
    Missing,
    Enabled,
    NeedsApproval,
}

fn has_login_items() -> bool {
    AnyClass::get(c"SMAppService").is_some()
}

/// `None` before macOS 13.
pub fn login_status() -> Option<LoginStatus> {
    if !has_login_items() {
        return None;
    }
    // SAFETY: the class exists, and neither method takes a pointer.
    let status = unsafe { SMAppService::mainAppService().status() };
    Some(match status {
        SMAppServiceStatus::Enabled => LoginStatus::Enabled,
        SMAppServiceStatus::RequiresApproval => LoginStatus::NeedsApproval,
        // A bundle that never asked is "not found".
        _ => LoginStatus::Missing,
    })
}

/// Adds the bundle of this program to the login items. The system tells the
/// user about it.
pub fn register_login_item() -> Result<(), String> {
    if !has_login_items() {
        return Err(viareto_core::say!("mac-no-startup"));
    }
    // SAFETY: the class exists. The bindings turn the error into a result.
    unsafe { SMAppService::mainAppService().registerAndReturnError() }
        .map_err(|error| error.localizedDescription().to_string())
}

pub fn unregister_login_item() -> Result<(), String> {
    if !has_login_items() {
        return Ok(());
    }
    // SAFETY: as above.
    unsafe { SMAppService::mainAppService().unregisterAndReturnError() }
        .map_err(|error| error.localizedDescription().to_string())
}

/// Opens the login items in System Settings.
pub fn open_login_items() {
    if has_login_items() {
        // SAFETY: the class exists, and the method takes nothing.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}

/// The value of a preference that a configuration profile has set, as a
/// property list. One that the user could change is not such a value.
pub fn forced_preference(name: &str, application: &str) -> Option<Vec<u8>> {
    let (name, application) = (CFString::from_str(name), CFString::from_str(application));
    // Another process can have changed it since the last time.
    CFPreferencesAppSynchronize(&application);
    if !CFPreferencesAppValueIsForced(&name, &application) {
        return None;
    }
    let value = CFPreferencesCopyAppValue(&name, &application)?;
    // SAFETY: a preference is a property list, and no error is asked for.
    let data = unsafe {
        CFPropertyListCreateData(
            None,
            Some(&value),
            CFPropertyListFormat::BinaryFormat_v1_0,
            0,
            ptr::null_mut(),
        )
    };
    Some(data?.to_vec())
}

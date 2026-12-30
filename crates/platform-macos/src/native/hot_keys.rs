//! Keys that work in every app.
//!
//! AppKit has nothing for them. The functions of the Event Manager are old,
//! but the only ones that need no permission of the user: the program hears of
//! its own keys and of no others.

use std::ffi::c_void;
use std::ptr::{NonNull, null_mut};

use objc2::MainThreadMarker;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFDictionary, CFNumber, CFRetained, CFString, CFType,
};
use viareto_ui_model::{Key, Listened, Modifier, Shortcut, Signal, Taken};

use super::{keyboard, report, with};

const SIGNATURE: u32 = u32::from_be_bytes(*b"Vrto");
const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const PRESSED: u32 = 5;
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
const HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");

/// A press reaches one program only. Without this, two programs with the same
/// keys would both do something.
const EXCLUSIVE: u32 = 1;
const EXISTS: i32 = -9878;
const NOT_HANDLED: i32 = -9874;

const HELD: [(u32, Modifier); 4] = [
    (1 << 8, Modifier::Command),
    (1 << 9, Modifier::Shift),
    (1 << 11, Modifier::Alt),
    (1 << 12, Modifier::Control),
];
const FN: u32 = 1 << 17;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Id {
    signature: u32,
    number: u32,
}

#[repr(C)]
struct Kind {
    class: u32,
    kind: u32,
}

const PRESS: Kind = Kind {
    class: KEYBOARD,
    kind: PRESSED,
};

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

// SAFETY: the declarations are those of `HIToolbox/CarbonEvents.h` and
// `HIToolbox/CarbonEventsCore.h`. None of the functions is thread safe, so
// each caller has a marker for the main thread or is called on it.
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    #[link_name = "GetEventDispatcherTarget"]
    fn dispatcher() -> *mut c_void;

    #[link_name = "InstallEventHandler"]
    fn install(
        target: *mut c_void,
        handler: Handler,
        count: std::ffi::c_ulong,
        kinds: *const Kind,
        data: *mut c_void,
        installed: *mut *mut c_void,
    ) -> i32;

    #[link_name = "RegisterEventHotKey"]
    fn register(
        code: u32,
        modifiers: u32,
        id: Id,
        target: *mut c_void,
        options: u32,
        registered: *mut *mut c_void,
    ) -> i32;

    #[link_name = "UnregisterEventHotKey"]
    fn unregister(registered: NonNull<c_void>) -> i32;

    #[link_name = "GetEventParameter"]
    fn parameter(
        event: *mut c_void,
        name: u32,
        wanted: u32,
        actual: *mut u32,
        room: std::ffi::c_ulong,
        length: *mut std::ffi::c_ulong,
        data: *mut c_void,
    ) -> i32;

    #[link_name = "ReceiveNextEvent"]
    fn receive(
        count: std::ffi::c_ulong,
        kinds: *const Kind,
        seconds: f64,
        takes: u8,
        event: *mut *mut c_void,
    ) -> i32;

    #[link_name = "ReleaseEvent"]
    fn release(event: *mut c_void);

    #[link_name = "CopySymbolicHotKeys"]
    fn copy_keys_of_the_system(keys: *mut *mut CFArray) -> i32;
}

/// Keys that the system listens for until this goes away.
struct HotKey(NonNull<c_void>);

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: the reference comes from the registration and is given back
        // once. This object cannot leave the main thread.
        unsafe { unregister(self.0) };
    }
}

struct Entry {
    number: u32,
    key: Key,
    shortcut: Shortcut,
    /// Without a [`HotKey`] in a test that leaves the keyboard alone.
    result: Result<Option<HotKey>, Taken>,
}

/// The shortcuts of the application.
#[derive(Default)]
pub struct HotKeys {
    wanted: Vec<(Key, Shortcut)>,
    entries: Vec<Entry>,
    last: u32,
    /// While the user records keys, they have to reach the window.
    is_paused: bool,
    has_handler: bool,
    /// Which keys are taken in a test that leaves the keyboard alone.
    #[cfg(feature = "probe")]
    pub pretends: Option<Vec<(Shortcut, Taken)>>,
}

pub fn listen(wanted: Vec<(Key, Shortcut)>, mtm: MainThreadMarker) {
    let is_paused = with(|state| {
        state.hot_keys.wanted = wanted;
        state.hot_keys.is_paused
    });
    if !is_paused {
        update(mtm);
    }
}

pub fn pause() {
    let entries = with(|state| {
        state.hot_keys.is_paused = true;
        std::mem::take(&mut state.hot_keys.entries)
    });
    drop(entries);
}

pub fn resume(mtm: MainThreadMarker) {
    if with(|state| std::mem::take(&mut state.hot_keys.is_paused)) {
        update(mtm);
    }
}

/// Registers what is wanted and tells the application what came of it.
fn update(mtm: MainThreadMarker) {
    listen_for_presses(mtm);
    let (wanted, mut entries) = with(|state| {
        let keys = &mut state.hot_keys;
        (keys.wanted.clone(), std::mem::take(&mut keys.entries))
    });
    // The old ones go first, because two commands may have changed their keys
    // with each other.
    entries.retain(|entry| {
        entry.result.is_ok()
            && wanted
                .iter()
                .any(|(key, shortcut)| *key == entry.key && *shortcut == entry.shortcut)
    });
    for (key, shortcut) in wanted {
        if entries.iter().any(|entry| entry.key == key) {
            continue;
        }
        let number = with(|state| {
            state.hot_keys.last = state.hot_keys.last.wrapping_add(1);
            state.hot_keys.last
        });
        entries.push(Entry {
            number,
            result: take(&shortcut, number, mtm),
            key,
            shortcut,
        });
    }
    let listened = entries.iter().map(|entry| Listened {
        key: entry.key.clone(),
        shortcut: entry.shortcut.clone(),
        result: match &entry.result {
            Ok(_) => Ok(()),
            Err(why) => Err(why.clone()),
        },
    });
    let listened = listened.collect();
    with(|state| state.hot_keys.entries = entries);
    report(Signal::Listening(listened));
}

fn take(shortcut: &Shortcut, number: u32, mtm: MainThreadMarker) -> Result<Option<HotKey>, Taken> {
    #[cfg(feature = "probe")]
    if let Some(taken) = with(|state| state.hot_keys.pretends.clone()) {
        let mut taken = taken.into_iter();
        return match taken.find(|(other, _)| other == shortcut) {
            Some((_, why)) => Err(why),
            None => Ok(None),
        };
    }
    let Some(code) = keyboard::code(shortcut.key).map(u32::from) else {
        return Err(Taken::NoKeyCode);
    };
    let modifiers = HELD
        .iter()
        .filter(|(_, modifier)| shortcut.modifiers.contains(modifier))
        .fold(0, |all, (flag, _)| all | flag);
    let has_fn = keyboard::has_fn(shortcut.key);
    let is_taken = keys_of_the_system(mtm).into_iter().any(|(other, held)| {
        // A letter with the Globe key is something else than without it.
        let held = if has_fn { held & !FN } else { held };
        other == code && held == modifiers
    });
    if is_taken {
        return Err(Taken::BySystem);
    }
    let id = Id {
        signature: SIGNATURE,
        number,
    };
    let mut registered = null_mut();
    // SAFETY: this is the main thread, and the last argument is a place for
    // the result.
    let status = unsafe {
        register(
            code,
            modifiers,
            id,
            dispatcher(),
            EXCLUSIVE,
            &mut registered,
        )
    };
    match (status, NonNull::new(registered)) {
        (0, Some(registered)) => Ok(Some(HotKey(registered))),
        (EXISTS, _) => Err(Taken::ByApp),
        _ => Err(Taken::Status(status)),
    }
}

/// The keys that are turned on in the Keyboard settings of the system, with
/// their modifiers. It does not say what they do.
fn keys_of_the_system(_: MainThreadMarker) -> Vec<(u32, u32)> {
    let mut keys = null_mut();
    // SAFETY: this is the main thread, and the argument is a place for the
    // result, which the caller owns.
    let keys = unsafe {
        copy_keys_of_the_system(&mut keys);
        NonNull::new(keys).map(|keys| CFRetained::from_raw(keys))
    };
    let Some(keys) = keys else { return Vec::new() };
    // SAFETY: every entry is documented as a dictionary with names as keys.
    let keys = unsafe { keys.cast_unchecked::<CFDictionary<CFString, CFType>>() };
    let number = |of: &CFDictionary<CFString, CFType>, name: &'static str| {
        let value = of.get(&CFString::from_static_str(name))?;
        u32::try_from(value.downcast_ref::<CFNumber>()?.as_i64()?).ok()
    };
    keys.iter()
        .filter(|entry| {
            entry
                .get(&CFString::from_static_str("kHISymbolicHotKeyEnabled"))
                .and_then(|value| value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
                == Some(true)
        })
        .filter_map(|entry| {
            Some((
                number(&entry, "kHISymbolicHotKeyCode")?,
                number(&entry, "kHISymbolicHotKeyModifiers")?,
            ))
        })
        .collect()
}

fn listen_for_presses(_: MainThreadMarker) {
    if with(|state| std::mem::replace(&mut state.hot_keys.has_handler, true)) {
        return;
    }
    // SAFETY: this is the main thread. The handler lives as long as the
    // program, and there is one kind of event.
    unsafe { install(dispatcher(), pressed, 1, &PRESS, null_mut(), null_mut()) };
}

/// The system calls this on the main thread for a press of registered keys.
extern "C" fn pressed(_: *mut c_void, event: *mut c_void, _: *mut c_void) -> i32 {
    // SAFETY: the event is the one that the system passes.
    match unsafe { key_of(event) } {
        Some(key) => {
            report(Signal::Shortcut {
                key,
                closed_menu: false,
            });
            0
        }
        None => NOT_HANDLED,
    }
}

/// Whether menu tracking has a registered shortcut to look for.
pub fn listening() -> bool {
    with(|state| {
        state
            .hot_keys
            .entries
            .iter()
            .any(|entry| matches!(entry.result, Ok(Some(_))))
    })
}

/// The shortcuts that were pressed and wait. While a menu is open, macOS
/// keeps the presses until it closes.
pub fn waiting(_: MainThreadMarker) -> Vec<Key> {
    let mut keys = Vec::new();
    loop {
        let mut event = null_mut();
        // SAFETY: this is the main thread. There is one kind of event, no time
        // to wait, and a place for the event, which the caller owns.
        let status = unsafe { receive(1, &PRESS, 0.0, 1, &mut event) };
        if status != 0 || event.is_null() {
            return keys;
        }
        // SAFETY: the event is there, and nobody uses it after this.
        unsafe {
            keys.extend(key_of(event));
            release(event);
        }
    }
}

/// The key of the shortcut that an event is about.
///
/// # Safety
///
/// `event` is an event of the Event Manager, and this is the main thread.
unsafe fn key_of(event: *mut c_void) -> Option<Key> {
    let mut id = Id::default();
    // SAFETY: `id` has the size that is stated and the type that is asked for,
    // and the caller answers for the event.
    let status = unsafe {
        parameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            null_mut(),
            size_of::<Id>() as _,
            null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status != 0 || id.signature != SIGNATURE {
        return None;
    }
    with(|state| {
        let mut entries = state.hot_keys.entries.iter();
        let entry = entries.find(|entry| entry.number == id.number)?;
        Some(entry.key.clone())
    })
}

/// Sends the event that the system sends for a press, to this program only.
/// `false` when nobody listens for the keys.
#[cfg(feature = "probe")]
pub fn pretend_press(shortcut: &Shortcut, _: MainThreadMarker) -> bool {
    // SAFETY: the declarations are those of `HIToolbox/CarbonEventsCore.h`.
    unsafe extern "C" {
        #[link_name = "CreateEvent"]
        fn create(
            allocator: *const c_void,
            class: u32,
            kind: u32,
            when: f64,
            attributes: u32,
            event: *mut *mut c_void,
        ) -> i32;

        #[link_name = "SetEventParameter"]
        fn set_parameter(
            event: *mut c_void,
            name: u32,
            kind: u32,
            length: std::ffi::c_ulong,
            data: *const c_void,
        ) -> i32;

        #[link_name = "SendEventToEventTarget"]
        fn send(event: *mut c_void, target: *mut c_void) -> i32;
    }

    let number = with(|state| {
        let mut entries = state.hot_keys.entries.iter();
        let entry = entries.find(|entry| entry.shortcut == *shortcut && entry.result.is_ok())?;
        Some(entry.number)
    });
    let Some(number) = number else { return false };
    let id = Id {
        signature: SIGNATURE,
        number,
    };
    let mut event = null_mut();
    // SAFETY: this is the main thread. The event is made, used and released
    // here, and the parameter has the size and the type that are stated.
    unsafe {
        if create(std::ptr::null(), KEYBOARD, PRESSED, 0.0, 0, &mut event) != 0 {
            return false;
        }
        let is_set = set_parameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            size_of::<Id>() as _,
            (&raw const id).cast(),
        ) == 0;
        let is_handled = is_set && send(event, dispatcher()) == 0;
        release(event);
        is_handled
    }
}

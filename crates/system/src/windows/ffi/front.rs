//! The window in front, as Windows tells about each change.

use std::cell::Cell;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_SYSTEM_FOREGROUND, GetForegroundWindow, GetMessageW, MSG,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};
use windows::core::Error;

use super::program_of;
use crate::programs::{self, Program};

thread_local! {
    /// What [`came`] calls. Windows calls that on the thread of the hook.
    static NOTE: Cell<Option<fn(Program)>> = const { Cell::new(None) };
}

struct Hook(HWINEVENTHOOK);

impl Drop for Hook {
    fn drop(&mut self) {
        // SAFETY: the hook belongs to this thread and is removed once.
        let _ = unsafe { UnhookWinEvent(self.0) };
    }
}

/// Tells whose window comes to the front, beginning with the one that is
/// there. It returns only when Windows refuses it.
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook>
pub fn watch(note: fn(Program)) -> Error {
    NOTE.set(Some(note));
    // SAFETY: the function has the right type and stays as long as the
    // program. The flag lets Windows call it here and in no other process.
    let hook = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(came),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    if hook.is_invalid() {
        return Error::from_thread();
    }
    let _hook = Hook(hook);
    // SAFETY: the call takes nothing.
    tell(unsafe { GetForegroundWindow() });
    let mut message = MSG::default();
    loop {
        // The calls to `came` happen in here.
        // SAFETY: the message is ours.
        let result = unsafe { GetMessageW(&raw mut message, None, 0, 0) };
        if result.0 <= 0 {
            return Error::from_thread();
        }
        // SAFETY: the message came from the call above.
        unsafe { DispatchMessageW(&raw const message) };
    }
}

extern "system" fn came(_: HWINEVENTHOOK, _: u32, window: HWND, _: i32, _: i32, _: u32, _: u32) {
    tell(window);
}

fn tell(window: HWND) {
    if let Some(note) = NOTE.get()
        && let Some(program) = program_of(window, &programs::is_desktop)
    {
        note(program);
    }
}

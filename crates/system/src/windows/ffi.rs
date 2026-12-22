//! The calls into Win32.
//!
//! This is the only module of the crate with unsafe code on Windows. The
//! rules it keeps:
//!
//! - Every buffer is owned by the calling function, and the length passed
//!   with it is its real length.
//! - A handle is owned by [`Handle`], which closes it once.
//! - Memory the system allocated is copied and freed in the same function.
//! - A structure with a size field gets its own size before the call.
#![allow(unsafe_code)]

use std::path::PathBuf;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, ASSOCSTR_PROGID,
    AssocQueryStringW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHLoadIndirectString,
    ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SW_SHOWNORMAL};
use windows::core::{HSTRING, PWSTR, w};

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was opened by this module and is closed here only.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// COM on this thread, while the value lives.
struct Com;

impl Com {
    /// `None` when the thread has COM already in another mode, which is as
    /// good.
    fn start() -> Option<Com> {
        let mode = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: the call has no conditions. `Drop` ends what it began, on
        // the same thread, because the value stays in `open`.
        unsafe { CoInitializeEx(None, mode) }.is_ok().then_some(Com)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: `start` began it on this thread.
        unsafe { CoUninitialize() };
    }
}

/// Whether a key is down now. `key` is a virtual key code.
pub fn is_down(key: u16) -> bool {
    // SAFETY: the function takes any code and touches no memory of ours.
    let state = unsafe { GetAsyncKeyState(i32::from(key)) };
    // The highest bit is the state; the lowest one is a past press.
    state < 0
}

/// Lets a process that was just started bring its window to the front. The
/// system permits it only while this process has that right itself.
pub fn give_foreground(process: u32) {
    // SAFETY: the function takes any process number.
    let _ = unsafe { AllowSetForegroundWindow(process) };
}

/// Opens a link in the app that is registered for its scheme.
pub fn open(link: &str) -> Result<(), String> {
    // The shell can start an app through COM, a packaged one above all.
    // https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shellexecutew
    let _com = Com::start();
    let link = HSTRING::from(link);
    // SAFETY: the strings end with a null and live until the call returns.
    let result = unsafe { ShellExecuteW(None, w!("open"), &link, None, None, SW_SHOWNORMAL) };
    // The result is not a handle: a value above 32 means success.
    if result.0 as isize > 32 {
        Ok(())
    } else {
        Err(windows::core::Error::from_thread().message())
    }
}

/// The class that opens links with this scheme, by the user's choice.
pub fn class_for(scheme: &str) -> Option<String> {
    about_scheme(scheme, ASSOCSTR_PROGID)
}

/// The name of the app that opens links with this scheme. A packaged app has
/// one too.
pub fn app_name_for(scheme: &str) -> Option<String> {
    about_scheme(scheme, ASSOCSTR_FRIENDLYAPPNAME)
}

/// The program that opens links with this scheme. A packaged app has none.
pub fn program_for(scheme: &str) -> Option<PathBuf> {
    about_scheme(scheme, ASSOCSTR_EXECUTABLE).map(PathBuf::from)
}

fn about_scheme(scheme: &str, what: ASSOCSTR) -> Option<String> {
    let mut buffer = [0_u16; 512];
    let mut length = u32::try_from(buffer.len()).expect("a small buffer");
    // SAFETY: the buffer is ours and `length` is its length.
    unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            what,
            &HSTRING::from(scheme),
            None,
            Some(PWSTR(buffer.as_mut_ptr())),
            &raw mut length,
        )
    }
    .ok()
    .ok()?;
    let end = buffer.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(&buffer[..end])).filter(|class| !class.is_empty())
}

/// Tells the system that apps have registered or gone.
pub fn associations_changed() {
    // SAFETY: this event takes no items, so both pointers are null.
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
}

/// The text behind a reference such as `@C:\app.exe,-101`.
pub fn resource_text(reference: &str) -> Option<String> {
    let mut buffer = [0_u16; 512];
    // SAFETY: the buffer is ours, and the binding passes its length.
    unsafe { SHLoadIndirectString(&HSTRING::from(reference), &mut buffer, None) }.ok()?;
    let end = buffer.iter().position(|&unit| unit == 0)?;
    Some(String::from_utf16_lossy(&buffer[..end]))
}

/// Whether the session of this process is locked, or `None` when the system
/// does not say.
pub fn is_session_locked() -> Option<bool> {
    const LOCKED: i32 = 0;
    const UNLOCKED: i32 = 1;
    let mut data = PWSTR::null();
    let mut length = 0;
    // SAFETY: both pointers are to local variables.
    unsafe {
        WTSQuerySessionInformationW(
            None,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &raw mut data,
            &raw mut length,
        )
    }
    .ok()?;
    let is_whole = usize::try_from(length).is_ok_and(|length| length >= size_of::<WTSINFOEXW>());
    let flags = (is_whole && !data.is_null()).then(|| {
        // SAFETY: for this question the system returns the structure, its
        // length was checked, and its level tells which part of the union is
        // set. The read does not depend on the alignment.
        unsafe {
            let info = data.0.cast::<WTSINFOEXW>().read_unaligned();
            (info.Level == 1).then_some(info.Data.WTSInfoExLevel1.SessionFlags)
        }
    });
    if !data.is_null() {
        // SAFETY: the system allocated the memory for this call.
        unsafe { WTSFreeMemory(data.0.cast()) };
    }
    match flags?? {
        LOCKED => Some(true),
        UNLOCKED => Some(false),
        _ => None,
    }
}

/// The programs of every process this user may look at.
pub fn running_programs() -> Vec<PathBuf> {
    // SAFETY: the snapshot takes no pointers.
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let snapshot = Handle(snapshot);
    let mut entry = PROCESSENTRY32W {
        dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).expect("a small structure"),
        ..Default::default()
    };
    let mut programs = Vec::new();
    // SAFETY: the entry is ours and has its size, here and below.
    let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) }.is_ok();
    while more {
        programs.extend(program(entry.th32ProcessID));
        // SAFETY: see above.
        more = unsafe { Process32NextW(snapshot.0, &raw mut entry) }.is_ok();
    }
    programs
}

/// The file a process runs.
fn program(process: u32) -> Option<PathBuf> {
    // SAFETY: the function takes any process number.
    let process =
        Handle(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) }.ok()?);
    let mut buffer = vec![0_u16; 32_768];
    let mut length = u32::try_from(buffer.len()).expect("a small buffer");
    // SAFETY: the buffer is ours and `length` is its length.
    unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &raw mut length,
        )
    }
    .ok()?;
    let name = buffer.get(..usize::try_from(length).ok()?)?;
    Some(PathBuf::from(String::from_utf16_lossy(name)))
}

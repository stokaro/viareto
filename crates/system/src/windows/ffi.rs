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

pub mod clipboard;

use std::collections::HashMap;
use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, LPARAM, PROPERTYKEY,
    SYSTEMTIME, SetHandleInformation,
};
use windows::Win32::Globalization::{
    DATE_LONGDATE, GetDateFormatEx, GetTimeFormatEx, TIME_FORMAT_FLAGS, TIME_NOSECONDS,
};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_FileDescription, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, ASSOCSTR_PROGID,
    AssocQueryStringW, FOLDERID_AppsFolder, IShellItem2, KF_FLAG_DONT_VERIFY, SHCNE_ASSOCCHANGED,
    SHCNF_IDLIST, SHChangeNotify, SHCreateItemFromParsingName, SHCreateItemInKnownFolder,
    SHLoadIndirectString, SIGDN_NORMALDISPLAY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, FindWindowExW, GW_OWNER, GetClassNameW,
    GetForegroundWindow, GetWindow, GetWindowTextLengthW, GetWindowThreadProcessId, IsIconic,
    IsWindowVisible, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindowAsync,
};
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use crate::programs::Program;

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

/// Keeps what this program reads from and writes to away from the programs
/// that it starts. Without this a new process gets every handle that this one
/// has from its parent, whatever its own output is, and somebody who reads
/// ours to the end waits until the browser is closed.
pub fn keep_streams() {
    let streams = [
        std::io::stdin().as_raw_handle(),
        std::io::stdout().as_raw_handle(),
        std::io::stderr().as_raw_handle(),
    ];
    for stream in streams {
        // SAFETY: the handles stay open as long as the program runs, and only
        // the flag changes. Without a stream the call fails and does nothing.
        let _ =
            unsafe { SetHandleInformation(HANDLE(stream), HANDLE_FLAG_INHERIT.0, HANDLE_FLAGS(0)) };
    }
}

/// Lets a process that was just started bring its window to the front. The
/// system permits it only while this process has that right itself.
pub fn give_foreground(process: u32) {
    // SAFETY: the function takes any process number.
    let _ = unsafe { AllowSetForegroundWindow(process) };
}

/// Brings the window of a program to the front that was there last. `false`
/// when the program has none, or when the system does not allow it.
pub fn bring_forward(program: &Path) -> bool {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the vector is ours, and the function keeps no pointer to it. An
    // error leaves the windows that are there already.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
    // They come from the front to the back.
    let window = windows.into_iter().find(|window| {
        let mut process = 0;
        // SAFETY: the calls take any handle, also one of a window that is gone.
        unsafe {
            GetWindowThreadProcessId(*window, Some(&raw mut process));
            // A browser has windows for its own use. They are hidden, or have
            // no title, or belong to another window.
            IsWindowVisible(*window).as_bool()
                && GetWindowTextLengthW(*window) > 0
                && GetWindow(*window, GW_OWNER).is_err()
                && self::program(process)
                    .is_some_and(|path| path.as_os_str().eq_ignore_ascii_case(program.as_os_str()))
        }
    });
    let Some(window) = window else { return false };
    // SAFETY: as above. The window belongs to another thread, so the request
    // to restore it does not wait for an answer.
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindowAsync(window, SW_RESTORE);
        }
        SetForegroundWindow(window).as_bool()
    }
}

/// Adds a window to the vector that `to` points at.
extern "system" fn collect(window: HWND, to: LPARAM) -> BOOL {
    // SAFETY: `bring_forward` passes its vector and waits for the last call.
    let windows = unsafe { &mut *(to.0 as *mut Vec<HWND>) };
    windows.push(window);
    BOOL(1)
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

/// What the shell says about an app or about a shortcut to one.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    /// What the task bar groups the windows of the app by.
    pub id: Option<String>,
    /// A packaged app has none.
    pub program: Option<PathBuf>,
    pub arguments: String,
}

/// An app in the folder of all apps, which holds what the start menu shows.
pub fn installed_app(id: &str) -> Option<Item> {
    let _com = Com::start();
    // SAFETY: the text lives until the call returns, and the item counts its
    // references.
    let item: IShellItem2 = unsafe {
        SHCreateItemInKnownFolder(
            &FOLDERID_AppsFolder,
            KF_FLAG_DONT_VERIFY,
            &HSTRING::from(id),
        )
    }
    .ok()?;
    about(&item)
}

/// An app from a panel: a program, a shortcut, or an entry of the folder of
/// all apps.
pub fn app_item(path: &Path) -> Option<Item> {
    let _com = Com::start();
    // SAFETY: as in `installed_app`.
    let item: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(path), None) }.ok()?;
    about(&item)
}

/// Copies a text and gives it back to the system.
fn copied(text: windows::core::Result<PWSTR>) -> Option<String> {
    let text = text.ok()?;
    // SAFETY: the system allocated the text, which ends with a null, and it
    // is freed once.
    let copy = unsafe {
        let copy = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        copy
    };
    Some(copy).filter(|copy| !copy.is_empty())
}

fn about(item: &IShellItem2) -> Option<Item> {
    // SAFETY: the keys are constants.
    let get = |key: &PROPERTYKEY| copied(unsafe { item.GetString(key) });
    Some(Item {
        // SAFETY: the call takes a plain number.
        name: copied(unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) })?,
        id: get(&PKEY_AppUserModel_ID),
        program: get(&PKEY_Link_TargetParsingPath).map(PathBuf::from),
        arguments: get(&PKEY_Link_Arguments).unwrap_or_default(),
    })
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

/// A moment as the clock on the wall shows it.
pub type Local = SYSTEMTIME;

/// Windows counts in tenths of a microsecond from the year 1601.
const TICKS: u64 = 10_000_000;
const UNIX_IN_TICKS: u64 = 11_644_473_600 * TICKS;

fn moment(ticks: u64) -> Option<Local> {
    let file = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut moment = SYSTEMTIME::default();
    // SAFETY: both structures are ours and live until the call returns.
    unsafe { FileTimeToSystemTime(&raw const file, &raw mut moment) }.ok()?;
    Some(moment)
}

/// The moment in the time zone of the user, by the rules of that year.
pub fn local_time(at: SystemTime) -> Option<Local> {
    let since = at.duration_since(UNIX_EPOCH).ok()?;
    let ticks = u64::try_from(since.as_nanos() / 100).ok()?;
    let universal = moment(ticks.checked_add(UNIX_IN_TICKS)?)?;
    let mut local = SYSTEMTIME::default();
    // SAFETY: as above. Without a zone it is the one of the user.
    unsafe { SystemTimeToTzSpecificLocalTimeEx(None, &raw const universal, &raw mut local) }
        .ok()?;
    Some(local)
}

/// The day before, by the calendar and not by the clock: a day can have 23 or
/// 25 hours.
pub fn day_before(day: &Local) -> Option<Local> {
    let noon = SYSTEMTIME { wHour: 12, ..*day };
    let mut file = FILETIME::default();
    // SAFETY: as above.
    unsafe { SystemTimeToFileTime(&raw const noon, &raw mut file) }.ok()?;
    let ticks = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
    moment(ticks.checked_sub(24 * 60 * 60 * TICKS)?)
}

/// The date in words, in the user's own format.
pub fn written_day(day: &Local) -> Option<String> {
    let mut buffer = [0_u16; 128];
    let user = PCWSTR::null();
    // SAFETY: the structure and the buffer are ours, and the binding passes
    // the length of the buffer. No name of a region means the user's own.
    let length = unsafe {
        let day = Some(std::ptr::from_ref(day));
        GetDateFormatEx(user, DATE_LONGDATE, day, None, Some(&mut buffer), None)
    };
    text(&buffer, length)
}

/// The time of day in the user's own format.
pub fn written_time(at: &Local, with_seconds: bool) -> Option<String> {
    let mut buffer = [0_u16; 64];
    let how = if with_seconds {
        TIME_FORMAT_FLAGS(0)
    } else {
        TIME_NOSECONDS
    };
    // SAFETY: as above.
    let length = unsafe {
        let at = Some(std::ptr::from_ref(at));
        GetTimeFormatEx(PCWSTR::null(), how, at, None, Some(&mut buffer))
    };
    text(&buffer, length)
}

/// A text with its null in the first part of a buffer.
fn text(buffer: &[u16], length: i32) -> Option<String> {
    let end = usize::try_from(length).ok()?.checked_sub(1)?;
    Some(String::from_utf16_lossy(buffer.get(..end)?))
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
    let Processes(processes) = Processes::now();
    processes.into_keys().filter_map(program).collect()
}

/// Every process with the one that started it. That one can be gone, and its
/// number can belong to another process by now.
pub struct Processes(HashMap<u32, u32>);

impl Processes {
    /// The list takes Windows some milliseconds.
    pub fn now() -> Processes {
        let mut processes = HashMap::new();
        // SAFETY: the snapshot takes no pointers.
        let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
            return Processes(processes);
        };
        let snapshot = Handle(snapshot);
        let mut entry = PROCESSENTRY32W {
            dwSize: u32::try_from(size_of::<PROCESSENTRY32W>()).expect("a small structure"),
            ..Default::default()
        };
        // SAFETY: the entry is ours and has its size, here and below.
        let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) }.is_ok();
        while more {
            processes.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            // SAFETY: see above.
            more = unsafe { Process32NextW(snapshot.0, &raw mut entry) }.is_ok();
        }
        Processes(processes)
    }

    /// The process that started another one, if it still runs.
    pub fn parent(&self, process: u32) -> Option<u32> {
        let parent = *self.0.get(&process)?;
        // A parent is older. A younger process only got its number.
        let is_older = started(&open_process(parent)?)? <= started(&open_process(process)?)?;
        is_older.then_some(parent)
    }

    /// What there is to know about a process that runs.
    pub fn program(&self, id: u32) -> Option<Program> {
        Some(Program {
            parent: self.parent(id),
            ..process(id)?
        })
    }
}

fn open_process(process: u32) -> Option<Handle> {
    // SAFETY: the function takes any process number.
    let opened = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) };
    opened.ok().map(Handle)
}

/// When a process started, in units of the system.
fn started(process: &Handle) -> Option<u64> {
    let mut times = [FILETIME::default(); 4];
    let [start, end, kernel, user] = &mut times;
    // SAFETY: the four structures are ours.
    unsafe { GetProcessTimes(process.0, start, end, kernel, user) }.ok()?;
    Some(u64::from(start.dwHighDateTime) << 32 | u64::from(start.dwLowDateTime))
}

/// The identity of a process that runs from a package.
fn package(process: &Handle) -> Option<String> {
    let mut name = [0_u16; 256];
    let mut length = u32::try_from(name.len()).expect("a small buffer");
    let to = PWSTR(name.as_mut_ptr());
    // SAFETY: the buffer is ours and `length` is its length.
    let answer = unsafe { GetApplicationUserModelId(process.0, &raw mut length, Some(to)) };
    // The length counts the null at the end.
    let end = usize::try_from(length).ok()?.checked_sub(1)?;
    answer.is_ok().then_some(())?;
    Some(String::from_utf16_lossy(name.get(..end)?))
}

fn process(id: u32) -> Option<Program> {
    Some(Program {
        path: program(id)?,
        package: package(&open_process(id)?),
        parent: None,
    })
}

/// The program whose window the user looks at. `is_desktop` tells the class
/// of a window that belongs to no app.
pub fn program_in_front(is_desktop: &dyn Fn(&str) -> bool) -> Option<Program> {
    let mut class = [0_u16; 128];
    // SAFETY: the calls take any handle, also one of a window that is gone,
    // and the buffer is ours.
    let (window, length) = unsafe {
        let window = GetForegroundWindow();
        (window, GetClassNameW(window, &mut class))
    };
    let class = String::from_utf16_lossy(class.get(..usize::try_from(length).ok()?)?);
    if class.is_empty() || is_desktop(&class) {
        return None;
    }
    // Windows draws the frame of some apps itself and puts their window into
    // it.
    // SAFETY: as above. The texts are constants.
    let inside =
        unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), None) };
    let window = inside.ok().filter(|_| class == "ApplicationFrameWindow");
    let mut owner = 0;
    // SAFETY: as above, and the number is ours.
    unsafe {
        let window = window.unwrap_or_else(|| GetForegroundWindow());
        GetWindowThreadProcessId(window, Some(&raw mut owner));
    }
    process(owner)
}

/// What a program calls itself.
pub fn description(program: &Path) -> Option<String> {
    let _com = Com::start();
    // SAFETY: as in `installed_app`.
    let item: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(program), None) }.ok()?;
    copied(unsafe { item.GetString(&PKEY_FileDescription) })
}

/// The file a process runs.
fn program(process: u32) -> Option<PathBuf> {
    let process = open_process(process)?;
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

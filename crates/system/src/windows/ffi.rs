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
pub mod front;

use std::os::windows::io::AsRawHandle as _;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use windows::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HANDLE_FLAG_INHERIT, HANDLE_FLAGS, HWND, LPARAM, PROPERTYKEY,
    SYSTEMTIME, SetHandleInformation,
};
use windows::Win32::Globalization::{
    DATE_LONGDATE, GetDateFormatEx, GetLocaleInfoEx, GetNumberFormatEx, GetTimeFormatEx,
    GetUserPreferredUILanguages, LOCALE_SDECIMAL, LOCALE_SGROUPING, LOCALE_STHOUSAND,
    MUI_LANGUAGE_NAME, NUMBERFMTW, TIME_FORMAT_FLAGS, TIME_NOSECONDS,
};
use windows::Win32::Storage::EnhancedStorage::{
    PKEY_AppUserModel_ID, PKEY_Link_Arguments, PKEY_Link_TargetParsingPath,
};
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::System::Console::{
    AttachConsole, FreeConsole, GetConsoleProcessList, GetConsoleWindow,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, TerminateJobObject,
};
use windows::Win32::System::Registry::{
    HKEY, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegNotifyChangeKeyValue,
};
use windows::Win32::System::RemoteDesktop::{
    WTS_CURRENT_SESSION, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW, WTSSessionInfoEx,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_BASIC_INFORMATION, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTimeEx,
};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows::Win32::UI::Shell::{
    ASSOCF_IS_PROTOCOL, ASSOCSTR, ASSOCSTR_APPID, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME,
    ASSOCSTR_PROGID, AssocQueryStringW, FOLDERID_AppsFolder, IShellItem2, KF_FLAG_DONT_VERIFY,
    SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, SHCreateItemFromParsingName,
    SHCreateItemInKnownFolder, SHLoadIndirectString, SIGDN_NORMALDISPLAY, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, EnumWindows, FindWindowExW, GA_ROOTOWNER, GW_OWNER, GetAncestor,
    GetClassNameW, GetForegroundWindow, GetWindow, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_RESTORE, SW_SHOWNORMAL,
    SetForegroundWindow, ShowWindowAsync,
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

/// A program and everything that it starts from now on. They go on when this
/// value goes away.
pub struct Job(Handle);

impl Job {
    /// `None` when the system refuses it, for example because the program has
    /// ended.
    pub fn with(child: &Child) -> Option<Job> {
        // SAFETY: the call takes no pointer, and the new handle is ours.
        let job = Handle(unsafe { CreateJobObjectW(None, None) }.ok()?);
        // SAFETY: both handles are open for the time of the call.
        unsafe { AssignProcessToJobObject(job.0, HANDLE(child.as_raw_handle())) }.ok()?;
        Some(Job(job))
    }

    /// Ends all of them.
    pub fn stop(&self) {
        // SAFETY: the handle is open as long as this value lives.
        let _ = unsafe { TerminateJobObject(self.0.0, 1) };
    }
}

/// Brings the window of a program to the front that was there last. `false`
/// when the program has none, or when the system does not allow it.
pub fn bring_forward(program: &Path) -> bool {
    let window = shown().find(|window| {
        let mut process = 0;
        // SAFETY: the call takes any handle, also one of a window that is gone.
        unsafe { GetWindowThreadProcessId(*window, Some(&raw mut process)) };
        self::program(process)
            .is_some_and(|path| path.as_os_str().eq_ignore_ascii_case(program.as_os_str()))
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

/// The windows that a user knows as such, from the front to the back.
fn shown() -> impl Iterator<Item = HWND> {
    let mut windows: Vec<HWND> = Vec::new();
    // SAFETY: the vector is ours, and the function keeps no pointer to it. An
    // error leaves the windows that are there already.
    let _ = unsafe { EnumWindows(Some(collect), LPARAM(&raw mut windows as isize)) };
    // An app has windows for its own use. They are hidden, or have no title,
    // or belong to another window.
    // SAFETY: the calls take any handle, also one of a window that is gone.
    windows.into_iter().filter(|window| unsafe {
        IsWindowVisible(*window).as_bool()
            && GetWindowTextLengthW(*window) > 0
            && GetWindow(*window, GW_OWNER).is_err()
    })
}

/// The programs that have a window, from the front to the back. Minimized
/// windows and those on other desktops are in it.
pub fn programs_with_window(is_desktop: &dyn Fn(&str) -> bool) -> Vec<Program> {
    shown()
        .filter_map(|window| program_of(window, is_desktop))
        .collect()
}

/// The programs of the windows with the title of each, beginning with the one
/// that the user looks at. No program has to answer for that.
pub fn titles<'a>(
    is_desktop: &'a dyn Fn(&str) -> bool,
) -> impl Iterator<Item = (Program, String)> + 'a {
    // SAFETY: the call takes nothing.
    let front = unsafe { GetForegroundWindow() };
    let windows = std::iter::once(front).chain(shown());
    windows.filter_map(|window| Some((program_of(window, is_desktop)?, title(window))))
}

fn title(window: HWND) -> String {
    // SAFETY: the calls take any handle, also one of a window that is gone,
    // and the buffer is ours.
    unsafe {
        let length = usize::try_from(GetWindowTextLengthW(window)).unwrap_or_default();
        let mut buffer = vec![0_u16; length + 1];
        let written = GetWindowTextW(window, &mut buffer);
        text(&buffer, written + 1).unwrap_or_default()
    }
}

/// Adds a window to the vector that `to` points at.
extern "system" fn collect(window: HWND, to: LPARAM) -> BOOL {
    // SAFETY: `shown` passes its vector and waits for the last call.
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

/// Waits until something below the key changes. What changed since the last
/// call with the same key counts too.
pub fn wait_for_change(key: &windows_registry::Key) -> windows::core::Result<()> {
    // SAFETY: the key is open for reading, which includes this, and lives
    // until the call returns.
    let result = unsafe {
        RegNotifyChangeKeyValue(
            HKEY(key.as_raw()),
            true,
            REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET,
            None,
            false,
        )
    };
    result.ok()
}

/// The class that opens links with this scheme, by the user's choice.
pub fn class_for(scheme: &str) -> Option<String> {
    about_scheme(scheme, ASSOCSTR_PROGID)
}

/// A packaged handler's app ID identifies its family before the '!'.
pub fn app_id_for(scheme: &str) -> Option<String> {
    about_scheme(scheme, ASSOCSTR_APPID)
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

/// The locale of the user, including changes made in Region.
fn regional(field: u32) -> Option<Vec<u16>> {
    let mut buffer = vec![0_u16; 32];
    // SAFETY: null requests the user's locale. The binding takes the length
    // of the given buffer and the call writes a zero-terminated string.
    let length = unsafe { GetLocaleInfoEx(PCWSTR::null(), field, Some(&mut buffer)) };
    if length <= 0 {
        return None;
    }
    buffer.truncate(length as usize);
    Some(buffer)
}

/// Keep the grouping of the user, with zero digits after the decimal point.
pub fn integer(value: u64) -> Option<String> {
    let sizes = regional(LOCALE_SGROUPING)?;
    let sizes = String::from_utf16(sizes.strip_suffix(&[0])?).ok()?;
    // LOCALE_SGROUPING writes the common formats as "3;0" and "3;2;0".
    // NUMBERFMTW wants the sizes together, without the final zero.
    let grouping = match sizes.as_str() {
        "0" => 0,
        "3;2;0" => 32,
        _ => sizes
            .strip_suffix(";0")?
            .parse::<u32>()
            .ok()
            .filter(|n| *n <= 9)?,
    };
    let mut decimal = regional(LOCALE_SDECIMAL)?;
    let mut separator = regional(LOCALE_STHOUSAND)?;
    let format = NUMBERFMTW {
        NumDigits: 0,
        LeadingZero: 1,
        Grouping: grouping,
        lpDecimalSep: PWSTR(decimal.as_mut_ptr()),
        lpThousandSep: PWSTR(separator.as_mut_ptr()),
        NegativeOrder: 1,
    };
    let input = HSTRING::from(value.to_string());
    let mut output = [0_u16; 128];
    // SAFETY: both separator strings keep their terminating zero and live
    // until the call returns. The binding passes the output's real size.
    let length = unsafe {
        GetNumberFormatEx(
            PCWSTR::null(),
            0,
            &input,
            Some(&raw const format),
            Some(&mut output),
        )
    };
    if length <= 1 {
        return None;
    }
    String::from_utf16(&output[..length as usize - 1]).ok()
}

/// Windows returns a list of language tags separated by zeros, in the order
/// set for this account. The last tag ends in two zeros.
pub fn languages() -> Vec<String> {
    let (mut count, mut length) = (0, 0);
    // SAFETY: the first call asks for a length in UTF-16 code units. The
    // second gets a buffer of exactly that length. Neither pointer escapes.
    let mut buffer;
    unsafe {
        if GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &raw mut count, None, &raw mut length)
            .is_err()
            || length == 0
        {
            return Vec::new();
        }
        buffer = vec![0_u16; length as usize];
        if GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &raw mut count,
            Some(PWSTR(buffer.as_mut_ptr())),
            &raw mut length,
        )
        .is_err()
        {
            return Vec::new();
        }
    }
    buffer
        .split(|unit| *unit == 0)
        .take_while(|tag| !tag.is_empty())
        .filter_map(|tag| String::from_utf16(tag).ok())
        .collect()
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

/// How many seconds the clocks of the user are ahead of UTC at this moment.
pub fn ahead_of_utc(at: SystemTime) -> Option<i64> {
    let mut file = FILETIME::default();
    let local = local_time(at)?;
    // SAFETY: both structures are ours and live as long as the call.
    unsafe { SystemTimeToFileTime(&raw const local, &raw mut file) }.ok()?;
    let ticks = u64::from(file.dwHighDateTime) << 32 | u64::from(file.dwLowDateTime);
    let local = ticks.checked_sub(UNIX_IN_TICKS)? / TICKS;
    let universal = at.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(local.cast_signed() - universal.cast_signed())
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

/// The process that started this program, if it still runs.
pub fn parent_of_this() -> Option<u32> {
    parent(&open_process(std::process::id())?)
}

/// The process that started another one, if it still runs. A snapshot of all
/// processes has it too, but that takes some milliseconds, and a link waits.
fn parent(process: &Handle) -> Option<u32> {
    let mut about = PROCESS_BASIC_INFORMATION::default();
    let size = u32::try_from(size_of_val(&about)).expect("a small structure");
    let mut filled = 0;
    // SAFETY: the structure is ours and has the size that the call gets.
    let answer = unsafe {
        NtQueryInformationProcess(
            process.0,
            ProcessBasicInformation,
            (&raw mut about).cast(),
            size,
            &raw mut filled,
        )
    };
    if answer.is_err() || filled != size {
        return None;
    }
    let parent = u32::try_from(about.InheritedFromUniqueProcessId).ok()?;
    // A parent is older. A younger process only got its number.
    (started(&open_process(parent)?)? <= started(process)?).then_some(parent)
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

pub fn process(id: u32) -> Option<Program> {
    let process = open_process(id)?;
    Some(Program {
        path: file_of(&process)?,
        package: package(&process),
        parent: parent(&process),
    })
}

/// The program whose window the user looks at. `is_desktop` tells the class
/// of a window that belongs to no app.
pub fn program_in_front(is_desktop: &dyn Fn(&str) -> bool) -> Option<Program> {
    // SAFETY: the call takes nothing.
    program_of(unsafe { GetForegroundWindow() }, is_desktop)
}

fn program_of(window: HWND, is_desktop: &dyn Fn(&str) -> bool) -> Option<Program> {
    let mut class = [0_u16; 128];
    // SAFETY: the call takes any handle, also one of a window that is gone,
    // and the buffer is ours.
    let length = unsafe { GetClassNameW(window, &mut class) };
    let class = String::from_utf16_lossy(class.get(..usize::try_from(length).ok()?)?);
    if class.is_empty() || is_desktop(&class) {
        return None;
    }
    // Windows draws the frame of some apps itself and puts their window into
    // it.
    // SAFETY: as above. The texts are constants.
    let inside =
        unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), None) };
    let inside = inside.ok().filter(|_| class == "ApplicationFrameWindow");
    let mut owner = 0;
    // SAFETY: as above, and the number is ours.
    unsafe { GetWindowThreadProcessId(inside.unwrap_or(window), Some(&raw mut owner)) };
    process(owner)
}

/// A window with text, or what stands for one in a terminal of today.
pub struct Console {
    pub is_in_front: bool,
    pub processes: Vec<u32>,
}

/// The console that a process writes to. An agent hides the one of a command
/// that it runs.
pub fn console_of(process: u32) -> Option<Console> {
    let mut processes = vec![0_u32; 64];
    // SAFETY: the calls take any process number and any handle, and the list
    // is ours. This program has no console of its own, and gives the other one
    // back at once.
    let (console, count) = unsafe {
        AttachConsole(process).ok()?;
        let found = (GetConsoleWindow(), GetConsoleProcessList(&mut processes));
        let _ = FreeConsole();
        found
    };
    // The count is larger than the list when that is too short.
    let count = usize::try_from(count).unwrap_or(usize::MAX);
    processes.truncate(if count > processes.len() { 0 } else { count });
    // Behind a terminal of today the window of the console is not shown, and
    // belongs to that of the terminal.
    // SAFETY: the calls take any handle.
    let (window, front) = unsafe { (GetAncestor(console, GA_ROOTOWNER), GetForegroundWindow()) };
    Some(Console {
        is_in_front: !window.is_invalid() && window == front,
        processes,
    })
}

/// How long a process runs.
pub fn age(process: u32) -> Option<Duration> {
    /// From the year in which the system starts to count to that of Rust.
    const YEARS: Duration = Duration::from_secs(11_644_473_600);
    let started = started(&open_process(process)?)?;
    let started = Duration::from_micros(started / 10);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()? + YEARS;
    now.checked_sub(started)
}

/// What a program calls itself, in the first language that it has.
pub fn description(program: &Path) -> Option<String> {
    let file = HSTRING::from(program);
    // SAFETY: the file name ends with a null, here and below.
    let size = unsafe { GetFileVersionInfoSizeW(&file, None) };
    // Its parts begin at multiples of 32 bits.
    let mut about = vec![0_u32; usize::try_from(size).ok()?.div_ceil(size_of::<u32>())];
    // SAFETY: the buffer is ours and has at least the size that the call gets.
    unsafe { GetFileVersionInfoW(&file, None, size, about.as_mut_ptr().cast()) }.ok()?;
    let language = version_value(&about, r"\VarFileInfo\Translation")?;
    let [language, letters, ..] = language else {
        return None;
    };
    let name = format!(r"\StringFileInfo\{language:04x}{letters:04x}\FileDescription");
    let name = String::from_utf16_lossy(version_value(&about, &name)?);
    let name = name.trim_end_matches('\0').trim();
    (!name.is_empty()).then(|| name.to_owned())
}

/// A value from what a program says about itself. Every value that is read
/// here consists of words of 16 bits.
fn version_value<'a>(about: &'a [u32], name: &str) -> Option<&'a [u16]> {
    let is_text = name.starts_with(r"\StringFileInfo");
    let mut value = std::ptr::null_mut();
    let mut length = 0;
    // SAFETY: the buffer was filled by GetFileVersionInfoW, and the two
    // results are ours.
    let found = unsafe {
        VerQueryValueW(
            about.as_ptr().cast(),
            &HSTRING::from(name),
            &raw mut value,
            &raw mut length,
        )
    };
    let length = usize::try_from(length).ok()?;
    // The length of a text is in letters, any other one in bytes.
    let words = if is_text { length } else { length / 2 };
    if !found.as_bool() || value.is_null() || words == 0 {
        return None;
    }
    // SAFETY: the value lies in the buffer, which lives as long as the
    // result, and the system aligns the values to 32 bits.
    Some(unsafe { std::slice::from_raw_parts(value.cast::<u16>(), words) })
}

/// The file a process runs.
fn program(process: u32) -> Option<PathBuf> {
    file_of(&open_process(process)?)
}

fn file_of(process: &Handle) -> Option<PathBuf> {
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

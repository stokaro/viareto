//! The icon beside the clock, and the window that Windows talks to about it.
//!
//! The user never sees that window. It has to be a window of the top level,
//! because only those hear that the task bar is new, that its colors have
//! changed or that the session ends.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    CloseHandle, ERROR_CLASS_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM,
};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOWTEXT, GetSysColor};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Recovery::{
    RESTART_NO_CRASH, RESTART_NO_HANG, RESTART_NO_REBOOT, RegisterApplicationRestart,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
    NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
    Shell_NotifyIconGetRect, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIcon, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, FindWindowW,
    GetWindowThreadProcessId, HICON, KillTimer, PostMessageW, RegisterClassW,
    RegisterWindowMessageW, SPI_GETHIGHCONTRAST, SetTimer, SystemParametersInfoW, WM_APP, WM_CLOSE,
    WM_CONTEXTMENU, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_ENDSESSION, WM_QUERYENDSESSION,
    WM_SETTINGCHANGE, WM_THEMECHANGED, WM_TIMER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows_core::{Error, HSTRING, PCWSTR, PWSTR, Result, w};

use super::draw::Pixels;

/// What Windows says.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    /// The user has used the icon, which is at this place of the screen.
    Used((i32, i32)),
    /// The task bar has other colors or another size.
    Changed,
    /// The session ends, or another program asks this one to.
    Ending,
}

type Handler = Rc<dyn Fn(Notice)>;

/// The class of the window, by which an installer and a test find it.
const CLASS: PCWSTR = w!("ViaretoTray");

/// The message for everything that the user does with the icon.
const USED: u32 = WM_APP + 1;
/// Space or Return on the icon. The crate does not have it.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;
const NUMBER: u32 = 1;
const TIMER: usize = 1;
/// How often the icon tries again, in milliseconds. Right after the start of
/// a session the task bar may not be there yet.
const AGAIN: u32 = 2000;
/// Windows stops a program that needs more than five seconds to end.
const LAST: Duration = Duration::from_secs(4);

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
    /// What is or should be beside the clock.
    static ICON: RefCell<Option<Icon>> = const { RefCell::new(None) };
    /// The message that a new task bar sends to every window.
    static NEW_BAR: Cell<u32> = const { Cell::new(0) };
}

#[derive(Clone)]
struct Icon {
    window: HWND,
    label: String,
    picture: HICON,
    is_there: bool,
}

/// The application is done, and Windows may end the program.
static IS_DONE: (Mutex<bool>, Condvar) = (Mutex::new(false), Condvar::new());

/// Says that nothing is left to do when the session ends.
pub fn done() {
    *IS_DONE.0.lock().unwrap_or_else(|error| error.into_inner()) = true;
    IS_DONE.1.notify_all();
}

/// Gives the application its time. The program can end as soon as the handler
/// of the message returns.
fn wait_for_the_end() {
    let is_done = IS_DONE.0.lock().unwrap_or_else(|error| error.into_inner());
    let _ = IS_DONE
        .1
        .wait_timeout_while(is_done, LAST, |is_done| !*is_done);
}

fn tell(notice: Notice) {
    let handler = HANDLER.with_borrow(Clone::clone);
    if let Some(handler) = handler {
        handler(notice);
    }
}

/// The two halves of a number, which are places on the screen.
fn halves(number: usize) -> (i32, i32) {
    let half = |bits: usize| i32::from((bits & 0xFFFF) as u16 as i16);
    (half(number), half(number >> 16))
}

unsafe extern "system" fn hear(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    match message {
        USED => {
            // The lower half is what happened, the upper one is the icon.
            let what = (long.0 & 0xFFFF) as u32;
            if [NIN_SELECT, NIN_KEYSELECT, WM_CONTEXTMENU].contains(&what) {
                tell(Notice::Used(halves(wide.0)));
            }
            LRESULT(0)
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DISPLAYCHANGE | WM_DPICHANGED => {
            tell(Notice::Changed);
            LRESULT(0)
        }
        WM_QUERYENDSESSION => LRESULT(1),
        WM_ENDSESSION => {
            if wide.0 != 0 {
                tell(Notice::Ending);
                wait_for_the_end();
            }
            LRESULT(0)
        }
        // An installer asks this way.
        WM_CLOSE => {
            tell(Notice::Ending);
            LRESULT(0)
        }
        WM_TIMER => {
            place();
            LRESULT(0)
        }
        _ if message == NEW_BAR.get() => {
            set_there(false);
            place();
            tell(Notice::Changed);
            LRESULT(0)
        }
        // SAFETY: the arguments are the ones that the system passed.
        _ => unsafe { DefWindowProcW(window, message, wide, long) },
    }
}

/// Makes the window that hears what Windows says, on the thread of the shell.
/// It lives as long as the program.
pub fn listen(handler: impl Fn(Notice) + 'static) -> Result<u64> {
    HANDLER.set(Some(Rc::new(handler)));
    // SAFETY: the texts are constants, the function has the right type, and
    // the window belongs to this thread.
    unsafe {
        NEW_BAR.set(RegisterWindowMessageW(w!("TaskbarCreated")));
        let program = GetModuleHandleW(PCWSTR::null())?;
        let description = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: program.into(),
            lpszClassName: CLASS,
            ..Default::default()
        };
        if RegisterClassW(&description) == 0 {
            let error = Error::from_thread();
            if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(error);
            }
        }
        let window = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            CLASS,
            w!("Viareto"),
            WS_POPUP,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(program.into()),
            None,
        )?;
        Ok(window.0 as usize as u64)
    }
}

/// A handle of a process, which is closed once.
struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and nobody else has it.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

impl Process {
    /// The process that has made a window.
    fn of(window: HWND) -> Result<Process> {
        let mut number = 0;
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: the functions take any window and any number, and the place
        // for the number is on this stack.
        unsafe {
            GetWindowThreadProcessId(window, Some(&raw mut number));
            OpenProcess(rights, false, number).map(Process)
        }
    }

    fn program(&self) -> Result<PathBuf> {
        let mut path = [0; 1024];
        let mut length = path.len() as u32;
        // SAFETY: the buffer has this length, and the function writes how much
        // of it is the path.
        unsafe {
            QueryFullProcessImageNameW(
                self.0,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &raw mut length,
            )?;
        }
        Ok(String::from_utf16_lossy(&path[..length as usize]).into())
    }

    fn has_ended(&self, limit: Duration) -> bool {
        // SAFETY: the handle is open and may be waited for.
        unsafe { WaitForSingleObject(self.0, limit.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

/// Ends the applications that run from this file. Another copy of Viareto,
/// such as one that was only unpacked, goes on.
pub fn end_running(program: &Path, limit: Duration) -> bool {
    let start = Instant::now();
    // SAFETY: the class is a constant, and no window is excluded.
    let Ok(window) = (unsafe { FindWindowW(CLASS, PCWSTR::null()) }) else {
        return true;
    };
    let Ok(process) = Process::of(window) else {
        return false;
    };
    let is_this = process
        .program()
        .is_ok_and(|path| path.as_os_str().eq_ignore_ascii_case(program.as_os_str()));
    if !is_this {
        return true;
    }
    // SAFETY: the function takes any handle, and the message has no pointers.
    let asked = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    asked.is_ok() && process.has_ended(limit.saturating_sub(start.elapsed()))
}

/// Tells Windows how to start this program after an installer has ended it.
/// It does not come back by itself after a crash or a new start of Windows.
pub fn come_back_after_update(arguments: &str) {
    let arguments = HSTRING::from(arguments);
    let flags = RESTART_NO_CRASH | RESTART_NO_HANG | RESTART_NO_REBOOT;
    // SAFETY: the text lives until the call returns, which copies it. Without
    // success the user starts the program again.
    let _ = unsafe { RegisterApplicationRestart(&arguments, flags) };
}

/// The window goes with its icon.
pub fn stop(window: u64) {
    hide();
    HANDLER.set(None);
    // SAFETY: the function takes any handle, and this thread has made the
    // window.
    let _ = unsafe { DestroyWindow(HWND(window as usize as *mut _)) };
}

fn data(icon: &Icon) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: icon.window,
        uID: NUMBER,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
        uCallbackMessage: USED,
        hIcon: icon.picture,
        ..Default::default()
    };
    // The last place stays empty, because it ends the text.
    let label: Vec<u16> = icon.label.encode_utf16().take(127).collect();
    data.szTip[..label.len()].copy_from_slice(&label);
    data
}

fn set_there(is_there: bool) {
    ICON.with_borrow_mut(|icon| {
        if let Some(icon) = icon {
            icon.is_there = is_there;
        }
    });
}

/// Brings the icon to what is wanted. Windows can send a message to `hear`
/// while the task bar answers, so nothing is borrowed meanwhile.
fn place() {
    let Some(icon) = ICON.with_borrow(Clone::clone) else {
        return;
    };
    let mut data = data(&icon);
    // SAFETY: the structure is filled in and says its size. The timer belongs
    // to the window of this thread.
    unsafe {
        if icon.is_there && Shell_NotifyIconW(NIM_MODIFY, &raw const data).as_bool() {
            return;
        }
        let is_there = Shell_NotifyIconW(NIM_ADD, &raw const data).as_bool();
        if is_there {
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &raw const data);
            let _ = KillTimer(Some(icon.window), TIMER);
        } else {
            SetTimer(Some(icon.window), TIMER, AGAIN, None);
        }
        set_there(is_there);
    }
}

/// Shows the icon, or changes the one that is there. `pixels` has the colors
/// multiplied by the alpha, as everything that is drawn here.
pub fn show(window: u64, label: &str, pixels: &Pixels) -> Result<()> {
    let side = i32::try_from(pixels.side).unwrap_or(16);
    let colors = straight(&pixels.bytes);
    // One bit for each pixel, in lines of whole pairs of bytes. The alpha of
    // the colors makes it meaningless.
    let mask = vec![0_u8; (pixels.side.div_ceil(16) * 2 * pixels.side) as usize];
    // SAFETY: both pictures have the size that the call is told.
    let picture = unsafe { CreateIcon(None, side, side, 1, 32, mask.as_ptr(), colors.as_ptr()) }?;
    let old = ICON.with_borrow_mut(|icon| {
        let is_there = icon.as_ref().is_some_and(|icon| icon.is_there);
        icon.replace(Icon {
            window: HWND(window as usize as *mut _),
            label: label.to_owned(),
            picture,
            is_there,
        })
    });
    place();
    if let Some(old) = old {
        // SAFETY: the task bar has a copy of the new picture, and nobody uses
        // the old one.
        let _ = unsafe { DestroyIcon(old.picture) };
    }
    Ok(())
}

pub fn hide() {
    let Some(icon) = ICON.take() else { return };
    let data = data(&icon);
    // SAFETY: the structure is filled in, and the picture is given back once.
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &raw const data);
        let _ = KillTimer(Some(icon.window), TIMER);
        let _ = DestroyIcon(icon.picture);
    }
}

/// An icon has its colors as they are, not multiplied by the alpha.
fn straight(bytes: &[u8]) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for color in &mut pixel[..3] {
            let whole = (u32::from(*color) * 255 + alpha / 2).checked_div(alpha);
            *color = whole.unwrap_or(0).min(255) as u8;
        }
    }
    bytes
}

/// The middle of the icon on the screen. Without one, or while Windows hides
/// it among others, there may be no answer.
pub fn middle(window: u64) -> Option<(i32, i32)> {
    let icon = NOTIFYICONIDENTIFIER {
        cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
        hWnd: HWND(window as usize as *mut _),
        uID: NUMBER,
        ..Default::default()
    };
    // SAFETY: the structure is filled in and says its size.
    let place = unsafe { Shell_NotifyIconGetRect(&raw const icon) }.ok()?;
    Some((
        i32::midpoint(place.left, place.right),
        i32::midpoint(place.top, place.bottom),
    ))
}

/// The side of the icon in pixels, on the task bar of the first screen.
pub fn side() -> u32 {
    // SAFETY: the text is a constant, and the function takes any handle.
    let density = unsafe {
        let bar = FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null());
        bar.map_or(0, |bar| GetDpiForWindow(bar))
    };
    match density {
        0 => 16,
        density => (16 * density + 48) / 96,
    }
}

/// The color for a sign on the task bar: red, green and blue.
pub fn ink() -> [u8; 3] {
    let mut contrast = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is ours and says its size. The text in it belongs
    // to the system and is not used.
    let has_contrast = unsafe {
        let to = (&raw mut contrast).cast();
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            contrast.cbSize,
            Some(to),
            Default::default(),
        )
        .is_ok()
    };
    if has_contrast && contrast.dwFlags.contains(HCF_HIGHCONTRASTON) {
        // SAFETY: the function takes any number.
        let color = unsafe { GetSysColor(COLOR_WINDOWTEXT) };
        return [color as u8, (color >> 8) as u8, (color >> 16) as u8];
    }
    let mut is_light = 0_u32;
    let mut size = size_of::<u32>() as u32;
    let key = HSTRING::from("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    // SAFETY: the number is ours, has the size that the call is told, and lives
    // until the call returns.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &key,
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut is_light).cast()),
            Some(&raw mut size),
        )
    };
    // Before there was a choice, the task bar was dark.
    match result.is_ok() && is_light != 0 {
        true => [0x1B; 3],
        false => [0xFF; 3],
    }
}

/// Sends what the task bar sends when the user clicks the icon.
#[cfg(feature = "probe")]
pub fn click(window: u64, (across, down): (i32, i32)) {
    let place = (across & 0xFFFF) as usize | ((down & 0xFFFF) as usize) << 16;
    let what = NIN_SELECT as isize | (NUMBER as isize) << 16;
    send(window, USED, place, what);
}

/// Sends what a new task bar sends to every window.
#[cfg(feature = "probe")]
pub fn renew(window: u64) {
    // SAFETY: the text is a constant.
    let new = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
    send(window, new, 0, 0);
}

/// Asks the program to end, as an installer does.
#[cfg(feature = "probe")]
pub fn ask_to_end(window: u64) {
    send(window, WM_CLOSE, 0, 0);
}

#[cfg(feature = "probe")]
fn send(window: u64, message: u32, wide: usize, long: isize) {
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
    let window = HWND(window as usize as *mut _);
    // SAFETY: the function takes any handle, and the messages have plain
    // numbers.
    let sent = unsafe { PostMessageW(Some(window), message, WPARAM(wide), LPARAM(long)) };
    assert!(sent.is_ok(), "the message is sent: {sent:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_can_be_left_of_the_first_screen() {
        assert_eq!(halves(0x0010_FFF0), (-16, 16));
        assert_eq!(halves(0xFFFF_0001), (1, -1));
    }

    #[test]
    fn an_icon_has_its_colors_as_they_are() {
        let drawn = [0, 0, 0, 0, 64, 128, 0, 128, 255, 255, 255, 255];
        let wanted = [0, 0, 0, 0, 128, 255, 0, 128, 255, 255, 255, 255];
        assert_eq!(straight(&drawn), wanted);
    }
}

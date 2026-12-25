//! The keyboard, the screens and the place of a window.

use windows::Win32::Foundation::{COLORREF, HANDLE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
    MonitorFromPoint, MonitorFromWindow,
};
use windows::Win32::System::StationsAndDesktops::{
    GetProcessWindowStation, GetUserObjectInformationW, UOI_FLAGS, USEROBJECTFLAGS,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, MAPVK_VK_TO_CHAR, MAPVK_VSC_TO_VK_EX,
    MapVirtualKeyExW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetWindowLongPtrW, LWA_ALPHA, SetForegroundWindow,
    SetLayeredWindowAttributes, SetWindowLongPtrW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WSF_VISIBLE,
};
use windows_core::BOOL;

/// The points of a screen that has the usual size of a text.
const USUAL: f64 = 96.0;

/// The part of a screen that windows can use, in its own points.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    /// How much larger the user wants everything there.
    pub scale: f64,
}

fn scale_of(monitor: HMONITOR) -> f64 {
    let (mut across, mut down) = (0, 0);
    // SAFETY: both numbers are ours and live until the call returns.
    let result =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &raw mut across, &raw mut down) };
    match result {
        Ok(()) if across > 0 => f64::from(across) / USUAL,
        _ => 1.0,
    }
}

fn area(monitor: HMONITOR) -> Area {
    let mut about = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is ours and says its size.
    let _ = unsafe { GetMonitorInfoW(monitor, &raw mut about) };
    let RECT {
        left,
        top,
        right,
        bottom,
    } = about.rcWork;
    Area {
        left,
        top,
        right,
        bottom,
        scale: scale_of(monitor),
    }
}

pub fn pointer() -> (i32, i32) {
    let mut point = POINT::default();
    // SAFETY: the point is ours.
    let _ = unsafe { GetCursorPos(&raw mut point) };
    (point.x, point.y)
}

/// The screen at this point, or the next one.
pub fn area_at((x, y): (i32, i32)) -> Area {
    // SAFETY: the function takes any point.
    area(unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) })
}

/// The screen that a window is on.
pub fn area_of(window: u64) -> Area {
    // SAFETY: the function takes any handle.
    area(unsafe { MonitorFromWindow(handle(window), MONITOR_DEFAULTTONEAREST) })
}

unsafe extern "system" fn note_scale(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    largest: LPARAM,
) -> BOOL {
    // SAFETY: `scale` passes a pointer to its own number, which lives until
    // the enumeration ends.
    let largest = unsafe { &mut *(largest.0 as *mut f64) };
    *largest = largest.max(scale_of(monitor));
    true.into()
}

/// The largest scale of all screens, so that a picture is sharp on each one.
pub fn scale() -> f64 {
    let mut largest = 1.0_f64;
    let to = LPARAM(&raw mut largest as isize);
    // SAFETY: see `note_scale`.
    let _ = unsafe { EnumDisplayMonitors(None, None, Some(note_scale), to) };
    largest
}

fn handle(window: u64) -> HWND {
    HWND(window as usize as *mut _)
}

/// Brings a window to the front and gives it the keyboard. The system permits
/// it to a program that the user has just used.
pub fn to_front(window: u64) {
    // SAFETY: the function takes any handle.
    let before = in_front();
    let done = unsafe { SetForegroundWindow(handle(window)) }.as_bool();
    eprintln!("  to front: {done}, before: {before}, after: {}", in_front());
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let mut last = String::new();
        while start.elapsed().as_millis() < 600 {
            let now = in_front();
            if now != last {
                eprintln!("    {} ms: {now}", start.elapsed().as_millis());
                last = now;
            }
            std::thread::sleep(std::time::Duration::from_millis(3));
        }
    });
}

pub fn in_front() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId};
    let mut name = [0; 200];
    let mut process = 0;
    let window = unsafe { GetForegroundWindow() };
    let length = unsafe { GetClassNameW(window, &mut name) };
    unsafe { GetWindowThreadProcessId(window, Some(&raw mut process)) };
    format!("{:?} {} of {process}", window.0, String::from_utf16_lossy(&name[..length as usize]))
}

/// Whether somebody can see the windows of this process. A service has a
/// desktop of its own, and so has a program that came over SSH.
pub fn has_desktop() -> bool {
    let mut about = USEROBJECTFLAGS::default();
    // SAFETY: the structure is ours and has the size that the call is told.
    // The handle belongs to the process and is not closed.
    let is_known = unsafe {
        let Ok(station) = GetProcessWindowStation() else {
            return false;
        };
        let size = size_of::<USEROBJECTFLAGS>() as u32;
        let to = Some((&raw mut about).cast());
        GetUserObjectInformationW(HANDLE(station.0), UOI_FLAGS, to, size, None)
    };
    is_known.is_ok() && about.dwFlags & WSF_VISIBLE as u32 != 0
}

/// Makes a window that nobody sees and that still can have the keyboard.
pub fn vanish(window: u64) {
    let window = handle(window);
    // SAFETY: the functions take any handle and plain numbers.
    unsafe {
        let style = GetWindowLongPtrW(window, GWL_EXSTYLE);
        let style = style | (WS_EX_LAYERED | WS_EX_TOOLWINDOW).0 as isize;
        SetWindowLongPtrW(window, GWL_EXSTYLE, style);
        let _ = SetLayeredWindowAttributes(window, COLORREF(0), 0, LWA_ALPHA);
    }
}

/// Gives a window without a title bar the round corners of Windows 11. The
/// older one has none, and refuses.
pub fn round(window: u64) {
    let corner = DWMWCP_ROUND;
    let size = size_of_val(&corner) as u32;
    // SAFETY: the value is ours, has this size and lives until the call
    // returns. The function takes any handle.
    let _ = unsafe {
        DwmSetWindowAttribute(
            handle(window),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const corner).cast(),
            size,
        )
    };
}

/// Whether a key was down when the user did what the window handles now. `key`
/// is a virtual key code.
pub fn is_down(key: u16) -> bool {
    // SAFETY: the function takes any code and touches no memory of ours.
    let state = unsafe { GetKeyState(i32::from(key)) };
    // The highest bit is the state; the lowest one is a past press.
    state < 0
}

/// Whether a key is down at this moment.
pub fn is_down_now(key: u16) -> bool {
    // SAFETY: as above.
    let state = unsafe { GetAsyncKeyState(i32::from(key)) };
    state < 0
}

/// The number that Windows has for the key at a place, in the layout that the
/// user has now. `code` is the number that the keyboard sends.
pub fn key_at(code: u16) -> Option<u32> {
    // SAFETY: the functions take any number.
    let key = unsafe {
        let layout = GetKeyboardLayout(0);
        MapVirtualKeyExW(u32::from(code), MAPVK_VSC_TO_VK_EX, Some(layout))
    };
    (key != 0).then_some(key)
}

/// What the key at a place types without another one, in the layout that the
/// user has now. `code` is the number that the keyboard sends.
pub fn typed(code: u16) -> Option<char> {
    // SAFETY: the functions take any number.
    let sign = unsafe {
        let layout = GetKeyboardLayout(0);
        let key = MapVirtualKeyExW(u32::from(code), MAPVK_VSC_TO_VK_EX, Some(layout));
        MapVirtualKeyExW(key, MAPVK_VK_TO_CHAR, Some(layout))
    };
    // The highest bit marks a key that waits for a letter, such as an accent.
    char::from_u32(sign & 0x7FFF_FFFF).filter(|sign| !sign.is_control())
}

pub fn touch() {
    use windows::Win32::UI::Input::KeyboardAndMouse::{INPUT, INPUT_MOUSE, SendInput};
    let nothing = INPUT { r#type: INPUT_MOUSE, ..Default::default() };
    let sent = unsafe { SendInput(&[nothing], size_of::<INPUT>() as i32) };
    eprintln!("  sent an empty event: {sent}");
}

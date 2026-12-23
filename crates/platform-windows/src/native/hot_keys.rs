//! Keys that work in every app. Windows sends their presses to a window that
//! nobody sees.

use std::cell::RefCell;
use std::rc::Rc;

use viareto_ui_model::Modifier;
use windows::Win32::Foundation::{
    ERROR_CLASS_ALREADY_EXISTS, ERROR_HOTKEY_ALREADY_REGISTERED, HWND, LPARAM, LRESULT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, RegisterHotKey,
    UnregisterHotKey,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, HWND_MESSAGE, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_HOTKEY, WNDCLASSW,
};
use windows_core::{Error, PCWSTR, Result, w};

type Handler = Rc<dyn Fn(i32)>;

thread_local! {
    static HANDLER: RefCell<Option<Handler>> = const { RefCell::new(None) };
}

/// The number of the last key of a program. The ones above belong to
/// libraries.
pub const LAST: i32 = 0xBFFF;

/// Keys that Windows listens for until this goes away.
#[derive(Debug)]
pub struct HotKey {
    window: HWND,
    number: i32,
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: the function takes any handle and number. The keys were
        // registered on this thread, which the handle keeps this object on.
        let _ = unsafe { UnregisterHotKey(Some(self.window), self.number) };
    }
}

unsafe extern "system" fn hear(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    if message == WM_HOTKEY {
        let handler = HANDLER.with_borrow(Clone::clone);
        if let (Some(handler), Ok(number)) = (handler, i32::try_from(wide.0)) {
            handler(number);
        }
        return LRESULT(0);
    }
    // SAFETY: the arguments are the ones that the system passed.
    unsafe { DefWindowProcW(window, message, wide, long) }
}

/// Makes the window for the presses, on the thread of the shell. It lives as
/// long as the program. The handler gets the number of the keys.
pub fn listen(handler: impl Fn(i32) + 'static) -> Result<u64> {
    HANDLER.set(Some(Rc::new(handler)));
    let class = w!("ViaretoKeys");
    // SAFETY: the texts are constants, the function has the right type, and
    // the window belongs to this thread.
    unsafe {
        let program = GetModuleHandleW(PCWSTR::null())?;
        let description = WNDCLASSW {
            lpfnWndProc: Some(hear),
            hInstance: program.into(),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&description) == 0 {
            let error = Error::from_thread();
            if error.code() != ERROR_CLASS_ALREADY_EXISTS.to_hresult() {
                return Err(error);
            }
        }
        let window = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            PCWSTR::null(),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(program.into()),
            None,
        )?;
        Ok(window.0 as usize as u64)
    }
}

fn flag(modifier: Modifier) -> HOT_KEY_MODIFIERS {
    match modifier {
        Modifier::Control => MOD_CONTROL,
        Modifier::Alt => MOD_ALT,
        Modifier::Shift => MOD_SHIFT,
        Modifier::Command => MOD_WIN,
        // The keyboard handles this key itself.
        Modifier::Fn => HOT_KEY_MODIFIERS(0),
    }
}

/// Asks for these keys. `None` when another program or Windows has them.
pub fn take(window: u64, number: i32, held: &[Modifier], key: u32) -> Result<Option<HotKey>> {
    let window = HWND(window as usize as *mut _);
    let held = held.iter().map(|held| flag(*held));
    let held = held.fold(MOD_NOREPEAT, |all, flag| all | flag);
    // SAFETY: the function takes any handle and numbers.
    match unsafe { RegisterHotKey(Some(window), number, held, key) } {
        Ok(()) => Ok(Some(HotKey { window, number })),
        Err(error) if error.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult() => Ok(None),
        Err(error) => Err(error),
    }
}

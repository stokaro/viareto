//! A message of Windows that belongs to no window of the shell. It waits for
//! the user on a thread of its own, and the windows go on.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::{HWND, LPARAM, S_OK, WPARAM};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TASKDIALOGCONFIG_0, TD_ERROR_ICON, TD_INFORMATION_ICON,
    TD_WARNING_ICON, TDE_CONTENT, TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT,
    TDM_CLICK_BUTTON, TDM_SET_ELEMENT_TEXT, TDN_CREATED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDCANCEL, IDI_APPLICATION, LoadIconW, PostMessageW,
    SWP_NOMOVE, SWP_NOSIZE, SendMessageW, SetForegroundWindow, SetWindowPos, WM_SETICON,
};
use windows_core::{BOOL, Error, HRESULT, HSTRING, PCWSTR, Result, s, w};

/// The sign next to the text.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Sign {
    None,
    Info,
    Warning,
    Error,
}

#[derive(Clone, Debug)]
pub struct Message {
    /// The name of the program, in the title bar.
    pub from: String,
    pub title: String,
    pub text: String,
    pub sign: Sign,
    pub buttons: Vec<String>,
    /// The button that Return presses.
    pub default: usize,
}

#[derive(Debug, Default)]
struct Shared {
    /// 0 until the message is on the screen.
    window: AtomicUsize,
    /// The text that came before that.
    text: Mutex<Option<HSTRING>>,
    is_over: AtomicBool,
    /// Above the windows of every other program.
    is_on_top: bool,
}

/// A message that is open, or is about to.
#[derive(Clone, Debug, Default)]
pub struct Open(Arc<Shared>);

impl Open {
    fn window(&self) -> Option<HWND> {
        let window = self.0.window.load(Ordering::SeqCst);
        (window != 0).then_some(HWND(window as *mut _))
    }

    /// Takes the message away without an answer.
    pub fn close(&self) {
        self.0.is_over.store(true, Ordering::SeqCst);
        self.click_cancel();
    }

    fn click_cancel(&self) {
        if let Some(window) = self.window() {
            let cancel = WPARAM(IDCANCEL.0 as usize);
            let click = TDM_CLICK_BUTTON.0 as u32;
            // SAFETY: the function takes any handle, and the message has
            // plain numbers.
            let _ = unsafe { PostMessageW(Some(window), click, cancel, LPARAM(0)) };
        }
    }

    pub fn set_text(&self, text: &str) {
        *self.text() = Some(HSTRING::from(text));
        self.write_text();
    }

    fn text(&self) -> std::sync::MutexGuard<'_, Option<HSTRING>> {
        let text = self.0.text.lock();
        text.unwrap_or_else(|error| error.into_inner())
    }

    fn write_text(&self) {
        let Some(window) = self.window() else { return };
        let text = self.text().take();
        if let Some(text) = text {
            let part = WPARAM(TDE_CONTENT.0 as usize);
            let set = TDM_SET_ELEMENT_TEXT.0 as u32;
            // SAFETY: the text lives until the call returns, which waits for
            // the thread of the message. That thread waits for nobody.
            unsafe {
                SendMessageW(
                    window,
                    set,
                    Some(part),
                    Some(LPARAM(text.as_ptr() as isize)),
                );
            }
        }
    }
}

/// The title bar gets the icon of the program. Without that Windows shows a
/// sign of its own there.
fn dress(window: HWND) {
    // SAFETY: the functions take any handle. The icon is in the resources of
    // the program under the number that `IDI_APPLICATION` has too, and Windows
    // keeps it as long as the program runs. A program without one, such as a
    // test, gets an error here.
    unsafe {
        let Ok(program) = GetModuleHandleW(None) else {
            return;
        };
        if let Ok(icon) = LoadIconW(Some(program.into()), IDI_APPLICATION) {
            for size in [ICON_SMALL, ICON_BIG] {
                let size = WPARAM(size as usize);
                SendMessageW(
                    window,
                    WM_SETICON,
                    Some(size),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
    }
}

unsafe extern "system" fn hear(
    window: HWND,
    message: u32,
    _: WPARAM,
    _: LPARAM,
    data: isize,
) -> HRESULT {
    if message == TDN_CREATED.0 as u32 {
        // SAFETY: `wait` passes a pointer to its own value, which lives until
        // the message is gone.
        let open = unsafe { &*(data as *const Open) };
        open.0.window.store(window.0 as usize, Ordering::SeqCst);
        open.write_text();
        dress(window);
        if open.0.is_on_top {
            let same = SWP_NOMOVE | SWP_NOSIZE;
            // SAFETY: the function takes any handle.
            let _ = unsafe { SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, same) };
        }
        // SAFETY: the function takes any handle.
        let _ = unsafe { SetForegroundWindow(window) };
        if open.0.is_over.load(Ordering::SeqCst) {
            open.click_cancel();
        }
    }
    S_OK
}

type Indirect =
    unsafe extern "system" fn(*const TASKDIALOGCONFIG, *mut i32, *mut i32, *mut BOOL) -> HRESULT;

/// The number of the first button. The smaller ones belong to Windows.
const FIRST: i32 = 100;

fn wait(message: &Message, open: &Open) -> Result<Option<usize>> {
    let (from, title) = (HSTRING::from(&message.from), HSTRING::from(&message.title));
    let text = HSTRING::from(&message.text);
    let labels: Vec<HSTRING> = message.buttons.iter().map(HSTRING::from).collect();
    let buttons: Vec<TASKDIALOG_BUTTON> = (FIRST..)
        .zip(&labels)
        .map(|(number, label)| TASKDIALOG_BUTTON {
            nButtonID: number,
            pszButtonText: PCWSTR(label.as_ptr()),
        })
        .collect();
    let sign = match message.sign {
        Sign::None => PCWSTR::null(),
        Sign::Info => TD_INFORMATION_ICON,
        Sign::Warning => TD_WARNING_ICON,
        Sign::Error => TD_ERROR_ICON,
    };
    let description = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: PCWSTR(from.as_ptr()),
        Anonymous1: TASKDIALOGCONFIG_0 { pszMainIcon: sign },
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        cButtons: buttons.len() as u32,
        pButtons: buttons.as_ptr(),
        nDefaultButton: FIRST + i32::try_from(message.default).unwrap_or_default(),
        pfCallback: Some(hear),
        lpCallbackData: std::ptr::from_ref(open) as isize,
        ..Default::default()
    };
    let mut pressed = 0;
    // The function is in the controls that the manifest of the program asks
    // for. A program without it, such as a test, must start too, so the
    // function is looked up only here.
    //
    // SAFETY: the function has this type. The description, everything that it
    // points to and the number live until the call returns.
    unsafe {
        let library = LoadLibraryW(w!("comctl32.dll"))?;
        let function = GetProcAddress(library, s!("TaskDialogIndirect"));
        let function = function.ok_or_else(Error::from_thread)?;
        let show: Indirect = std::mem::transmute(function);
        let none = std::ptr::null_mut();
        show(&raw const description, &raw mut pressed, none, none.cast()).ok()?;
    }
    let button = usize::try_from(pressed - FIRST).ok();
    Ok(button.filter(|button| *button < message.buttons.len()))
}

/// Shows the message and waits for the number of the button. The program that
/// asks has no window yet, and Windows does not let it take the keyboard, so
/// the message is above the windows of the others, such as an installer.
pub fn ask_here(message: &Message) -> Result<Option<usize>> {
    let shared = Shared {
        is_on_top: true,
        ..Default::default()
    };
    wait(message, &Open(Arc::new(shared)))
}

/// Shows the message. `answer` gets the number of the button on another
/// thread, or nothing when the user has closed the message. It is not called
/// after [`Open::close`].
pub fn ask(message: Message, answer: impl FnOnce(Result<Option<usize>>) + Send + 'static) -> Open {
    let open = Open::default();
    let shared = open.clone();
    std::thread::spawn(move || {
        let result = wait(&message, &shared);
        shared.0.window.store(0, Ordering::SeqCst);
        if !shared.0.is_over.load(Ordering::SeqCst) {
            answer(result);
        }
    });
    open
}

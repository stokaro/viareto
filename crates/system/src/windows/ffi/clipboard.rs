//! The clipboard, opened for this program alone.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, EnumClipboardFormats,
    GetClipboardData, GetClipboardFormatNameW, GetClipboardSequenceNumber, OpenClipboard,
    RemoveClipboardFormatListener, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE,
};
use windows::core::{Error, w};

/// How long to wait before another try, while a program has the clipboard.
const PAUSE: Duration = Duration::from_millis(10);

/// A number that changes with every change of the clipboard.
pub fn count() -> u32 {
    // SAFETY: the call takes nothing.
    unsafe { GetClipboardSequenceNumber() }
}

/// The number of a format with a name.
#[cfg(test)]
pub fn format(name: &str) -> u32 {
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    use windows::core::HSTRING;

    // SAFETY: the text ends with a null and lives until the call returns.
    unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) }
}

/// The name of a format. The ones of Windows have only numbers.
pub fn name(format: u32) -> Option<String> {
    let mut buffer = [0_u16; 256];
    // SAFETY: the buffer is ours, and the binding passes its length.
    let length = unsafe { GetClipboardFormatNameW(format, &mut buffer) };
    let name = buffer.get(..usize::try_from(length).ok()?)?;
    (!name.is_empty()).then(|| String::from_utf16_lossy(name))
}

/// A window that nobody sees. Without one, nothing can be written: the
/// clipboard would have no owner.
/// <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-openclipboard>
struct Owner(HWND);

impl Owner {
    fn new() -> Result<Owner, Error> {
        // SAFETY: the class belongs to the system, and nothing else is passed.
        let window = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        }?;
        Ok(Owner(window))
    }
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: this thread made the window, and it is destroyed once.
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// A window that Windows tells about each change of the clipboard. It belongs
/// to the thread that made it.
/// <https://learn.microsoft.com/en-us/windows/win32/dataxchg/using-the-clipboard#creating-a-clipboard-format-listener>
pub struct Listener {
    owner: Owner,
}

impl Listener {
    pub fn new() -> Result<Listener, Error> {
        let owner = Owner::new()?;
        // SAFETY: the window is ours, and it is taken off the list before it
        // goes away.
        unsafe { AddClipboardFormatListener(owner.0) }?;
        Ok(Listener { owner })
    }

    /// Waits for the next change, or for one since the last call.
    pub fn wait(&self) -> Result<(), Error> {
        let mut message = MSG::default();
        loop {
            // SAFETY: the window belongs to this thread, because neither can
            // be sent to another one, and the message is ours.
            let result = unsafe { GetMessageW(&raw mut message, Some(self.owner.0), 0, 0) };
            if result.0 == -1 {
                return Err(Error::from_thread());
            }
            if message.message == WM_CLIPBOARDUPDATE {
                return Ok(());
            }
            // SAFETY: the message came from the call above.
            unsafe { DispatchMessageW(&raw const message) };
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // SAFETY: the window is on the list and goes after this.
        let _ = unsafe { RemoveClipboardFormatListener(self.owner.0) };
    }
}

/// The open clipboard. No other program can use it until this goes away, on
/// the thread that opened it.
pub struct Board {
    _owner: Owner,
}

impl Drop for Board {
    fn drop(&mut self) {
        // SAFETY: this thread has it open. The window goes after this.
        let _ = unsafe { CloseClipboard() };
    }
}

impl Board {
    /// `None` when another program has it open all this time.
    pub fn open(patience: Duration) -> Result<Option<Board>, Error> {
        let owner = Owner::new()?;
        let start = Instant::now();
        loop {
            // SAFETY: the window is ours and lives as long as the result.
            if unsafe { OpenClipboard(Some(owner.0)) }.is_ok() {
                return Ok(Some(Board { _owner: owner }));
            }
            if start.elapsed() >= patience {
                return Ok(None);
            }
            std::thread::sleep(PAUSE);
        }
    }

    /// Everything that is there, in its order. The formats that Windows can
    /// make from the others come last.
    pub fn formats(&self) -> Vec<u32> {
        let mut last = 0;
        std::iter::from_fn(|| {
            // SAFETY: the clipboard is open, and the function takes any number.
            last = unsafe { EnumClipboardFormats(last) };
            (last != 0).then_some(last)
        })
        .collect()
    }

    /// The content of a format that is in plain memory. The program that has
    /// copied it may make it only now.
    pub fn read(&self, format: u32) -> Option<Vec<u8>> {
        // SAFETY: the clipboard is open. The memory belongs to it, is locked
        // while it is read, and has at least the size that the system says.
        unsafe {
            let memory = HGLOBAL(GetClipboardData(format).ok()?.0);
            let start = GlobalLock(memory).cast::<u8>();
            if start.is_null() {
                return None;
            }
            let content = std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
            let _ = GlobalUnlock(memory);
            Some(content)
        }
    }

    /// Puts this content in place of everything that is there. The memory is
    /// ready before the old content goes.
    pub fn replace(&self, formats: &[(u32, Vec<u8>)]) -> Result<(), Error> {
        let ready = formats
            .iter()
            .map(|(format, content)| Ok((*format, Memory::with(content)?)));
        let ready = ready.collect::<Result<Vec<_>, Error>>()?;
        // SAFETY: the clipboard is open and has an owner.
        unsafe { EmptyClipboard() }?;
        for (format, memory) in ready {
            // SAFETY: as above. The memory belongs to the system after this,
            // unless the call fails.
            unsafe { SetClipboardData(format, Some(HANDLE(memory.0.0))) }?;
            std::mem::forget(memory);
        }
        Ok(())
    }
}

/// Memory for the clipboard, until the clipboard has it.
struct Memory(HGLOBAL);

impl Memory {
    fn with(content: &[u8]) -> Result<Memory, Error> {
        // SAFETY: the memory is ours, is locked while it is written, and has
        // room for the content.
        unsafe {
            let memory = Memory(GlobalAlloc(GMEM_MOVEABLE, content.len().max(1))?);
            let start = GlobalLock(memory.0).cast::<u8>();
            if start.is_null() {
                return Err(Error::from_thread());
            }
            start.copy_from_nonoverlapping(content.as_ptr(), content.len());
            let _ = GlobalUnlock(memory.0);
            Ok(memory)
        }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: the memory is ours and is freed once.
        let _ = unsafe { GlobalFree(Some(self.0)) };
    }
}

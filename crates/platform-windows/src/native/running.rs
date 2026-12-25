//! The other processes of this program, which an installer has to end.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, PostMessageW, WM_CLOSE,
};
use windows_core::{PCWSTR, PWSTR, Result};

use super::tray::CLASS;

/// How long to wait before the next look for a window.
const SOON: Duration = Duration::from_millis(50);

/// A handle that is closed once.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and nobody else has it.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

struct Process {
    number: u32,
    handle: Handle,
}

impl Process {
    fn open(number: u32) -> Result<Process> {
        let rights = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        // SAFETY: the function takes any number.
        let handle = Handle(unsafe { OpenProcess(rights, false, number) }?);
        Ok(Process { number, handle })
    }

    fn program(&self) -> Result<PathBuf> {
        let mut path = [0; 1024];
        let mut length = path.len() as u32;
        // SAFETY: the buffer has this length, and the function writes how much
        // of it is the path.
        unsafe {
            QueryFullProcessImageNameW(
                self.handle.0,
                PROCESS_NAME_WIN32,
                PWSTR(path.as_mut_ptr()),
                &raw mut length,
            )?;
        }
        Ok(String::from_utf16_lossy(&path[..length as usize]).into())
    }

    fn has_ended(&self, limit: Duration) -> bool {
        // SAFETY: the handle is open and may be waited for.
        unsafe { WaitForSingleObject(self.handle.0, limit.as_millis() as u32) == WAIT_OBJECT_0 }
    }
}

fn session(number: u32) -> Option<u32> {
    let mut session = 0;
    // SAFETY: the function takes any number and writes to this stack.
    unsafe { ProcessIdToSessionId(number, &raw mut session) }.ok()?;
    Some(session)
}

/// The number of each process, and the name of its file without the folder.
fn everything() -> Result<Vec<(u32, String)>> {
    // SAFETY: the snapshot takes no pointers.
    let snapshot = Handle(unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }?);
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut all = Vec::new();
    // SAFETY: the entry is on this stack and says its size, here and below.
    let mut more = unsafe { Process32FirstW(snapshot.0, &raw mut entry) };
    while more.is_ok() {
        let name = entry.szExeFile.split(|unit| *unit == 0).next();
        let name = String::from_utf16_lossy(name.unwrap_or_default());
        all.push((entry.th32ProcessID, name));
        // SAFETY: see above.
        more = unsafe { Process32NextW(snapshot.0, &raw mut entry) };
    }
    Ok(all)
}

/// Adds the other processes of this session that run from this file, without
/// those that are there already.
fn find_others(program: &Path, others: &mut Vec<Process>) -> Result<()> {
    let this = std::process::id();
    let session_of_this = session(this);
    let file = program.file_name().unwrap_or_default();
    for (number, name) in everything()? {
        let is_known = number == this || others.iter().any(|process| process.number == number);
        if is_known || !file.eq_ignore_ascii_case(&name) || session(number) != session_of_this {
            continue;
        }
        // One that cannot be opened has ended, or belongs to another user.
        let Ok(process) = Process::open(number) else {
            continue;
        };
        let runs = process.program();
        if runs.is_ok_and(|path| path.as_os_str().eq_ignore_ascii_case(program.as_os_str())) {
            others.push(process);
        }
    }
    Ok(())
}

/// The window of each application that hears an installer, whatever file it
/// runs from, with the number of its process.
fn windows() -> Vec<(u32, HWND)> {
    let mut windows = Vec::new();
    let mut last = None;
    // SAFETY: the class is a constant, and the call takes any window.
    while let Ok(window) = unsafe { FindWindowExW(None, last, CLASS, PCWSTR::null()) } {
        let mut number = 0;
        // SAFETY: the function takes any window and writes to this stack.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut number)) };
        windows.push((number, window));
        last = Some(window);
    }
    windows
}

/// Ends the application that runs from this file, and waits for every process
/// of it. One that is still starting has no window yet, so it is asked later.
/// Another copy of Viareto, such as one that was only unpacked, goes on.
pub fn end(program: &Path, limit: Duration) -> bool {
    let start = Instant::now();
    let mut asked = Vec::new();
    // A process on its way out has no path any more, and still holds its
    // files. So one that was found stays here until it has ended.
    let mut others = Vec::new();
    loop {
        others.retain(|process: &Process| !process.has_ended(Duration::ZERO));
        if find_others(program, &mut others).is_err() {
            return false;
        }
        let Some(first) = others.first() else {
            return true;
        };
        for (number, window) in windows() {
            let is_one = others.iter().any(|process| process.number == number);
            if is_one && !asked.contains(&number) {
                // SAFETY: the function takes any window, and the message has no
                // pointers.
                let sent = unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                if sent.is_ok() {
                    asked.push(number);
                }
            }
        }
        let left = limit.saturating_sub(start.elapsed());
        if left.is_zero() {
            return false;
        }
        first.has_ended(left.min(SOON));
    }
}

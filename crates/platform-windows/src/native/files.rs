//! The panel for a file, on a thread of its own: it waits there, and the
//! windows go on.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{E_ABORT, ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOLDERID_CommonPrograms, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
    FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialog, IShellItem, KF_FLAG_DEFAULT,
    SHGetKnownFolderItem, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};
use windows_core::{Error, HSTRING, PCWSTR, Result};

/// What the panel is for.
#[derive(Clone, Debug)]
pub enum Use {
    Open,
    /// Starts where the start menu has its apps.
    App,
    /// With this name.
    Save(String),
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub title: String,
    pub accept: String,
    pub purpose: Use,
    /// The name of a kind of files, and the endings without the dot.
    pub kinds: Vec<(String, Vec<String>)>,
}

/// Ends a panel that nobody needs any more.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn now(&self) {
        self.0.store(true, Ordering::Release);
    }
}

thread_local! {
    /// The panel of this thread.
    static OPEN: RefCell<Option<(IFileDialog, Stop)>> = const { RefCell::new(None) };
}

/// How often the panel looks whether it has to end, in milliseconds.
const LOOK: u32 = 100;

unsafe extern "system" fn look(_: HWND, _: u32, _: usize, _: u32) {
    let panel = OPEN.with_borrow(|open| {
        let (panel, stop) = open.as_ref()?;
        stop.0.load(Ordering::Acquire).then(|| panel.clone())
    });
    if let Some(panel) = panel {
        // SAFETY: the timer runs on the thread of the panel, while the panel
        // is open.
        let _ = unsafe { panel.Close(E_ABORT) };
    }
}

fn wait(panel: &Panel, owner: u64, stop: Stop) -> Result<Option<PathBuf>> {
    let title = HSTRING::from(&panel.title);
    let accept = HSTRING::from(&panel.accept);
    let kinds: Vec<(HSTRING, HSTRING)> = panel
        .kinds
        .iter()
        .map(|(label, endings)| {
            let endings: Vec<String> = endings.iter().map(|ending| format!("*.{ending}")).collect();
            (HSTRING::from(label), HSTRING::from(endings.join(";")))
        })
        .collect();
    let filters: Vec<COMDLG_FILTERSPEC> = kinds
        .iter()
        .map(|(label, endings)| COMDLG_FILTERSPEC {
            pszName: PCWSTR(label.as_ptr()),
            pszSpec: PCWSTR(endings.as_ptr()),
        })
        .collect();
    let class = match panel.purpose {
        Use::Save(_) => &FileSaveDialog,
        Use::Open | Use::App => &FileOpenDialog,
    };
    // SAFETY: this thread has COM, see `ask`. The texts live until the
    // function returns, and the panel does not outlive it. The path is given
    // back once, after it was copied.
    unsafe {
        let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        let mut options =
            dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_NOCHANGEDIR | FOS_PATHMUSTEXIST;
        if !matches!(panel.purpose, Use::Save(_)) {
            options |= FOS_FILEMUSTEXIST;
        }
        dialog.SetOptions(options)?;
        dialog.SetTitle(&title)?;
        dialog.SetOkButtonLabel(&accept)?;
        if !filters.is_empty() {
            dialog.SetFileTypes(&filters)?;
        }
        match &panel.purpose {
            Use::Save(name) => {
                dialog.SetFileName(&HSTRING::from(name))?;
                let ending = panel.kinds.first().and_then(|(_, endings)| endings.first());
                if let Some(ending) = ending {
                    dialog.SetDefaultExtension(&HSTRING::from(ending))?;
                }
            }
            Use::App => {
                // Another folder is no reason to show no panel.
                let programs: Result<IShellItem> =
                    SHGetKnownFolderItem(&FOLDERID_CommonPrograms, KF_FLAG_DEFAULT, None);
                if let Ok(programs) = programs {
                    let _ = dialog.SetFolder(&programs);
                }
            }
            Use::Open => {}
        }
        OPEN.set(Some((dialog.clone(), stop)));
        let timer = SetTimer(None, 0, LOOK, Some(look));
        let shown = dialog.Show(Some(HWND(owner as usize as *mut _)));
        let _ = KillTimer(None, timer);
        OPEN.set(None);
        match shown {
            Ok(()) => {}
            Err(error) if is_canceled(&error) => return Ok(None),
            Err(error) => return Err(error),
        }
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = PathBuf::from(HSTRING::from_wide(name.as_wide()).to_os_string());
        CoTaskMemFree(Some(name.0.cast()));
        Ok(Some(path))
    }
}

fn is_canceled(error: &Error) -> bool {
    [E_ABORT, ERROR_CANCELLED.to_hresult()].contains(&error.code())
}

/// Shows the panel over the window `owner`. `answer` gets the file on another
/// thread, or nothing when the user wants none.
pub fn ask(
    panel: Panel,
    owner: u64,
    stop: Stop,
    answer: impl FnOnce(Result<Option<PathBuf>>) + Send + 'static,
) {
    std::thread::spawn(move || {
        // SAFETY: the thread is new, and gives COM back after the last use.
        let started = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok();
        let result = started.and_then(|()| {
            let result = wait(&panel, owner, stop);
            // SAFETY: see above.
            unsafe { CoUninitialize() };
            result
        });
        answer(result);
    });
}

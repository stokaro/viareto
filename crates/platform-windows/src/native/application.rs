//! Starts WinUI without XAML files and without .NET, and leads from other
//! threads to the one of the windows.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};

use windows::Win32::Foundation::{ERROR_REQUIRES_INTERACTIVE_WINDOWSTATION, REGDB_E_CLASSNOTREG};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows_core::{Array, Error, HSTRING, Ref, Result, implement_decl};

use super::local::Local;
use super::win32;
use super::winui::*;

type Work = Box<dyn FnOnce() + Send>;
type Launch = Box<dyn FnOnce() -> Result<()>>;

/// The way to the thread of the windows.
enum Way {
    /// It does not run yet, and this waits for it.
    Waiting(Vec<Work>),
    Open(DispatcherQueue),
    Closed,
}

static WAY: Mutex<Way> = Mutex::new(Way::Waiting(Vec::new()));

thread_local! {
    static LAUNCH: RefCell<Option<Launch>> = RefCell::default();
}

/// Runs the closure on the thread of the windows, one after the other.
pub fn post(work: Work) {
    let mut way = WAY.lock().unwrap_or_else(|error| error.into_inner());
    match &mut *way {
        Way::Waiting(works) => works.push(work),
        Way::Open(queue) => enqueue(queue, work),
        Way::Closed => {}
    }
}

fn enqueue(queue: &DispatcherQueue, work: Work) {
    // WinUI calls it once, and does not promise that in the type.
    let work = Mutex::new(Some(work));
    let handler = DispatcherQueueHandler::new(move || {
        let work = work
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .take();
        if let Some(work) = work {
            work();
        }
        Ok(())
    });
    // It refuses when the program ends, and then nobody needs the work.
    let _ = queue.TryEnqueue(&handler);
}

fn open(queue: DispatcherQueue) {
    let mut way = WAY.lock().unwrap_or_else(|error| error.into_inner());
    if let Way::Waiting(works) = std::mem::replace(&mut *way, Way::Closed) {
        for work in works {
            enqueue(&queue, work);
        }
        *way = Way::Open(queue);
    }
}

/// Ends the program's windows. [`run`] returns after it.
pub fn exit() {
    *WAY.lock().unwrap_or_else(|error| error.into_inner()) = Way::Closed;
    if let Ok(application) = Application::Current() {
        let _ = application.Exit();
    }
}

implement_decl! {
    #[compose]
    impl Overrides as Overrides_Impl: [IApplicationOverrides, IXamlMetadataProvider]
}

/// What an application on WinUI has to say itself: what to do at the start,
/// and where the types of its XAML are.
struct Overrides {
    provider: OnceLock<XamlControlsXamlMetaDataProvider>,
}

impl Overrides {
    fn provider(&self) -> Result<XamlControlsXamlMetaDataProvider> {
        if let Some(provider) = self.provider.get() {
            return Ok(provider.clone());
        }
        let provider = XamlControlsXamlMetaDataProvider::new()?;
        Ok(self.provider.get_or_init(|| provider).clone())
    }
}

impl IApplicationOverrides_Impl for Overrides_Impl {
    fn OnLaunched(&self, _: Ref<LaunchActivatedEventArgs>) -> Result<()> {
        let application = Application::Current()?;
        let styles = application.Resources()?.MergedDictionaries()?;
        styles.Append(&XamlControlsResources::new()?)?;
        // The program goes on without a window.
        application.SetDispatcherShutdownMode(DispatcherShutdownMode::OnExplicitShutdown)?;
        open(DispatcherQueue::GetForCurrentThread()?);
        match LAUNCH.take() {
            Some(launch) => launch(),
            None => Ok(()),
        }
    }
}

impl IXamlMetadataProvider_Impl for Overrides_Impl {
    fn GetXamlType(&self, name: &TypeName) -> Result<IXamlType> {
        self.provider()?.GetXamlType(name)
    }

    fn GetXamlTypeByFullName(&self, name: &HSTRING) -> Result<IXamlType> {
        self.provider()?.GetXamlTypeByFullName(name)
    }

    fn GetXmlnsDefinitions(&self) -> Result<Array<XmlnsDefinition>> {
        self.provider()?.GetXmlnsDefinitions()
    }
}

/// Runs WinUI on this thread until [`exit`]. `launch` is called once it can
/// draw.
pub fn run(launch: impl FnOnce() -> Result<()> + 'static) -> Result<()> {
    // SAFETY: the call has no conditions. The thread keeps COM until it ends,
    // because the objects of WinUI live as long.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
    LAUNCH.set(Some(Box::new(launch)));
    let kept = Local::new(RefCell::new(None));
    let result = Application::Start(&ApplicationInitializationCallback::new(move |_| {
        let provider = OnceLock::new();
        let application = Application::compose(Overrides { provider })?;
        if let Some(kept) = kept.get() {
            kept.replace(Some(application));
        }
        Ok(())
    }));
    *WAY.lock().unwrap_or_else(|error| error.into_inner()) = Way::Closed;
    result
}

/// Gives the thread of a test COM, which drawing needs.
#[cfg(test)]
pub fn prepare_thread() -> Result<()> {
    // SAFETY: as in `run`.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()
}

/// Looks whether WinUI can start on this thread.
pub fn look() -> Result<()> {
    if !win32::has_desktop() {
        return Err(Error::from_hresult(
            ERROR_REQUIRES_INTERACTIVE_WINDOWSTATION.to_hresult(),
        ));
    }
    // SAFETY: as in `run`.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
    // There is no queue yet, which is no error. Without its files, WinUI
    // cannot even look for one.
    match DispatcherQueue::GetForCurrentThread() {
        Err(error) if error.code().is_err() => Err(error),
        _ => Ok(()),
    }
}

/// What went wrong, for the user.
pub fn explain(error: &Error) -> String {
    if error.code() == REGDB_E_CLASSNOTREG {
        "the files of WinUI are not beside the program".to_owned()
    } else {
        error.message()
    }
}

//! The dialog of Windows to share something.

use std::cell::RefCell;

use windows::ApplicationModel::DataTransfer::{DataRequestedEventArgs, DataTransferManager};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Shell::IDataTransferManagerInterop;
use windows_core::{HSTRING, Result, factory};

/// What the dialog asks for, once it is open.
#[derive(Clone, Default)]
struct Offer {
    title: String,
    links: Vec<String>,
}

thread_local! {
    static OFFER: RefCell<Offer> = RefCell::default();
    /// The window that has a handler already.
    static WINDOW: RefCell<Option<u64>> = const { RefCell::new(None) };
}

fn give(event: &DataRequestedEventArgs) -> Result<()> {
    let offer = OFFER.with_borrow(Clone::clone);
    let data = event.Request()?.Data()?;
    data.Properties()?.SetTitle(&HSTRING::from(&offer.title))?;
    data.SetText(&HSTRING::from(offer.links.join("\n")))?;
    if let [link] = &offer.links[..]
        && let Ok(link) = Uri::CreateUri(&HSTRING::from(link))
    {
        data.SetWebLink(&link)?;
    }
    Ok(())
}

/// Opens the dialog over a window.
pub fn ask(window: u64, title: &str, links: &[String]) -> Result<()> {
    OFFER.set(Offer {
        title: title.to_owned(),
        links: links.to_vec(),
    });
    let handle = HWND(window as usize as *mut _);
    let interop = factory::<DataTransferManager, IDataTransferManagerInterop>()?;
    if WINDOW.with_borrow(|known| *known != Some(window)) {
        // SAFETY: the system says so when the handle is not a window.
        let manager: DataTransferManager = unsafe { interop.GetForWindow(handle) }?;
        manager.DataRequested(&TypedEventHandler::new(
            |_, event: windows_core::Ref<DataRequestedEventArgs>| give(event.ok()?),
        ))?;
        WINDOW.set(Some(window));
    }
    // SAFETY: as above.
    unsafe { interop.ShowShareUIForWindow(handle) }
}

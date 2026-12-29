//! Receiving links through the share dialog of Windows. Only a packaged
//! application has the activation. It can be read once, before WinUI starts.
//! <https://learn.microsoft.com/en-us/windows/apps/develop/windows-integration/integrate-sharesheet-receive>

use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use windows::ApplicationModel::Activation::{ActivationKind, ShareTargetActivatedEventArgs};
use windows::ApplicationModel::AppInstance;
use windows::ApplicationModel::DataTransfer::{DataPackageView, StandardDataFormats};
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows_core::{HSTRING, Interface as _, Result};

/// Only the MSIX registers a share target. The MSI and the archive have no
/// package identity. No activation argument is consumed by this check.
pub fn has_share_target() -> bool {
    let mut length = 0;
    // SAFETY: length is writable. With no buffer, the function only asks
    // for space when there is a package name to return.
    unsafe { GetCurrentPackageFullName(&mut length, None) == ERROR_INSUFFICIENT_BUFFER }
}

/// Accept at most one representation of the share. A browser often supplies
/// a title or a second copy of the address in the text alongside a web link.
fn read(view: &DataPackageView) -> Result<Option<String>> {
    let value = if view.Contains(&StandardDataFormats::WebLink()?)? {
        view.GetWebLinkAsync()?.join()?.RawUri()?
    } else if view.Contains(&StandardDataFormats::Uri()?)? {
        view.GetUriAsync()?.join()?.RawUri()?
    } else if view.Contains(&StandardDataFormats::Text()?)? {
        view.GetTextAsync()?.join()?
    } else {
        return Ok(None);
    };
    Ok(String::from_utf16(&value).ok())
}

/// The producer can supply the data later. Wait on a background apartment
/// with a limit, before starting the application or handing it the links.
fn receive(view: DataPackageView) -> Option<String> {
    let (writer, reader) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let result = read(&view);
        let _ = writer.send(result);
    });
    reader.recv_timeout(Duration::from_secs(10)).ok()?.ok()?
}

/// `None` is an ordinary launch. For a share, the desktop entry point
/// validates the text and takes ownership of the batch in `accept`. A failure
/// to notify the sender after that point must never lose or repeat the batch.
pub fn receive_share<T>(
    problem: &str,
    accept: impl FnOnce(&str) -> std::result::Result<T, String>,
) -> Option<std::result::Result<T, String>> {
    if !has_share_target() {
        return None;
    }
    // Keep an implicit MTA for asynchronous reads. WinUI is still free to
    // initialize this thread as an STA when the application starts.
    windows_core::init_mta().ok()?;
    // The platform returns null when there are no activation arguments.
    let arguments = AppInstance::GetActivatedEventArgs().ok()?;
    if arguments.Kind().ok()? != ActivationKind::ShareTarget {
        return None;
    }
    let Ok(operation) = arguments
        .cast::<ShareTargetActivatedEventArgs>()
        .and_then(|event| event.ShareOperation())
    else {
        return Some(Err(problem.to_owned()));
    };
    let _ = operation.ReportStarted();
    let result = match operation.Data().ok().and_then(receive) {
        Some(text) => {
            let _ = operation.ReportDataRetrieved();
            accept(&text)
        }
        None => Err(problem.to_owned()),
    };
    match &result {
        Ok(_) => {
            let _ = operation.ReportCompleted();
        }
        Err(why) => {
            let _ = operation.ReportError(&HSTRING::from(why));
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::ApplicationModel::DataTransfer::DataPackage;
    use windows::Foundation::Uri;

    fn package() -> DataPackage {
        windows_core::init_mta().unwrap();
        DataPackage::new().unwrap()
    }

    #[test]
    fn one_share_uses_one_representation() {
        let data = package();
        let link = "https://one.example/%20?a=1&b=2";
        let uri = Uri::CreateUri(&HSTRING::from(link)).unwrap();
        data.SetWebLink(&uri).unwrap();
        data.SetText(&HSTRING::from("Title and https://other.example/"))
            .unwrap();
        assert_eq!(receive(data.GetView().unwrap()).as_deref(), Some(link));
    }

    #[test]
    fn uri_and_text_also_arrive() {
        let data = package();
        let link = "https://old.example/path";
        data.SetUri(&Uri::CreateUri(&HSTRING::from(link)).unwrap())
            .unwrap();
        assert_eq!(receive(data.GetView().unwrap()).as_deref(), Some(link));

        let data = package();
        let lines = "https://one.example/\r\nhttps://two.example/тест";
        data.SetText(&HSTRING::from(lines)).unwrap();
        assert_eq!(receive(data.GetView().unwrap()).as_deref(), Some(lines));
        assert_eq!(receive(package().GetView().unwrap()), None);
    }

    #[test]
    fn a_standalone_program_does_not_consume_an_activation() {
        assert!(!has_share_target());
        let received = receive_share("read failed", |_| Ok(()));
        assert!(received.is_none());
    }
}

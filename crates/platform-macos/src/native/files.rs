//! The system's panels for a file, and for an app.

use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message as _};
use objc2_app_kit::{NSModalResponse, NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{NSArray, NSURL};
use objc2_uniform_type_identifiers::{UTType, UTTypeApplicationBundle};
use viareto_ui_model::{FileDialog, FileUse, SelectedPath};

use super::text;

/// Where the panel for an app starts.
const APPS: &str = "/Applications";

pub fn describe(wanted: &FileDialog, mtm: MainThreadMarker) -> Retained<NSSavePanel> {
    let panel = match &wanted.purpose {
        FileUse::Open => open(mtm).into_super(),
        FileUse::App => {
            let panel = open(mtm);
            panel.setDirectoryURL(Some(&NSURL::fileURLWithPath(&text(APPS))));
            panel.into_super()
        }
        FileUse::Folder { start } => {
            let panel = open(mtm);
            panel.setCanChooseFiles(false);
            panel.setCanChooseDirectories(true);
            panel.setCanCreateDirectories(start.is_none());
            if let Some(start) = start {
                // It can be in the Library, which the panel does not list.
                let start =
                    NSURL::fileURLWithPath_isDirectory(&text(&start.to_string_lossy()), true);
                panel.setDirectoryURL(Some(&start));
            }
            // AppKit only accepts the initial directory before presentation.
            #[cfg(feature = "probe")]
            if let Some(start) = super::with(|state| state.next_folder.take()) {
                panel.setDirectoryURL(Some(&start));
            }
            panel.into_super()
        }
        FileUse::Save { name } => {
            let panel = NSSavePanel::savePanel(mtm);
            panel.setNameFieldStringValue(&text(name));
            panel.setCanCreateDirectories(true);
            panel
        }
    };
    // A sheet shows no title.
    panel.setMessage(Some(&text(&wanted.title)));
    panel.setPrompt(Some(&text(&wanted.accept)));
    let mut types: Vec<Retained<UTType>> = wanted
        .kinds
        .iter()
        .flat_map(|kind| &kind.extensions)
        .filter_map(|extension| UTType::typeWithFilenameExtension(&text(extension)))
        .collect();
    if wanted.purpose == FileUse::App {
        // SAFETY: a constant of the system.
        types.push(unsafe { UTTypeApplicationBundle }.retain());
    }
    panel.setAllowedContentTypes(&NSArray::from_retained_slice(&types));
    panel
}

fn open(mtm: MainThreadMarker) -> Retained<NSOpenPanel> {
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel
}

/// A successful panel response has already started access to this URL.
/// A saved bookmark on a later launch has its own, separate lifetime.
#[cfg(feature = "mac-app-sandbox")]
struct PanelAccess(Retained<NSURL>);

#[cfg(feature = "mac-app-sandbox")]
impl Drop for PanelAccess {
    fn drop(&mut self) {
        // SAFETY: this is the original URL returned by the sandbox panel.
        // The last owner of the selection balances its implicit grant once.
        unsafe { self.0.stopAccessingSecurityScopedResource() };
    }
}

/// The file that the user chose, if the panel was not canceled.
pub fn chosen(panel: &NSSavePanel, answer: NSModalResponse) -> Option<SelectedPath> {
    if answer != NSModalResponseOK {
        return None;
    }
    let url = panel.URL()?;
    #[cfg(feature = "mac-app-sandbox")]
    let access = PanelAccess(url.clone());
    let path = PathBuf::from(url.path()?.to_string());
    #[cfg(feature = "mac-app-sandbox")]
    return Some(SelectedPath::holding(path, access));
    #[cfg(not(feature = "mac-app-sandbox"))]
    Some(path.into())
}

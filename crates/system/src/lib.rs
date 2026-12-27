//! The operating system services Viareto needs without a window.
//!
//! Finding installed browsers and their profiles, starting a browser with a
//! link, registering as the default browser, starting at login, naming the app
//! a click came from, reading the clipboard, storing settings and reading a file that the user names
//! all go through this crate. The command-line program uses it too, so it never depends on a
//! toolkit or a display server.
//!
//! Each platform gets a private module here. Code that only a platform's
//! window needs belongs in that platform's shell crate instead.

mod automation;
pub mod containers;
#[cfg(any(test, target_os = "linux"))]
mod desktop;
mod files;
#[cfg(any(test, windows, target_os = "linux"))]
mod forms;
mod found;
mod fronts;
pub mod handover;
pub mod hosts;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(test, target_os = "linux"))]
mod mimeapps;
mod network;
mod profiles;
#[cfg(any(test, windows))]
mod programs;
#[cfg(any(test, windows))]
mod registered;
mod role;
pub mod store;
mod surroundings;
#[cfg(any(test, windows, target_os = "macos"))]
mod web_app;
#[cfg(windows)]
mod windows;
mod workspaces;
mod zone;

use viareto_core::feature::Platform;
#[cfg(not(target_os = "linux"))]
use viareto_core::ports::{DesktopKeys, KeyNews, PortError};

#[cfg(target_os = "linux")]
pub use linux::{
    LoginItem, Registrar, Shared, System, activation_token, copies, desktop_assigns_keys,
    desktop_keys, end_watch, only_display, role_changes, start_resident, watch_front,
};
#[cfg(target_os = "macos")]
pub use macos::{LoginItem, Registrar, System, came_forward, copies, role_changes, watch_front};
#[cfg(windows)]
pub use windows::{
    LoginItem, Registrar, System, copies, role_changes, watch_focus_sessions, watch_front,
};

pub use files::Disk;
pub use hosts::Hosts;
pub use network::Web;
pub use role::RoleChanges;
pub use surroundings::Surroundings;

#[cfg(not(target_os = "macos"))]
impl System {
    /// The app that has started this program.
    pub fn parent_app(&self) -> viareto_core::request::Source {
        use viareto_core::ports::SourceApps as _;
        self.source(None)
    }
}

/// The clipboard for a program that ends when its links are open.
///
/// A Linux desktop keeps no copy: the program that has made it hands it out,
/// and with the program the copy is gone.
pub struct BriefClipboard;

impl viareto_core::ports::Clipboard for BriefClipboard {
    fn text(&self) -> Result<Option<String>, PortError> {
        viareto_core::ports::Clipboard::text(&System::default())
    }

    fn set_text(&self, text: &str) -> Result<(), PortError> {
        if cfg!(target_os = "linux") {
            return Err(PortError::new(
                "the copy would be gone at once, because Viareto does not run",
            ));
        }
        viareto_core::ports::Clipboard::set_text(&System::default(), text)
    }

    fn shows_copies(&self) -> viareto_core::ports::Availability<()> {
        viareto_core::ports::Clipboard::shows_copies(&System::default())
    }
}

/// Tells whether a focus session is on, now and whenever that changes. Only
/// Windows has them.
#[cfg(not(windows))]
pub fn watch_focus_sessions(_: impl Fn(bool) + Send + 'static) {}

/// The right to bring a window to the front that came with the click. Only a
/// Linux desktop hands it over with the start of the program.
#[cfg(not(target_os = "linux"))]
pub fn activation_token() -> Option<String> {
    None
}

/// Whether the desktop assigns the keys that work in every app, and no program
/// can take them. Only Wayland is like that.
#[cfg(not(target_os = "linux"))]
pub const fn desktop_assigns_keys() -> bool {
    false
}

/// Leaves nothing of [`watch_front`] in the system. Only a Linux desktop runs
/// something for it.
#[cfg(not(target_os = "linux"))]
pub const fn end_watch() {}

/// The way to such a desktop.
#[cfg(not(target_os = "linux"))]
pub fn desktop_keys(
    _: impl Fn(KeyNews) + Send + 'static,
) -> Result<Box<dyn DesktopKeys>, PortError> {
    Err(PortError::new("a program takes the keys itself here"))
}

/// The platform this build runs on, or `None` on a system Viareto has no
/// desktop support for.
pub const fn host() -> Option<Platform> {
    if cfg!(target_os = "macos") {
        Some(Platform::Macos)
    } else if cfg!(target_os = "windows") {
        Some(Platform::Windows)
    } else if cfg!(target_os = "linux") {
        Some(Platform::Linux)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_matches_the_compile_target() {
        let expected = match std::env::consts::OS {
            "macos" => Some(Platform::Macos),
            "windows" => Some(Platform::Windows),
            "linux" => Some(Platform::Linux),
            _ => None,
        };
        assert_eq!(host(), expected);
    }
}

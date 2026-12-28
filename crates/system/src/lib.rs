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
mod brief;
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
#[cfg(any(test, target_os = "macos"))]
mod patience;
mod policies;
mod profiles;
#[cfg(any(test, windows))]
mod programs;
#[cfg(any(test, windows))]
mod registered;
mod role;
#[cfg(any(test, target_os = "macos"))]
mod safari;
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
    desktop_keys, end_watch, languages, linux_program, only_display, role_changes,
    start_linux_shell, start_resident, watch_front,
};
#[cfg(target_os = "macos")]
pub use macos::{
    LoginItem, Registrar, System, came_forward, copies, languages, role_changes, watch_front,
};
#[cfg(windows)]
pub use windows::{
    LoginItem, Registrar, System, copies, languages, role_changes, watch_focus_sessions,
    watch_front,
};

#[cfg(target_os = "linux")]
use linux::policies as platform_policies;
#[cfg(target_os = "macos")]
use macos::policies as platform_policies;
#[cfg(windows)]
use windows::policies as platform_policies;

pub use brief::BriefClipboard;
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
    Err(PortError::new(viareto_core::say!("system-keys-here")))
}

/// The regional number format of this desktop, independent of the language
/// of the application.
pub struct RegionalNumbers;

impl viareto_core::ports::Numbers for RegionalNumbers {
    fn integer(&self, value: u64) -> Option<String> {
        #[cfg(target_os = "linux")]
        use linux::integer;
        #[cfg(target_os = "macos")]
        use macos::integer;
        #[cfg(windows)]
        use windows::integer;

        integer(value)
    }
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

/// Adds a name to an error. The system's own words are a value.
fn explain(name: impl std::fmt::Display, error: impl std::fmt::Display) -> String {
    viareto_core::say!(
        "system-detail",
        name = name.to_string(),
        error = error.to_string()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_system_error_stays_as_it_came() {
        let error = "Přístup odepřen: { $name }\nошибка 5";
        let name = "A { $error }";
        assert_eq!(explain(name, error), format!("{name}: {error}"));
    }

    #[test]
    fn a_regional_count_has_all_its_digits_and_no_decimal_places() {
        use viareto_core::ports::Numbers as _;

        for value in [0_u64, 1, 1021, 123_456_789] {
            let digits = RegionalNumbers.integer(value).expect("a decimal format");
            assert_eq!(
                digits.chars().filter(|ch| ch.is_numeric()).count(),
                value.to_string().len(),
                "{digits}"
            );
        }
    }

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

//! The operating system services Viareto needs without a window.
//!
//! Finding installed browsers and their profiles, starting a browser with a
//! link, registering as the default browser, naming the app a click came
//! from, reading the clipboard and storing settings all go through this
//! crate. The command-line program uses it too, so it never depends on a
//! toolkit or a display server.
//!
//! Each platform gets a private module here. Code that only a platform's
//! window needs belongs in that platform's shell crate instead.

use viareto_core::feature::Platform;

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

//! The extension for the share menu.
//!
//! macOS runs it as a program of its own inside `Viareto.app`, in a sandbox.
//! It gets the links and hands them to the application as a `viareto:`
//! command. It decides nothing.

use std::ffi::c_int;

/// The bundle of the extension inside `Viareto.app`.
pub const BUNDLE: &str = "Contents/PlugIns/ViaretoShare.appex";

/// Runs the extension until macOS ends it.
pub fn run() -> c_int {
    crate::native::share::run()
}

/// The command for the application. `docs/url-scheme.md` describes it.
pub(crate) fn command(links: &[String]) -> String {
    let mut command = "viareto:open?".to_owned();
    for link in links {
        command.push_str("url=");
        for byte in link.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                command.push(char::from(byte));
            } else {
                command.push_str(&format!("%{byte:02X}"));
            }
        }
        command.push('&');
    }
    command.push_str("from=share");
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_keeps_every_link_whole() {
        // The tests of crates/core/src/scheme.rs read the same text.
        let links = [
            "https://example.com/?a=1&b=+#part",
            "https://b.example/%C3%BC",
        ];
        assert_eq!(
            command(&links.map(str::to_owned)),
            "viareto:open?url=https%3A%2F%2Fexample.com%2F%3Fa%3D1%26b%3D%2B%23part\
             &url=https%3A%2F%2Fb.example%2F%25C3%25BC&from=share"
        );
    }
}

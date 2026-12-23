//! The clipboard: reading a text and replacing it.
//!
//! On Linux no system keeps what was copied. The program that copied it hands
//! it out for every paste, so a text of Viareto is there as long as Viareto
//! runs, or until a clipboard manager has taken it over.

use std::io::Read;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use viareto_core::ports::{Clipboard, PortError};
use wl_clipboard_rs::{copy, paste};

use super::System;

mod x11;

/// How long the program that has the content may take to hand it out.
const PATIENCE: Duration = Duration::from_secs(2);

const NO_ANSWER: &str = "the program with the content does not answer";

/// Longer texts are read up to here. No link is behind it.
const MOST_TEXT: u64 = 4 * 1024 * 1024;

impl Clipboard for System {
    fn text(&self) -> Result<Option<String>, PortError> {
        if is_wayland() {
            match on_wayland() {
                Ok(Some(content)) => return read(content),
                Ok(None) => return Ok(None),
                // The desktop does not let a program without a window ask.
                Err(paste::Error::MissingProtocol { .. }) if has_x11() => {}
                Err(error) => return Err(failed(&error)),
            }
        }
        x11::text().map_err(|error| failed(&*error))
    }

    fn set_text(&self, text: &str) -> Result<(), PortError> {
        if is_wayland() {
            let content = copy::Source::Bytes(text.as_bytes().into());
            match copy::Options::new().copy(content, copy::MimeType::Text) {
                Ok(()) => return Ok(()),
                Err(copy::Error::MissingProtocol { .. }) if has_x11() => {}
                Err(error) => return Err(failed(&error)),
            }
        }
        x11::set_text(text).map_err(|error| failed(&*error))
    }
}

fn failed(error: &dyn std::fmt::Display) -> PortError {
    PortError::new(format!("the clipboard cannot be used: {error}"))
}

fn is_set(variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|value| !value.is_empty())
}

fn is_wayland() -> bool {
    is_set("WAYLAND_DISPLAY")
}

fn has_x11() -> bool {
    is_set("DISPLAY")
}

/// `None` when there is nothing, or no text.
fn on_wayland() -> Result<Option<impl Read + Send + 'static>, paste::Error> {
    let found = paste::get_contents(
        paste::ClipboardType::Regular,
        paste::Seat::Unspecified,
        paste::MimeType::Text,
    );
    match found {
        Ok((content, _)) => Ok(Some(content)),
        Err(paste::Error::ClipboardEmpty | paste::Error::NoSeats | paste::Error::NoMimeType) => {
            Ok(None)
        }
        Err(error) => Err(error),
    }
}

/// Reads what the other program writes into a pipe. It may hang.
fn read(content: impl Read + Send + 'static) -> Result<Option<String>, PortError> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        let result = content.take(MOST_TEXT).read_to_end(&mut text);
        let _ = sender.send(result.map(|_| text));
    });
    match receiver.recv_timeout(PATIENCE) {
        Ok(text) => text.map(as_text).map_err(|error| failed(&error)),
        Err(_) => Err(failed(&NO_ANSWER)),
    }
}

fn as_text(content: Vec<u8>) -> Option<String> {
    let text = String::from_utf8(content)
        .unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned());
    Some(text).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::process::{Command, Stdio};

    use super::*;

    /// Another program that copies its input, or prints what is copied.
    fn other(copies: bool, kind: Option<&str>) -> Command {
        let words: &[&str] = match (is_wayland(), copies) {
            (true, true) => &["wl-copy"],
            (true, false) => &["wl-paste", "--no-newline"],
            (false, true) => &["xclip", "-selection", "clipboard", "-i"],
            (false, false) => &["xclip", "-selection", "clipboard", "-o"],
        };
        let mut command = Command::new(words[0]);
        command.args(&words[1..]);
        if let Some(kind) = kind {
            command.args([if is_wayland() { "--type" } else { "-t" }, kind]);
        }
        command
    }

    fn copy(content: &[u8], kind: Option<&str>) {
        let mut program = other(true, kind).stdin(Stdio::piped()).spawn().unwrap();
        program.stdin.take().unwrap().write_all(content).unwrap();
        assert!(program.wait().unwrap().success());
    }

    /// This one overwrites the clipboard, so it runs only where nobody works.
    #[test]
    fn a_text_goes_to_other_programs_and_comes_back() {
        if std::env::var_os("VIARETO_TEST_CLIPBOARD").is_none() {
            return;
        }
        let system = System::default();
        let link = "https://a.example/?q=příklad";
        system.set_text(link).unwrap();
        assert_eq!(system.text().unwrap().as_deref(), Some(link));
        // The next text takes the place of the one before.
        system.set_text("two\nlines").unwrap();
        assert_eq!(system.text().unwrap().as_deref(), Some("two\nlines"));
        let output = other(false, None).output().unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "two\nlines");

        // The second one is too long for one answer.
        for text in [link.to_owned(), "x".repeat(1 << 20)] {
            copy(text.as_bytes(), None);
            assert!(system.text().unwrap() == Some(text));
        }
        copy(b"\x89PNG", Some("image/png"));
        assert_eq!(system.text().unwrap(), None);
    }
}

//! The clipboard: reading a text and replacing it.
//!
//! On Linux no system keeps what was copied. The program that copied it hands
//! it out for every paste, so a text of Viareto is there as long as Viareto
//! runs, or until a clipboard manager has taken it over.

use std::io::Read;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;

use viareto_core::ports::{Availability, Clipboard, PortError};
use wl_clipboard_rs::{copy, paste};

use super::System;

mod copies;
mod x11;

pub use copies::copies;

/// How long the program that has the content may take to hand it out.
const PATIENCE: Duration = Duration::from_secs(2);

const NO_ANSWER: &str = "the program with the content does not answer";

/// Longer texts are read up to here. No link is behind it.
const MOST_TEXT: u64 = 4 * 1024 * 1024;

impl Clipboard for System {
    fn text(&self) -> Result<Option<String>, PortError> {
        if is_wayland() {
            match on_wayland(paste::MimeType::Text) {
                Ok(Some(content)) => return read_all(content).map(as_text),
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

    fn shows_copies(&self) -> Availability<()> {
        if copies::is_shown() {
            Availability::Available(())
        } else {
            Availability::unavailable("the desktop shows a copy only to the window in front")
        }
    }
}

fn failed(error: &dyn std::fmt::Display) -> PortError {
    PortError::new(format!("the clipboard cannot be used: {error}"))
}

fn is_set(variable: &str) -> bool {
    std::env::var_os(variable).is_some_and(|value| !value.is_empty())
}

pub fn is_wayland() -> bool {
    is_set("WAYLAND_DISPLAY")
}

pub fn has_x11() -> bool {
    is_set("DISPLAY")
}

/// `None` when there is nothing, or not in this format.
fn on_wayland(kind: paste::MimeType<'_>) -> Result<Option<impl Read + Send + use<>>, paste::Error> {
    let found = paste::get_contents(
        paste::ClipboardType::Regular,
        paste::Seat::Unspecified,
        kind,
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
fn read_all(content: impl Read + Send + 'static) -> Result<Vec<u8>, PortError> {
    let (sender, receiver) = channel();
    thread::spawn(move || {
        let mut text = Vec::new();
        let result = content.take(MOST_TEXT).read_to_end(&mut text);
        let _ = sender.send(result.map(|_| text));
    });
    match receiver.recv_timeout(PATIENCE) {
        Ok(text) => text.map_err(|error| failed(&error)),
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
    use std::sync::{Mutex, MutexGuard, PoisonError};
    use std::time::Instant;

    use viareto_core::ports::Copies;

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

    /// Reads until the other program has taken the clipboard over, which it
    /// may do after it seems to have ended. Until then the text from before
    /// is there, and never anything else.
    fn arrives(system: &System, before: Option<&str>, wanted: Option<&str>) {
        let start = Instant::now();
        loop {
            let text = system.text().unwrap();
            if text.as_deref() == wanted {
                return;
            }
            assert!(text.as_deref() == before, "it is another text");
            assert!(start.elapsed() < Duration::from_secs(10));
        }
    }

    const OLD: &str = "https://a.example/?a=1&utm_source=x&b=2";
    const NEW: &str = "https://a.example/?a=1&b=2";

    fn tidy(text: &str) -> Option<String> {
        text.contains(OLD).then(|| text.replace(OLD, NEW))
    }

    /// Copies one content in several formats, as a browser does.
    fn copy_all(forms: &[(&str, &[u8])]) {
        let forms = forms
            .iter()
            .map(|(name, content)| ((*name).to_owned(), content.to_vec()))
            .collect();
        if is_wayland() && !is_only_x11() {
            copies::offer(forms).unwrap();
        } else {
            x11::offer(forms).unwrap();
        }
    }

    /// Whether the desktop has a clipboard for programs without a window only
    /// through XWayland.
    fn is_only_x11() -> bool {
        matches!(
            on_wayland(paste::MimeType::Text),
            Err(paste::Error::MissingProtocol { .. })
        )
    }

    /// What another program gets in this format.
    fn pasted(kind: &str) -> Vec<u8> {
        other(false, Some(kind)).output().unwrap().stdout
    }

    /// Waits for the copy, which another program has made already.
    fn look(watch: &mut Box<dyn Copies>) -> bool {
        watch.wait().unwrap();
        watch.tidy(&tidy).unwrap()
    }

    /// These tests overwrite the clipboard, so they run only where nobody
    /// works, and one after the other.
    pub fn alone() -> Option<MutexGuard<'static, ()>> {
        static ONE: Mutex<()> = Mutex::new(());
        std::env::var_os("VIARETO_TEST_CLIPBOARD")?;
        Some(ONE.lock().unwrap_or_else(PoisonError::into_inner))
    }

    #[test]
    fn a_text_goes_to_other_programs_and_comes_back() {
        let Some(_alone) = alone() else { return };
        let system = System::default();
        let link = "https://a.example/?q=příklad";
        system.set_text(link).unwrap();
        assert_eq!(system.text().unwrap().as_deref(), Some(link));
        // The next text takes the place of the one before.
        system.set_text("two\nlines").unwrap();
        assert_eq!(system.text().unwrap().as_deref(), Some("two\nlines"));
        let output = other(false, None).output().unwrap();
        assert_eq!(String::from_utf8(output.stdout).unwrap(), "two\nlines");

        copy(link.as_bytes(), None);
        arrives(&system, Some("two\nlines"), Some(link));
        // This one is too long for one answer.
        let long = "x".repeat(1 << 20);
        copy(long.as_bytes(), None);
        arrives(&system, Some(link), Some(&long));
        copy(b"\x89PNG", Some("image/png"));
        arrives(&system, Some(&long), None);
    }

    #[test]
    fn a_copied_link_changes_once_and_the_other_formats_stay() {
        let Some(_alone) = alone() else { return };
        copy_all(&[("text/plain;charset=utf-8", OLD.as_bytes())]);
        let mut watch = copies().unwrap();
        let html = |link: &str| format!("<a href=\"{}\">Title</a>", link.replace('&', "&amp;"));
        copy_all(&[
            ("text/html", html(OLD).as_bytes()),
            ("UTF8_STRING", OLD.as_bytes()),
            ("text/plain;charset=utf-8", OLD.as_bytes()),
            ("application/x-private", &[0, 1, 2, 255]),
        ]);
        assert!(look(&mut watch));
        assert_eq!(pasted("text/html"), html(NEW).as_bytes());
        assert_eq!(pasted("UTF8_STRING"), NEW.as_bytes());
        assert_eq!(pasted("application/x-private"), [0, 1, 2, 255]);
        assert_eq!(System::default().text().unwrap().as_deref(), Some(NEW));
        // The next one is by another program, and not the change by Viareto.
        copy_all(&[("text/plain;charset=utf-8", b"a shopping list")]);
        for _ in 0..2 {
            watch.wait().unwrap();
            let text = std::cell::RefCell::new(None);
            let see = |copied: &str| {
                *text.borrow_mut() = Some(copied.to_owned());
                None
            };
            assert_eq!(watch.tidy(&see), Ok(false));
            match text.into_inner() {
                Some(text) => return assert_eq!(text, "a shopping list"),
                None => assert!(is_wayland(), "its own change"),
            }
        }
        panic!("nobody told about the last copy");
    }

    #[test]
    fn what_is_not_ours_stays() {
        let Some(_alone) = alone() else { return };
        let mut watch = copies().unwrap();
        let text = "text/plain;charset=utf-8";
        copy_all(&[
            (text, OLD.as_bytes()),
            ("x-kde-passwordManagerHint", b"secret"),
        ]);
        assert!(!look(&mut watch));
        assert_eq!(System::default().text().unwrap().as_deref(), Some(OLD));
        copy_all(&[("image/png", b"\x89PNG")]);
        assert!(!look(&mut watch));
        let long = format!("{OLD} {}", "x".repeat(64 * 1024));
        copy_all(&[(text, long.as_bytes())]);
        assert!(!look(&mut watch));
        copy_all(&[(text, OLD.as_bytes())]);
        assert!(look(&mut watch));
    }
}

//! The clipboard: reading a text, replacing it, and changing what the user
//! copies.
//!
//! One program at a time has the clipboard, so nothing can change between
//! reading a content and replacing it.

use std::thread;
use std::time::Duration;

use viareto_core::ports::{Availability, Clipboard, Copies, PortError};
use windows::core::Error;

use super::System;
use super::ffi::clipboard::{self as board, Board, Listener};
use crate::forms::{Change, as_wide, wide};

/// The formats of Windows by their numbers.
/// <https://learn.microsoft.com/en-us/windows/win32/dataxchg/standard-clipboard-formats>
const TEXT: u32 = 13;

/// Windows makes these from [`TEXT`]: two older kinds of text and the
/// language of the text.
const OTHER_TEXTS: [u32; 3] = [1, 7, 16];

/// The clipboard has something else than memory for a picture and its colors.
/// Windows makes these from the other pictures.
const DRAWN: [u32; 2] = [2, 9];
const PICTURES: [u32; 2] = [8, 17];

/// How a program marks a content as a secret, or as one that no other program
/// should look at. Password managers use the first one.
/// <https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats#cloud-clipboard-and-clipboard-history-formats>
const HANDS_OFF: [&str; 2] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "Clipboard Viewer Ignore",
];

/// The same with a number: 0 is no.
const MAY_BE_KEPT: &str = "CanIncludeInClipboardHistory";

/// These lead to the program that has copied the content. They mean nothing
/// next to a new content.
const TIES: [&str; 2] = ["DataObject", "Ole Private Data"];

/// Longer texts are no link that anybody has to tidy.
const MOST_TEXT: usize = 64 * 1024;

/// How long another program may have the clipboard open.
const PATIENCE: Duration = Duration::from_millis(500);

fn failed(error: &Error) -> PortError {
    PortError::new(viareto_core::say!(
        "system-clipboard-error",
        error = error.message()
    ))
}

fn open() -> Result<Board, PortError> {
    let board = Board::open(PATIENCE).map_err(|error| failed(&error))?;
    board.ok_or_else(|| PortError::new(viareto_core::say!("win-busy-clipboard")))
}

impl Clipboard for System {
    fn text(&self) -> Result<Option<String>, PortError> {
        let board = open()?;
        if !board.formats().contains(&TEXT) {
            return Ok(None);
        }
        let text = board.read(TEXT).map(|content| wide(&content));
        Ok(text.filter(|text| !text.is_empty()))
    }

    fn set_text(&self, text: &str) -> Result<(), PortError> {
        let content = [(TEXT, as_wide(text))];
        open()?.replace(&content).map_err(|error| failed(&error))
    }

    fn shows_copies(&self) -> Availability<()> {
        Availability::Available(())
    }
}

/// Looks at what the user copies.
struct Watch {
    listener: Listener,
    /// The number of the last content that was looked at.
    last: u32,
}

/// Looks at what the user copies from now on.
pub fn copies() -> Result<Box<dyn Copies>, PortError> {
    // What is there already was copied before anybody asked.
    Ok(Box::new(Watch {
        listener: Listener::new().map_err(|error| failed(&error))?,
        last: board::count(),
    }))
}

/// How long to wait before another look at a content that could not be read.
const AGAIN: Duration = Duration::from_millis(400);

impl Copies for Watch {
    fn wait(&mut self) -> Result<(), PortError> {
        if board::count() != self.last {
            // Windows has told about this one already.
            thread::sleep(AGAIN);
            return Ok(());
        }
        self.listener.wait().map_err(|error| failed(&error))
    }

    fn tidy(&mut self, tidy: &dyn Fn(&str) -> Option<String>) -> Result<bool, PortError> {
        if board::count() == self.last {
            return Ok(false);
        }
        // Every program that listens looks now, and one at a time can.
        let board = Board::open(PATIENCE).map_err(|error| failed(&error))?;
        // The next call looks again.
        let Some(board) = board else {
            return Ok(false);
        };
        let result = tidy_on(&board, tidy).map_err(|error| failed(&error));
        // Nobody else could change it meanwhile.
        self.last = board::count();
        result
    }
}

/// Whether the content is in memory that can be read. The others are pictures
/// of the system, and what programs draw themselves.
const fn is_memory(format: u32) -> bool {
    !matches!(format, 2 | 3 | 9 | 14 | 0x80..=0x8E | 0x200..=0x3FF)
}

fn tidy_on(board: &Board, tidy: &dyn Fn(&str) -> Option<String>) -> Result<bool, Error> {
    let formats: Vec<(u32, String)> = board
        .formats()
        .into_iter()
        .map(|format| (format, board::name(format).unwrap_or_default()))
        .collect();
    let has = |format: u32| formats.iter().any(|(other, _)| *other == format);
    let is_secret = formats.iter().any(|(format, name)| {
        let is_no = || {
            board
                .read(*format)
                .is_some_and(|number| number.starts_with(&[0; 4]))
        };
        HANDS_OFF.contains(&name.as_str()) || (name == MAY_BE_KEPT && is_no())
    });
    if is_secret || !has(TEXT) {
        return Ok(false);
    }
    let Some(content) = board.read(TEXT) else {
        return Ok(false);
    };
    if content.len() > MOST_TEXT {
        return Ok(false);
    }
    let text = wide(&content);
    let Some(new) = tidy(&text) else {
        return Ok(false);
    };
    let change = Change {
        from: text.trim(),
        to: new.trim(),
    };
    let mut all = Vec::new();
    for (format, name) in &formats {
        let is_made = OTHER_TEXTS.contains(format)
            || (DRAWN.contains(format) && PICTURES.into_iter().any(has));
        if is_made || TIES.contains(&name.as_str()) {
            continue;
        }
        if *format == TEXT {
            all.push((TEXT, as_wide(&new)));
            continue;
        }
        if !is_memory(*format) {
            // It would be gone, and the rest is not worth that.
            return Ok(false);
        }
        // What cannot be read could not be pasted either.
        if let Some(content) = board.read(*format) {
            all.push((*format, change.of(name, &content).unwrap_or(content)));
        }
    }
    board.replace(&all)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::{Mutex, MutexGuard};

    use super::*;

    const OLD: &str = "https://a.example/?a=1&utm_source=x&b=2";
    const NEW: &str = "https://a.example/?a=1&b=2";

    /// These overwrite the clipboard, so they run only where nobody works, and
    /// one after the other.
    fn alone() -> Option<MutexGuard<'static, ()>> {
        static ONE: Mutex<()> = Mutex::new(());
        std::env::var_os("VIARETO_TEST_CLIPBOARD")?;
        Some(ONE.lock().unwrap_or_else(|error| error.into_inner()))
    }

    fn tidy(text: &str) -> Option<String> {
        text.contains(OLD).then(|| text.replace(OLD, NEW))
    }

    fn copy(formats: &[(&str, &[u8])]) {
        let formats: Vec<_> = formats
            .iter()
            .map(|(name, content)| match *name {
                "" => (TEXT, content.to_vec()),
                name => (board::format(name), content.to_vec()),
            })
            .collect();
        open().unwrap().replace(&formats).unwrap();
    }

    fn content(name: &str) -> Option<Vec<u8>> {
        open().unwrap().read(board::format(name))
    }

    #[test]
    fn a_text_goes_to_other_programs_and_comes_back() {
        let Some(_alone) = alone() else { return };
        let system = System::default();
        let powershell = |script: &str| {
            let script = format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {script}");
            let mut command = Command::new("powershell");
            let output = command.args(["-NoProfile", "-Command", &script]).output();
            String::from_utf8(output.unwrap().stdout).unwrap()
        };
        let link = "https://a.example/?q=příklad";
        system.set_text(link).unwrap();
        assert_eq!(system.text().unwrap().as_deref(), Some(link));
        assert_eq!(powershell("Get-Clipboard").trim_end(), link);
        powershell("Set-Clipboard 'another text'");
        assert_eq!(system.text().unwrap().as_deref(), Some("another text"));
        system.set_text("").unwrap();
        assert_eq!(system.text(), Ok(None));
        copy(&[("PNG", b"\x89PNG")]);
        assert_eq!(system.text(), Ok(None));
    }

    #[test]
    fn a_copied_link_changes_once_and_the_other_formats_stay() {
        let Some(_alone) = alone() else { return };
        copy(&[("", &as_wide(OLD))]);
        let mut watch = copies().unwrap();
        assert_eq!(watch.tidy(&tidy), Ok(false), "it was there before");
        let rtf = format!("{{\\rtf1 {OLD}}}");
        copy(&[
            ("Rich Text Format", rtf.as_bytes()),
            ("UniformResourceLocatorW", &as_wide(OLD)),
            ("", &as_wide(OLD)),
            ("Ole Private Data", &[1]),
            ("com.example.private", &[0, 1, 2, 255]),
        ]);
        assert_eq!(watch.tidy(&tidy), Ok(true));
        assert_eq!(watch.tidy(&tidy), Ok(false), "its own change");
        assert_eq!(System::default().text().unwrap().as_deref(), Some(NEW));
        assert_eq!(content("UniformResourceLocatorW"), Some(as_wide(NEW)));
        let rtf = String::from_utf8(content("Rich Text Format").unwrap()).unwrap();
        assert!(rtf.contains(NEW) && !rtf.contains(OLD), "{rtf}");
        let private = content("com.example.private").unwrap();
        assert!(private.starts_with(&[0, 1, 2, 255]));
        assert_eq!(content("Ole Private Data"), None);
        let formats = open().unwrap().formats();
        let names: Vec<_> = formats.into_iter().filter_map(board::name).collect();
        let order = [
            "Rich Text Format",
            "UniformResourceLocatorW",
            "com.example.private",
        ];
        assert_eq!(names, order);
    }

    #[test]
    fn windows_tells_about_each_copy() {
        let Some(_alone) = alone() else { return };
        copy(&[("", &as_wide("nothing yet"))]);
        let mut watch = copies().unwrap();
        for (text, wanted, changes) in [(OLD, NEW, 1), ("a shopping list", "a shopping list", 0)] {
            let user = thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                copy(&[("", &as_wide(text))]);
            });
            let (mut told, mut changed) = (0, 0);
            // Windows also tells about the change by Viareto, and now and then
            // about one change twice.
            while System::default().text().unwrap().as_deref() != Some(wanted) {
                watch.wait().unwrap();
                told += 1;
                changed += usize::from(watch.tidy(&tidy).unwrap());
            }
            user.join().unwrap();
            // The text can be there before the look at it.
            changed += usize::from(watch.tidy(&tidy).unwrap());
            assert_eq!(changed, changes, "{text}");
            assert!(told < 10, "it did not wait: {told}");
        }
    }

    #[test]
    fn what_is_not_ours_stays() {
        let Some(_alone) = alone() else { return };
        let mut watch = copies().unwrap();
        let link = as_wide(OLD);
        let marks: [(&str, &[u8]); 3] = [
            (HANDS_OFF[0], &[0]),
            (HANDS_OFF[1], &[0]),
            (MAY_BE_KEPT, &[0; 4]),
        ];
        for (mark, value) in marks {
            copy(&[("", &link), (mark, value)]);
            assert_eq!(watch.tidy(&tidy), Ok(false), "{mark}");
            assert_eq!(System::default().text().unwrap().as_deref(), Some(OLD));
        }
        copy(&[("", &link), (MAY_BE_KEPT, &[1, 0, 0, 0])]);
        assert_eq!(watch.tidy(&tidy), Ok(true));
        for text in ["a shopping list", ""] {
            copy(&[("", &as_wide(text))]);
            assert_eq!(watch.tidy(&tidy), Ok(false), "{text}");
        }
        copy(&[("PNG", b"\x89PNG")]);
        assert_eq!(watch.tidy(&tidy), Ok(false));
        let long = format!("{OLD} {}", "x".repeat(MOST_TEXT));
        copy(&[("", &as_wide(&long))]);
        assert_eq!(watch.tidy(&tidy), Ok(false));
    }
}

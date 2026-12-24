//! What the user copies in any app, and the tidier form of it.
//!
//! The content belongs to the program that copied it. To change one format,
//! Viareto takes all of them, and hands them out itself from then on.

use viareto_core::ports::{Copies, PortError};
use wl_clipboard_rs::copy::{self, MimeSource, Source};
use wl_clipboard_rs::paste::{self, ClipboardType, Seat};
use wl_clipboard_rs::watch::{self, Watcher};

use super::{MOST_TEXT, failed, has_x11, is_wayland, on_wayland, read_all, x11};
use crate::forms::Change;

/// A content in one of its formats, with the name of the format.
pub type Form = (String, Vec<u8>);

/// The names of a text in UTF-8, the clearest one first.
const TEXTS: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// The older names, for texts in other encodings. They are the same for ASCII.
const OLD_TEXTS: [&str; 3] = ["STRING", "TEXT", "COMPOUND_TEXT"];

/// How a password manager marks a secret. The desktops have no rule for it,
/// so the managers use the name that the clipboard manager of KDE looks for.
const SECRET: &str = "x-kde-passwordManagerHint";

/// Longer texts are no link that anybody has to tidy.
const MOST_LINK: usize = 64 * 1024;

/// Looks at what the user copies from now on.
pub fn copies() -> Result<Box<dyn Copies>, PortError> {
    if is_wayland() {
        match Watch::new() {
            Ok(watch) => return Ok(Box::new(watch)),
            Err(paste::Error::MissingProtocol { .. }) if has_x11() => {}
            Err(error) => return Err(failed(&error)),
        }
    }
    let watch = x11::Watch::new().map_err(|error| failed(&*error))?;
    Ok(Box::new(watch))
}

/// Gives the content of a format, if the other program has it.
pub type Read<'a> = dyn Fn(&str) -> Result<Option<Vec<u8>>, PortError> + 'a;

/// The copied text, unless it is a secret or too long for a link.
pub fn text(names: &[String], read: &Read<'_>) -> Result<Option<String>, PortError> {
    if names.iter().any(|name| name == SECRET) {
        return Ok(None);
    }
    let mut texts = TEXTS.iter();
    let Some(name) = texts.find_map(|text| names.iter().find(|name| is(name, text))) else {
        return Ok(None);
    };
    let text = read(name)?.filter(|text| text.len() <= MOST_LINK);
    Ok(text.and_then(|text| String::from_utf8(text).ok()))
}

/// Every format with the new text in it. `None` when one of them is too long
/// to be handed out.
pub fn renewed(
    names: &[String],
    read: &Read<'_>,
    text: &str,
    new: &str,
) -> Result<Option<Vec<Form>>, PortError> {
    let change = Change {
        from: text.trim(),
        to: new.trim(),
    };
    let mut forms = Vec::new();
    for name in names {
        let has_text = TEXTS.iter().any(|text| is(name, text))
            || (new.is_ascii() && OLD_TEXTS.contains(&name.as_str()));
        if has_text {
            forms.push((name.clone(), new.as_bytes().to_vec()));
            continue;
        }
        if !is_content(name) {
            continue;
        }
        // What cannot be read could not be pasted either.
        let Some(content) = read(name)? else {
            continue;
        };
        if content.len() as u64 >= MOST_TEXT {
            return Ok(None);
        }
        let content = change.of_type(name, &content).unwrap_or(content);
        forms.push((name.clone(), content));
    }
    Ok(Some(forms))
}

fn is(name: &str, text: &str) -> bool {
    name.eq_ignore_ascii_case(text)
}

/// Whether the name stands for a content. The others are questions to the
/// program that has copied it, and texts in an encoding that nobody changes.
fn is_content(name: &str) -> bool {
    let is_text = name
        .get(.."text/plain".len())
        .is_some_and(|start| is(start, "text/plain"));
    (name.contains('/') && !is_text) || name == "_NETSCAPE_URL"
}

/// Hands the content out to other programs.
pub fn offer(forms: Vec<Form>) -> Result<(), copy::Error> {
    let mut options = copy::Options::new();
    // The names are all there.
    options.omit_additional_text_mime_types(true);
    let sources = forms.into_iter().map(|(name, content)| MimeSource {
        source: Source::Bytes(content.into()),
        mime_type: copy::MimeType::Specific(name),
    });
    options.copy_multi(sources.collect())
}

/// Looks at the clipboard of a Wayland desktop.
struct Watch {
    watcher: Watcher,
    /// The text that Viareto wrote last. The desktop tells about it as well.
    ours: Option<String>,
}

impl Watch {
    fn new() -> Result<Watch, paste::Error> {
        let mut watcher = Watcher::new(watch::ClipboardType::Regular, Seat::Unspecified)?;
        // The first one is what was there before anybody asked.
        watcher.next_event()?;
        Ok(Watch {
            watcher,
            ours: None,
        })
    }
}

impl Copies for Watch {
    fn wait(&mut self) -> Result<(), PortError> {
        let event = self.watcher.next_event();
        event.map(|_| ()).map_err(|error| failed(&error))
    }

    fn tidy(&mut self, tidy: &dyn Fn(&str) -> Option<String>) -> Result<bool, PortError> {
        let names = names()?;
        let ours = self.ours.take();
        let Some(text) = text(&names, &read)?.filter(|text| ours.as_ref() != Some(text)) else {
            return Ok(false);
        };
        let Some(new) = tidy(&text) else {
            return Ok(false);
        };
        let Some(forms) = renewed(&names, &read, &text, &new)? else {
            return Ok(false);
        };
        // The last one to copy wins, so this look comes right before. When the
        // user was faster, the desktop tells about that content next.
        if self::names()? != names || self::text(&names, &read)?.as_ref() != Some(&text) {
            return Ok(false);
        }
        offer(forms).map_err(|error| failed(&error))?;
        self.ours = Some(new);
        Ok(true)
    }
}

/// The formats of what is there now.
fn names() -> Result<Vec<String>, PortError> {
    match paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified) {
        Ok(names) => Ok(names),
        Err(paste::Error::ClipboardEmpty | paste::Error::NoSeats) => Ok(Vec::new()),
        Err(error) => Err(failed(&error)),
    }
}

fn read(name: &str) -> Result<Option<Vec<u8>>, PortError> {
    match on_wayland(paste::MimeType::Specific(name)) {
        Ok(Some(content)) => read_all(content).map(Some),
        Ok(None) => Ok(None),
        Err(error) => Err(failed(&error)),
    }
}

/// Whether a program without a window can see the clipboard.
pub fn is_shown() -> bool {
    // XWayland gets all that is copied, too.
    has_x11()
        || (is_wayland()
            && !matches!(
                paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified),
                Err(paste::Error::MissingProtocol { .. })
            ))
}

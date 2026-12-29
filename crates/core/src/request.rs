//! What arrives at Viareto: one or more links, and what the system says about
//! the click.

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::feature::Platform;
use crate::held::Held;
use crate::link::Link;
use crate::ports::Availability;
use crate::say;
use crate::target::{AppId, Target};

/// The identity of a request from its entry to the browser that opens it. It
/// ties the events of one click together.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct RequestId(u64);

impl RequestId {
    /// The next identity of this process.
    pub fn next() -> RequestId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        RequestId(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// How a link reached Viareto. Rules can test it.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Channel {
    /// A link clicked in another app.
    Click,
    /// A local web page opened in the file manager.
    File,
    /// A page handed over from another device of the user.
    Handoff,
    /// A link received through AirDrop.
    Airdrop,
    /// The share menu of the system.
    Share,
    /// The Services menu of macOS.
    Services,
    /// The command that opens the copied link.
    Clipboard,
    /// The browser extension.
    Extension,
    /// A link that was clicked on a page. The extension has held it.
    Page,
    /// The `viareto:` scheme.
    UrlScheme,
    /// An action of the system's automation app.
    Automation,
    /// The command-line program.
    CommandLine,
}

impl Channel {
    pub const ALL: [Channel; 12] = [
        Channel::Click,
        Channel::File,
        Channel::Handoff,
        Channel::Airdrop,
        Channel::Share,
        Channel::Services,
        Channel::Clipboard,
        Channel::Extension,
        Channel::Page,
        Channel::UrlScheme,
        Channel::Automation,
        Channel::CommandLine,
    ];

    /// The name in settings files, on the command line and in the log.
    pub const fn key(self) -> &'static str {
        match self {
            Channel::Click => "click",
            Channel::File => "file",
            Channel::Handoff => "handoff",
            Channel::Airdrop => "airdrop",
            Channel::Share => "share",
            Channel::Services => "services",
            Channel::Clipboard => "clipboard",
            Channel::Extension => "extension",
            Channel::Page => "page",
            Channel::UrlScheme => "url-scheme",
            Channel::Automation => "automation",
            Channel::CommandLine => "command-line",
        }
    }

    /// Whether links can come this way on the platform without an additional
    /// package identity. The Windows MSIX also registers the share channel.
    pub const fn exists_on(self, platform: Platform) -> bool {
        match self {
            Channel::Click
            | Channel::File
            | Channel::Clipboard
            | Channel::Extension
            | Channel::Page
            | Channel::UrlScheme
            | Channel::CommandLine => true,
            Channel::Handoff | Channel::Airdrop | Channel::Services | Channel::Automation => {
                matches!(platform, Platform::Macos)
            }
            Channel::Share => !matches!(platform, Platform::Windows),
        }
    }

    /// Whether a link that comes this way can have a source app.
    pub const fn has_app(self) -> bool {
        !matches!(
            self,
            Channel::Airdrop | Channel::Handoff | Channel::Clipboard
        )
    }

    pub fn from_key(key: &str) -> Option<Channel> {
        Channel::ALL
            .into_iter()
            .find(|channel| channel.key() == key)
    }
}

/// A modifier key, under one name for all platforms.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Key {
    /// The Fn or Globe key of an Apple keyboard.
    Fn,
    Shift,
    Control,
    /// Option on macOS.
    Alt,
    /// Command on macOS, the Windows key, Super on Linux.
    Meta,
}

impl Key {
    pub const ALL: [Key; 5] = [Key::Fn, Key::Shift, Key::Control, Key::Alt, Key::Meta];

    pub const fn key(self) -> &'static str {
        match self {
            Key::Fn => "fn",
            Key::Shift => "shift",
            Key::Control => "control",
            Key::Alt => "alt",
            Key::Meta => "meta",
        }
    }

    pub fn from_key(key: &str) -> Option<Key> {
        Key::ALL
            .into_iter()
            .find(|candidate| candidate.key() == key)
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The modifier keys held at a click.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Keys(u8);

impl Keys {
    pub const NONE: Keys = Keys(0);

    pub const fn with(self, key: Key) -> Keys {
        Keys(self.0 | key.bit())
    }

    pub const fn contains(self, key: Key) -> bool {
        self.0 & key.bit() != 0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Key> {
        Key::ALL.into_iter().filter(move |&key| self.contains(key))
    }

    /// Reads what [`Keys`] shows, with the names in any order.
    pub fn parse(text: &str) -> Option<Keys> {
        if text.trim() == NO_KEY {
            return Some(Keys::NONE);
        }
        let names = text.split('+');
        names.map(|name| Key::from_key(name.trim())).collect()
    }
}

/// What [`Keys`] shows when none is held.
const NO_KEY: &str = "none";

/// The names with a plus sign between them, as rules and the command line
/// have them.
impl fmt::Display for Keys {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_empty() {
            return formatter.write_str(NO_KEY);
        }
        for (place, key) in self.iter().enumerate() {
            let sign = if place == 0 { "" } else { "+" };
            write!(formatter, "{sign}{}", key.key())?;
        }
        Ok(())
    }
}

impl FromIterator<Key> for Keys {
    fn from_iter<T: IntoIterator<Item = Key>>(keys: T) -> Keys {
        keys.into_iter().fold(Keys::NONE, Keys::with)
    }
}

impl Serialize for Keys {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

/// How sure the system is about the app a click came from.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Confidence {
    /// The system named the sender.
    Certain,
    /// A guess from the active window or the parent process.
    Likely,
}

/// The app a click came from.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceApp {
    pub id: AppId,
    pub name: String,
    pub confidence: Confidence,
}

/// The app a click came from, or why it is not known. An unknown source is a
/// normal answer: it is better than a wrong one.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Known(SourceApp),
    Unknown(String),
}

impl Source {
    pub fn app(&self) -> Option<&SourceApp> {
        match self {
            Source::Known(app) => Some(app),
            Source::Unknown(_) => None,
        }
    }
}

/// What the sender of a request asks for regardless of the rules.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct Force {
    /// Show the picker.
    pub prompt: bool,
    /// Open here. The rules are not consulted.
    pub target: Option<Target>,
    /// Leave the browser behind the current app.
    pub background: bool,
}

/// One or more links and what is known about the click.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: RequestId,
    pub links: Vec<Link>,
    pub source: Source,
    pub keys: Availability<Keys>,
    pub channel: Channel,
    pub force: Force,
    /// The page that waits for the answer.
    pub held: Option<Held>,
}

/// Stands in for a sender that a link may go back to.
static NOBODY: Source = Source::Unknown(String::new());

/// The app that must not get a link back, because it would send it again. A
/// page that waits for an answer opens its link itself, so its browser may.
pub fn sender<'a>(source: &'a Source, held: Option<&Held>) -> &'a Source {
    match held {
        Some(_) => &NOBODY,
        None => source,
    }
}

impl Request {
    /// A request whose origin is not known.
    pub fn new(channel: Channel, links: Vec<Link>) -> Request {
        Request {
            id: RequestId::next(),
            links,
            source: Source::Unknown(say!("source-not-said")),
            keys: Availability::Available(Keys::NONE),
            channel,
            force: Force::default(),
            held: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_have_distinct_identities() {
        let link = Link::parse("https://example.com").unwrap();
        let one = Request::new(Channel::Click, vec![link.clone()]);
        let two = Request::new(Channel::Click, vec![link]);
        assert_ne!(one.id, two.id);
    }

    #[test]
    fn channel_and_key_names_match_their_stored_form() {
        for channel in Channel::ALL {
            assert_eq!(serde_json::to_value(channel).unwrap(), channel.key());
            assert_eq!(Channel::from_key(channel.key()), Some(channel));
        }
        for key in Key::ALL {
            assert_eq!(serde_json::to_value(key).unwrap(), key.key());
            assert_eq!(Key::from_key(key.key()), Some(key));
        }
    }

    #[test]
    fn a_set_of_keys_holds_what_was_added() {
        let keys: Keys = [Key::Shift, Key::Meta].into_iter().collect();
        assert!(keys.contains(Key::Shift) && keys.contains(Key::Meta));
        assert!(!keys.contains(Key::Alt) && !keys.is_empty());
        assert_eq!(serde_json::to_string(&keys).unwrap(), r#"["shift","meta"]"#);
        assert_eq!(keys.to_string(), "shift+meta");
        assert_eq!(Keys::parse("meta + shift"), Some(keys));
        assert_eq!(Keys::parse(&Keys::NONE.to_string()), Some(Keys::NONE));
        for wrong in ["", "shift+", "Shift", "shift+none", "hyper"] {
            assert_eq!(Keys::parse(wrong), None, "{wrong}");
        }
    }
}

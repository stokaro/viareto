//! The commands of the `viareto:` scheme. `docs/url-scheme.md` describes them
//! for users.
//!
//! Every program and every web page can send one. So a command only opens
//! links, and only in browsers and in apps that get links from Viareto
//! anyway. The names in it are compared with those, and none of them reaches
//! the system.

use std::fmt;

use percent_encoding::percent_decode_str;
use url::{Position, Url};

use crate::feature::Platform;
use crate::link::{Link, LinkError, OWN_SCHEME};
use crate::named::{Named, NotFound, shown};
use crate::ports::{Catalog, Place};
use crate::request::{Channel, Force};
use crate::settings::Settings;
use crate::target::Target;

/// How many links one command opens at most.
pub const MOST_LINKS: usize = 50;

const OPEN: &str = "open";
const START: &str = "start";

/// What a `viareto:` link asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    /// Opens links.
    Open(Opening),
    /// Starts the primary browser without a link.
    Start,
}

/// The parts of Viareto that send a command and say so: the browser extension
/// and the one for the share menu.
const SENDERS: [Channel; 2] = [Channel::Extension, Channel::Share];

/// Links to open, and how. The names are what the sender wrote.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Opening {
    pub links: Vec<Link>,
    /// The part of Viareto that sent it, one of [`SENDERS`]. Any other sender
    /// can say so too, and gets no more than that part does.
    pub sender: Option<Channel>,
    pub prompt: bool,
    pub app: Option<String>,
    pub profile: Option<String>,
    pub private: bool,
    pub background: bool,
}

/// Why a command does nothing. The texts from the command are kept as they
/// came and are shortened when they are shown.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refusal {
    UnknownCommand(String),
    UnknownParameter(String),
    Twice(&'static str),
    NotYesOrNo {
        name: &'static str,
        value: String,
    },
    UnknownSender(String),
    /// Something after `#`, which belongs to a link inside that is not
    /// encoded.
    Fragment,
    NoLink,
    TooManyLinks,
    BadLink {
        text: String,
        error: LinkError,
    },
    /// Only web links and files can be opened.
    Scheme(String),
    Nested,
    OtherComputer,
    NeedsApp(&'static str),
    PrivateProfile,
    PromptAndApp,
    NotFound(NotFound),
    /// A file can hold a program, and an app may run it.
    FileInApp {
        app: String,
    },
}

impl From<NotFound> for Refusal {
    fn from(why: NotFound) -> Refusal {
        Refusal::NotFound(why)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Refusal::UnknownCommand(name) if name.is_empty() => {
                formatter.write_str("it has no command")
            }
            Refusal::UnknownCommand(name) => {
                write!(formatter, "there is no command \"{}\"", shown(name))
            }
            Refusal::UnknownParameter(name) => write!(
                formatter,
                "the command has no parameter \"{}\". A link inside it has to be percent-encoded",
                shown(name)
            ),
            Refusal::Twice(name) => write!(formatter, "\"{name}\" is there twice"),
            Refusal::NotYesOrNo { name, value } => {
                write!(formatter, "\"{name}\" is 1 or 0, not \"{}\"", shown(value))
            }
            Refusal::UnknownSender(name) => write!(
                formatter,
                "\"from\" is \"extension\", \"share\" or not there, not \"{}\"",
                shown(name)
            ),
            Refusal::Fragment => formatter.write_str(
                "there is a \"#\" in it. A link inside a command has to be percent-encoded",
            ),
            Refusal::NoLink => formatter.write_str("it has no link to open"),
            Refusal::TooManyLinks => {
                write!(formatter, "it has more than {MOST_LINKS} links")
            }
            Refusal::BadLink { text, error } => {
                write!(formatter, "\"{}\" does not open: {error}", shown(text))
            }
            Refusal::Scheme(scheme) => write!(
                formatter,
                "it can open web pages and files, but no {}: link",
                shown(scheme)
            ),
            Refusal::Nested => {
                write!(formatter, "it has another {OWN_SCHEME}: link inside")
            }
            Refusal::OtherComputer => formatter.write_str("the file is on another computer"),
            Refusal::NeedsApp(name) => write!(
                formatter,
                "\"{name}\" needs \"app\" with the name of the browser"
            ),
            Refusal::PrivateProfile => formatter.write_str("a private window has no profile"),
            Refusal::PromptAndApp => {
                formatter.write_str("it asks for the picker and names an app at the same time")
            }
            Refusal::NotFound(why) => why.fmt(formatter),
            Refusal::FileInApp { app } => write!(
                formatter,
                "it can open a file in a browser only, and {app} is none"
            ),
        }
    }
}

impl std::error::Error for Refusal {}

/// Puts a value where none was yet.
fn once<T>(place: &mut Option<T>, name: &'static str, value: T) -> Result<(), Refusal> {
    match place.replace(value) {
        None => Ok(()),
        Some(_) => Err(Refusal::Twice(name)),
    }
}

fn yes_or_no(name: &'static str, value: &str) -> Result<bool, Refusal> {
    match value {
        "" | "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        _ => Err(Refusal::NotYesOrNo {
            name,
            value: value.to_owned(),
        }),
    }
}

impl Command {
    /// Reads a `viareto:` link. It takes `viareto:open` and `viareto://open`.
    pub fn read(link: &Link) -> Result<Command, Refusal> {
        let url = link.url();
        let name = url[Position::AfterScheme..Position::AfterPath]
            .trim_start_matches(':')
            .trim_matches('/');
        if url.fragment().is_some() {
            return Err(Refusal::Fragment);
        }
        if name.eq_ignore_ascii_case(OPEN) {
            Opening::read(url).map(Command::Open)
        } else if name.eq_ignore_ascii_case(START) {
            match url.query_pairs().next() {
                Some((name, _)) => Err(Refusal::UnknownParameter(name.into_owned())),
                None => Ok(Command::Start),
            }
        } else {
            Err(Refusal::UnknownCommand(name.to_owned()))
        }
    }
}

impl Opening {
    fn read(url: &Url) -> Result<Opening, Refusal> {
        let mut links = Vec::new();
        let (mut app, mut profile) = (None, None);
        let (mut prompt, mut private, mut background) = (None, None, None);
        let mut sender = None;
        for (name, value) in url.query_pairs() {
            match &*name {
                "url" if links.len() == MOST_LINKS => return Err(Refusal::TooManyLinks),
                "url" => links.push(inner(&value)?),
                "app" => once(&mut app, "app", value.into_owned())?,
                "profile" => once(&mut profile, "profile", value.into_owned())?,
                "prompt" => once(&mut prompt, "prompt", yes_or_no("prompt", &value)?)?,
                "private" => once(&mut private, "private", yes_or_no("private", &value)?)?,
                "background" => {
                    once(
                        &mut background,
                        "background",
                        yes_or_no("background", &value)?,
                    )?;
                }
                "from" => match SENDERS.into_iter().find(|known| known.key() == value) {
                    Some(known) => once(&mut sender, "from", known)?,
                    None => return Err(Refusal::UnknownSender(value.into_owned())),
                },
                _ => return Err(Refusal::UnknownParameter(name.into_owned())),
            }
        }
        let opening = Opening {
            links,
            sender,
            prompt: prompt.unwrap_or_default(),
            app,
            profile,
            private: private.unwrap_or_default(),
            background: background.unwrap_or_default(),
        };
        if opening.links.is_empty() {
            return Err(Refusal::NoLink);
        }
        if opening.app.is_some() && opening.prompt {
            return Err(Refusal::PromptAndApp);
        }
        if opening.private && opening.profile.is_some() {
            return Err(Refusal::PrivateProfile);
        }
        if opening.app.is_none() {
            if opening.profile.is_some() {
                return Err(Refusal::NeedsApp("profile"));
            }
            if opening.private {
                return Err(Refusal::NeedsApp("private"));
            }
        }
        Ok(opening)
    }

    pub fn channel(&self) -> Channel {
        self.sender.unwrap_or(Channel::UrlScheme)
    }

    /// Finds what the sender named among the places that links can go to.
    pub fn force(
        &self,
        settings: &Settings,
        catalog: &dyn Catalog,
        platform: Platform,
    ) -> Result<Force, Refusal> {
        let target = match &self.app {
            Some(app) => Some(self.target(app, settings, catalog, platform)?),
            None => None,
        };
        Ok(Force {
            prompt: self.prompt,
            target,
            background: self.background,
        })
    }

    fn target(
        &self,
        app: &str,
        settings: &Settings,
        catalog: &dyn Catalog,
        platform: Platform,
    ) -> Result<Target, Refusal> {
        let named = Named {
            app: app.to_owned(),
            profile: self.profile.clone(),
            private: self.private,
        };
        let (target, place) = named.find(settings, catalog, platform)?;
        let is_browser = match &place {
            Place::Browser { browser, .. } | Place::Private { browser } => browser.is_browser,
            Place::App { .. } => false,
        };
        if !is_browser && self.links.iter().any(Link::is_file) {
            return Err(Refusal::FileInApp { app: place.name() });
        }
        Ok(target)
    }
}

/// A link inside a command.
fn inner(text: &str) -> Result<Link, Refusal> {
    let link = Link::parse(text).map_err(|error| Refusal::BadLink {
        text: text.to_owned(),
        error,
    })?;
    if link.is_own() {
        return Err(Refusal::Nested);
    }
    if link.is_file() {
        // Windows would send the user's name and a proof of the password to
        // that computer.
        let path = percent_decode_str(link.url().path()).decode_utf8_lossy();
        if link.url().host().is_some() || path.replace('\\', "/").starts_with("//") {
            return Err(Refusal::OtherComputer);
        }
        // The text can have more slashes than the address that was checked,
        // and the browser reads the text.
        return Link::from_url(link.url().clone()).map_err(|error| Refusal::BadLink {
            text: text.to_owned(),
            error,
        });
    }
    if !link.is_web() {
        return Err(Refusal::Scheme(link.url().scheme().to_owned()));
    }
    Ok(link)
}

#[cfg(test)]
mod tests;

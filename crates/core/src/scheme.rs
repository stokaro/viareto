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
use crate::{say, word};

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
                formatter.write_str(word!("command-empty"))
            }
            Refusal::UnknownCommand(name) => {
                formatter.write_str(&say!("command-unknown", name = shown(name)))
            }
            Refusal::UnknownParameter(name) => {
                formatter.write_str(&say!("command-parameter", name = shown(name)))
            }
            Refusal::Twice(name) => formatter.write_str(&say!("command-twice", name = *name)),
            Refusal::NotYesOrNo { name, value } => {
                formatter.write_str(&say!("command-switch", name = *name, value = shown(value)))
            }
            Refusal::UnknownSender(name) => {
                formatter.write_str(&say!("command-sender", value = shown(name)))
            }
            Refusal::Fragment => formatter.write_str(word!("command-fragment")),
            Refusal::NoLink => formatter.write_str(word!("command-no-link")),
            Refusal::TooManyLinks => {
                formatter.write_str(&say!("command-too-many", most_links = MOST_LINKS))
            }
            Refusal::BadLink { text, error } => formatter.write_str(&say!(
                "command-bad-link",
                link = shown(text),
                error = error.to_string()
            )),
            Refusal::Scheme(scheme) => {
                formatter.write_str(&say!("command-scheme", scheme = shown(scheme)))
            }
            Refusal::Nested => {
                formatter.write_str(&say!("command-nested", own_scheme = OWN_SCHEME))
            }
            Refusal::OtherComputer => formatter.write_str(word!("command-other-computer")),
            Refusal::NeedsApp(name) => {
                formatter.write_str(&say!("command-needs-app", name = *name))
            }
            Refusal::PrivateProfile => formatter.write_str(word!("command-no-private-profile")),
            Refusal::PromptAndApp => formatter.write_str(word!("command-picker-app")),
            Refusal::NotFound(why) => why.fmt(formatter),
            Refusal::FileInApp { app } => {
                formatter.write_str(&say!("command-file-in-app", app = app))
            }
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

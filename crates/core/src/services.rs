//! Web services with a desktop app, and how a web link becomes the link that
//! the app takes.
//!
//! [`table`] has the services as data; this module only knows how to read it.
//! A new service needs an entry there and its cases in the tests.

mod table;
#[cfg(test)]
mod tests;

use std::fmt;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, percent_encode};
use url::Url;

use crate::feature::Platform;
use crate::link::Link;
use crate::links::Hosts;
use crate::ports::{App, Catalog};
use crate::target::{ProfilesUnknown, Workspace, Workspaces};
use crate::word;

pub use table::SERVICES;

/// A service of the page Apps.
#[derive(Debug)]
pub struct Service {
    /// Stands in the settings file, so it never changes.
    pub key: &'static str,
    pub name: &'static str,
    /// `None` when no desktop app takes its links. The user can still send
    /// them somewhere.
    app: Option<DesktopApp>,
    shapes: &'static [Shape],
}

/// The desktop app of a service. The scheme that it registers for its links
/// finds it on every platform, whoever made it.
#[derive(Clone, Copy, Debug)]
struct DesktopApp {
    scheme: &'static str,
    on: &'static [Platform],
}

/// One kind of link of a service.
#[derive(Clone, Copy, Debug)]
struct Shape {
    hosts: Hosts,
    /// The path. `{name}` stands for one part of it, `{name:a|b}` for one of
    /// these words, `{name:digits}` for a part of a certain kind, see
    /// [`is_kind`], and `{name...}` at the end for whatever follows. A part
    /// can begin with fixed letters.
    path: &'static str,
    /// Query parameters without which it is another kind of link. `#` stands
    /// for the part behind that sign.
    needs: &'static [&'static str],
    into: Into,
    /// Where the format is documented, or when it was observed.
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    source: &'static str,
}

/// Why the service's own app does not get a link.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Refused {
    /// It has no link for this page.
    NoLink,
    /// It is not signed in to the workspace of the link.
    NotSignedIn,
    /// The user wants the links of another workspace there.
    OtherWorkspace,
    /// Nobody can tell to which ones it is signed in.
    Unknown(ProfilesUnknown),
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refused::NoLink => word!("service-cannot-open"),
            Refused::NotSignedIn => word!("service-no-workspace"),
            Refused::OtherWorkspace => word!("service-other-workspace"),
            Refused::Unknown(ProfilesUnknown::NotPermitted) => {
                word!("service-access")
            }
            // An app has no such thing in its menu.
            Refused::Unknown(_) => word!("service-unreadable"),
        })
    }
}

/// What the service's own app gets for a link.
#[derive(Clone, Copy, Debug)]
enum Into {
    /// The web link with the app's scheme in place of https.
    Scheme,
    /// A link of the app's own. `{name}` is a part of the path, `{?name}` a
    /// query parameter, `{query}` all of them, `{host}` the host and `{url}`
    /// the whole web link. `{name.}` is a moment, with a point before its
    /// last six digits. `{signed-in}` is the identity of the workspace that the
    /// host names, see [`Workspaces`]. What stands in brackets goes when its
    /// value is missing.
    Link(&'static str),
    /// Nothing: the app cannot open such a link. The user can still choose
    /// another place for the service.
    Nothing,
    /// The link is no link of the service in this sense, such as its sign-in.
    /// An entry with this stands before the more general ones.
    Other,
}

impl Service {
    pub fn find(key: &str) -> Option<&'static Service> {
        SERVICES.iter().find(|service| service.key == key)
    }

    /// The services a link belongs to, in the order of the table.
    pub fn of(link: &Link) -> impl Iterator<Item = &'static Service> {
        SERVICES
            .iter()
            .filter(move |service| service.shape(link).is_some())
    }

    /// Whether the page of settings lists it: its app exists on this platform,
    /// or it has none anywhere and the user can choose one.
    pub fn is_offered(&self, platform: Platform) -> bool {
        self.app.is_none() || self.has_app(platform)
    }

    /// Whether the service has a desktop app on this platform.
    pub fn has_app(&self, platform: Platform) -> bool {
        self.app.is_some_and(|app| app.on.contains(&platform))
    }

    /// The installed apps that take the service's own links. The system starts
    /// the first one.
    pub fn apps(&self, platform: Platform, catalog: &dyn Catalog) -> Vec<App> {
        match self.app {
            Some(app) if app.on.contains(&platform) => catalog.apps_for(app.scheme),
            _ => Vec::new(),
        }
    }

    /// Whether a browser has to open some of its links, because the app has no
    /// link for them.
    pub fn has_web_only_links(&self) -> bool {
        let mut shapes = self.shapes.iter();
        self.app.is_some() && shapes.any(|shape| matches!(shape.into, Into::Nothing))
    }

    /// Whether a link needs the identity of a workspace, which only the app
    /// knows.
    pub fn has_workspaces(&self) -> bool {
        let mut shapes = self.shapes.iter();
        shapes.any(|shape| matches!(shape.into, Into::Link(link) if link.contains(WORKSPACE)))
    }

    /// The link that the service's own app gets for a web link. With `only`
    /// the app takes the links of one workspace.
    pub fn own_link(
        &self,
        link: &Link,
        workspaces: &Workspaces,
        only: Option<&Workspace>,
    ) -> Result<Link, Refused> {
        let shape = self.shape(link).ok_or(Refused::NoLink)?;
        let app = self.app.ok_or(Refused::NoLink)?;
        let workspace = if self.has_workspaces() {
            shape.workspace(link, workspaces, only)?
        } else {
            None
        };
        shape
            .fill(link, app.scheme, workspace)
            .ok_or(Refused::NoLink)
    }

    fn shape(&self, link: &Link) -> Option<&'static Shape> {
        if !link.is_web() {
            return None;
        }
        let host = link.host()?;
        let url = link.url();
        self.shapes
            .iter()
            .find(|shape| {
                shape.hosts.include(host)
                    && shape.parts(url).is_some()
                    && shape.needs.iter().all(|name| match *name {
                        "#" => url.fragment().is_some_and(|text| !text.is_empty()),
                        name => parameter(url, name).is_some(),
                    })
            })
            .filter(|shape| !matches!(shape.into, Into::Other))
    }
}

/// Stands in the form of a link for the identity of the workspace.
const WORKSPACE: &str = "{signed-in}";

/// The workspace whose address begins the host of a link. An address with more
/// parts, such as `acme.enterprise.slack.com`, belongs to an organization, and
/// the app keeps those in another way.
fn workspace_of<'a>(link: &Link, workspaces: &'a [Workspace]) -> Option<&'a Workspace> {
    let (domain, rest) = link.host()?.split_once('.')?;
    if rest.split('.').count() != 2 {
        return None;
    }
    let mut matching = workspaces
        .iter()
        .filter(|workspace| workspace.domain.eq_ignore_ascii_case(domain));
    let first = matching.next()?;
    // A changed list can contain two identities for the same domain.
    // The order of display names cannot decide which of them gets the link.
    matching.all(|other| other.id == first.id).then_some(first)
}

impl Shape {
    /// Resolve a workspace once, before filtering for a particular one or
    /// building a deep link. A canvas has both a host name and a team in
    /// its path. They must agree even if both workspaces are signed in.
    fn workspace<'a>(
        &self,
        link: &Link,
        workspaces: &'a Workspaces,
        only: Option<&Workspace>,
    ) -> Result<Option<&'a Workspace>, Refused> {
        let parts = self.parts(link.url()).ok_or(Refused::NoLink)?;
        let team = parts
            .into_iter()
            .find_map(|(name, value)| (name == "team").then_some(value));
        let found = if matches!(self.into, Into::Link(form) if form.contains(WORKSPACE)) {
            let listed = workspaces.listed().map_err(Refused::Unknown)?;
            let named = workspace_of(link, listed).ok_or(Refused::NotSignedIn)?;
            if team.is_some_and(|id| id != named.id) {
                return Err(Refused::OtherWorkspace);
            }
            Some(named)
        } else if let Some(id) = team {
            // A client link includes the identity. Without a list it can
            // stand on its own. A known empty list means the user signed out.
            let found = workspaces.find(id);
            if found.is_none() && matches!(workspaces, Workspaces::Known(_)) {
                return Err(Refused::NotSignedIn);
            }
            found
        } else {
            None
        };
        if let Some(wanted) = only
            && found.is_none_or(|workspace| workspace.id != wanted.id)
        {
            return Err(Refused::OtherWorkspace);
        }
        Ok(found)
    }

    /// What the names of the path stand for in this link. `None` when the
    /// path is another one.
    fn parts<'a>(&self, url: &'a Url) -> Option<Vec<(&'static str, &'a str)>> {
        let mut parts = Vec::new();
        let mut path = url.path().trim_start_matches('/');
        let pattern = self.path.trim_start_matches('/');
        if pattern.is_empty() {
            return path.is_empty().then_some(parts);
        }
        for wanted in pattern.split('/') {
            if let Some(name) = variable(wanted).and_then(|name| name.strip_suffix("...")) {
                parts.push((name, path));
                return Some(parts);
            }
            let (part, rest) = path.split_once('/').unwrap_or((path, ""));
            parts.extend(fits(wanted, part)?);
            path = rest;
        }
        path.is_empty().then_some(parts)
    }

    /// The link for the app.
    fn fill(&self, link: &Link, scheme: &str, workspace: Option<&Workspace>) -> Option<Link> {
        let url = link.url();
        let text = match self.into {
            Into::Nothing | Into::Other => return None,
            Into::Scheme => format!("{scheme}{}", &url[url::Position::AfterScheme..]),
            Into::Link(template) => {
                let parts = self.parts(url)?;
                let part = |name: &str| parts.iter().find(|(part, _)| *part == name);
                fill(template, &|name| {
                    match name {
                        // Its own escapes are part of the value.
                        "url" => return Some(Value::Whole(url.as_str())),
                        "query" => {
                            let query = url.query().filter(|query| !query.is_empty());
                            return query.map(Value::Query);
                        }
                        "host" => return link.host().map(Value::Path),
                        "signed-in" => {
                            return workspace.map(|workspace| Value::Escaped(&workspace.id));
                        }
                        _ => {}
                    }
                    if let Some(name) = name.strip_suffix('.').filter(|name| !name.ends_with('.')) {
                        return part(name).map(|(_, value)| Value::Moment(value));
                    }
                    if let Some(name) = name.strip_prefix('?') {
                        return parameter(url, name).map(Value::Query);
                    }
                    match name.strip_suffix("...") {
                        Some(name) => part(name).map(|(_, value)| Value::Path(value)),
                        None => part(name).map(|(_, value)| Value::Escaped(value)),
                    }
                })?
            }
        };
        Link::parse(&text).ok()
    }
}

/// The name between the braces.
fn variable(part: &str) -> Option<&str> {
    part.strip_prefix('{')?.strip_suffix('}')
}

/// Compares one part of the path. Returns the name and the text it stands
/// for, or nothing for a part of fixed letters.
fn fits<'a>(wanted: &'static str, part: &'a str) -> Option<Option<(&'static str, &'a str)>> {
    let Some(at) = wanted.find('{') else {
        return wanted.eq_ignore_ascii_case(part).then_some(None);
    };
    let (start, name) = wanted.split_at(at);
    let part = part
        .get(..start.len())
        .filter(|found| found.eq_ignore_ascii_case(start))
        .map(|_| &part[start.len()..])
        .filter(|part| !part.is_empty())?;
    let name = variable(name)?;
    let Some((name, kind)) = name.split_once(':') else {
        return Some(Some((name, part)));
    };
    is_kind(kind, part).then_some(Some((name, part)))
}

/// Whether a part of a path is of a kind. Services tell their pages apart by
/// the form of an identifier.
fn is_kind(kind: &str, part: &str) -> bool {
    let mut bytes = part.bytes();
    match kind {
        "digits" => bytes.all(|byte| byte.is_ascii_digit()),
        // The identities of posts count the milliseconds since 1970 in their
        // upper bits.
        "post" => part.len() >= 15 && bytes.all(|byte| byte.is_ascii_digit()),
        // Seconds since 1970 and six digits more.
        "moment" => part.len() == 16 && bytes.all(|byte| byte.is_ascii_digit()),
        "word" => bytes.all(|byte| byte.is_ascii_alphanumeric()),
        // A Slack workspace starts with T. Enterprise organizations start with E.
        "slack-team" => part.len() > 1 && part.starts_with('T') && is_kind("capitals", part),
        "capitals" => bytes.all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit()),
        "account" => {
            part.len() >= 4
                && part.starts_with(|first: char| first.is_ascii_alphabetic())
                && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        }
        // `en` or `pt-br`.
        "language" => {
            matches!(part.len(), 2 | 5)
                && part
                    .split('-')
                    .all(|part| part.len() == 2 && part.bytes().all(|b| b.is_ascii_alphabetic()))
        }
        // A title and an identifier of 32 digits.
        "ends-in-hex" => part
            .len()
            .checked_sub(32)
            .and_then(|at| part.get(at..))
            .is_some_and(|id| id.bytes().all(|byte| byte.is_ascii_hexdigit())),
        words => words.split('|').any(|word| word.eq_ignore_ascii_case(part)),
    }
}

/// The value of a query parameter as it stands in the link.
fn parameter<'a>(url: &'a Url, name: &str) -> Option<&'a str> {
    url.query()?
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(found, value)| *found == name && !value.is_empty())
        .map(|(_, value)| value)
}

/// A value from the web link.
enum Value<'a> {
    /// The value of a query parameter. It can be one again as it stands.
    Query(&'a str),
    /// The rest of the path, with its slashes.
    Path(&'a str),
    /// One part of the path. Everything in it that has a meaning is escaped.
    Escaped(&'a str),
    /// A link that becomes a value itself.
    Whole(&'a str),
    /// Digits, the last six of them behind a point.
    Moment(&'a str),
}

/// Puts the values into a template. A value cannot add a parameter: what has
/// a meaning at its new place is escaped.
fn fill<'a>(template: &str, value: &dyn Fn(&str) -> Option<Value<'a>>) -> Option<String> {
    fill_from(template, false, value)
}

/// `in_query` tells whether the template stands behind a question mark.
fn fill_from<'a>(
    template: &str,
    in_query: bool,
    value: &dyn Fn(&str) -> Option<Value<'a>>,
) -> Option<String> {
    let mut text = String::with_capacity(template.len() + 32);
    let mut rest = template;
    while let Some(at) = rest.find(['{', '[']) {
        text.push_str(&rest[..at]);
        let is_optional = rest[at..].starts_with('[');
        let end = at + rest[at..].find(if is_optional { ']' } else { '}' })?;
        let inside = &rest[at + 1..end];
        let in_query = in_query || text.contains('?');
        if is_optional {
            text.push_str(&fill_from(inside, in_query, value).unwrap_or_default());
        } else {
            match (value(inside)?, in_query) {
                (Value::Query(value), true) | (Value::Path(value), false) => text.push_str(value),
                (Value::Moment(digits), _) => {
                    let (seconds, rest) = digits.split_at_checked(digits.len().checked_sub(6)?)?;
                    text.extend([seconds, ".", rest]);
                }
                (Value::Whole(value), _) => {
                    text.extend(percent_encode(value.as_bytes(), ESCAPED));
                }
                (Value::Query(value) | Value::Path(value) | Value::Escaped(value), _) => {
                    let value = percent_decode_str(value).collect::<Vec<u8>>();
                    text.extend(percent_encode(&value, ESCAPED));
                }
            }
        }
        rest = &rest[end + 1..];
    }
    text.push_str(rest);
    Some(text)
}

/// Everything but letters, digits and the four characters that never have a
/// meaning in a link.
const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

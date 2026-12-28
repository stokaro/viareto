//! A link on its way through Viareto, and the form rules compare.
//!
//! A link keeps the text it arrived with, so a link no stage changes reaches
//! the browser byte for byte. Beside the text it has the parsed address by
//! the URL standard, the one browsers follow.

use crate::{say, word};
use std::borrow::Cow;
use std::fmt;

use percent_encoding::percent_decode_str;
use url::{Host, Url};

/// The scheme of Viareto's own commands. A link with it is never routed.
pub const OWN_SCHEME: &str = "viareto";

/// Schemes that run code or show data in the page that opens them. No app
/// hands them to a browser, so a link with one is refused.
const REFUSED_SCHEMES: &[&str] = &["about", "blob", "data", "javascript", "vbscript"];

/// A link that parses, with the text it arrived with.
#[derive(Clone, Eq, Hash, PartialEq)]
pub struct Link {
    text: String,
    url: Url,
}

/// Why a text is not a link Viareto opens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkError {
    Empty,
    /// The text does not parse as an absolute address.
    NotALink(String),
    /// The scheme must not be handed to a browser.
    RefusedScheme(String),
}

impl fmt::Display for LinkError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Empty => formatter.write_str(word!("link-no-text")),
            LinkError::NotALink(why) => formatter.write_str(&say!("link-invalid", why = why)),
            LinkError::RefusedScheme(scheme) => {
                formatter.write_str(&say!("link-refused-scheme", scheme = scheme))
            }
        }
    }
}

impl std::error::Error for LinkError {}

impl Link {
    /// Reads a link. Space around it is dropped. A text with control
    /// characters inside is replaced by its standard form, which has none.
    pub fn parse(text: &str) -> Result<Link, LinkError> {
        let text = text.trim_matches(|c: char| c.is_whitespace() || c.is_control());
        if text.is_empty() {
            return Err(LinkError::Empty);
        }
        // The drive of a path on Windows, and not a scheme.
        if starts_with_drive(text) {
            return Err(LinkError::NotALink(say!("link-file-path")));
        }
        let url = Url::parse(text).map_err(|error| LinkError::NotALink(error.to_string()))?;
        if REFUSED_SCHEMES.contains(&url.scheme()) {
            return Err(LinkError::RefusedScheme(url.scheme().to_owned()));
        }
        let text = if text.contains(|c: char| c.is_control()) {
            url.to_string()
        } else {
            text.to_owned()
        };
        Ok(Link { text, url })
    }

    /// The link of a parsed address, for a stage that built a new one.
    pub fn from_url(url: Url) -> Result<Link, LinkError> {
        if REFUSED_SCHEMES.contains(&url.scheme()) {
            return Err(LinkError::RefusedScheme(url.scheme().to_owned()));
        }
        Ok(Link {
            text: url.to_string(),
            url,
        })
    }

    /// Reads what the system passes to a program that opens links: a link, or
    /// the full path of a file.
    pub fn from_argument(text: &str) -> Result<Link, LinkError> {
        let path = std::path::Path::new(text);
        if path.is_absolute()
            && let Ok(url) = Url::from_file_path(path)
        {
            return Link::from_url(url);
        }
        Link::parse(text)
    }

    /// The text a browser gets.
    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn url(&self) -> &Url {
        &self.url
    }

    /// An http or https link. Only these are unwrapped, expanded, cleaned and
    /// upgraded.
    pub fn is_web(&self) -> bool {
        matches!(self.url.scheme(), "http" | "https")
    }

    /// A link to a local file.
    pub fn is_file(&self) -> bool {
        self.url.scheme() == "file"
    }

    /// One of Viareto's own commands.
    pub fn is_own(&self) -> bool {
        self.url.scheme() == OWN_SCHEME
    }

    /// The host without trailing dots, in its ASCII form.
    pub fn host(&self) -> Option<&str> {
        self.url
            .host_str()
            .map(|host| host.trim_end_matches('.'))
            .filter(|host| !host.is_empty())
    }
}

impl fmt::Display for Link {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl fmt::Debug for Link {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Link({})", self.text)
    }
}

impl serde::Serialize for Link {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text)
    }
}

impl<'de> serde::Deserialize<'de> for Link {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Link, D::Error> {
        let text = <Cow<'_, str>>::deserialize(deserializer)?;
        Link::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// A link in the form rules compare: without the scheme, user name, password
/// and a leading `www.`. `docs/rules.md` describes it for users.
///
/// An internationalized link has two spellings, and a rule may use either.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Comparable {
    host: Option<String>,
    port: Option<u16>,
    /// The host in its ASCII form and the rest percent-encoded, as a browser
    /// sends it.
    ascii: String,
    /// The host and the rest in readable characters, when that differs.
    unicode: Option<String>,
}

impl Comparable {
    pub fn new(link: &Link) -> Comparable {
        let url = link.url();
        let rest = uppercase_escapes(&url[url::Position::BeforePath..]);
        let host = link.host().map(|host| strip_www(host).to_owned());
        let port = url.port();
        let readable = if link.is_file() {
            Cow::Owned(decode_path(&rest))
        } else {
            decode_readable(&rest)
        };
        let Some(host) = host else {
            return Comparable {
                host: None,
                port: None,
                unicode: (readable != rest).then(|| readable.into_owned()),
                ascii: rest.into_owned(),
            };
        };
        let suffix = port.map_or_else(String::new, |port| format!(":{port}"));
        let ascii = format!("{host}{suffix}{rest}");
        let (readable_host, _) = idna::domain_to_unicode(&host);
        let unicode = format!("{readable_host}{suffix}{readable}");
        Comparable {
            host: Some(host),
            port,
            unicode: (unicode != ascii).then_some(unicode),
            ascii,
        }
    }

    /// The host in lowercase ASCII, without a leading `www.`.
    pub fn host(&self) -> Option<&str> {
        self.host.as_deref()
    }

    /// The port, when it is not the scheme's own.
    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// The spelling with an ASCII host and percent-encoding.
    pub fn ascii(&self) -> &str {
        &self.ascii
    }

    /// The spelling with readable characters. The same as [`Self::ascii`]
    /// for most links.
    pub fn unicode(&self) -> &str {
        self.unicode.as_deref().unwrap_or(&self.ascii)
    }
}

/// A host as a rule names it: `example.com`, `localhost:3000` or an address.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HostPattern {
    host: String,
    port: Option<u16>,
}

impl HostPattern {
    /// Reads a host the way a user may write it: with a scheme, `www.`, `*.`
    /// or a path, which are dropped.
    pub fn parse(text: &str) -> Option<HostPattern> {
        let text = text.trim();
        let text = text.split_once("://").map_or(text, |(_, rest)| rest);
        let text = text.strip_prefix("*.").unwrap_or(text);
        let end = text.find(['/', '?', '#']).unwrap_or(text.len());
        let authority = &text[..end];
        if authority.is_empty()
            || authority.contains(['@', '%'])
            || authority.contains(char::is_whitespace)
        {
            return None;
        }
        // The parser drops port 80 of an http address, so the port is read
        // from the text.
        let url = Url::parse(&format!("http://{authority}/")).ok()?;
        let port = match authority.rsplit_once(':') {
            Some((_, digits)) if !authority.ends_with(']') => Some(digits.parse().ok()?),
            _ => None,
        };
        let host = match url.host()? {
            Host::Domain(domain) => strip_www(domain.trim_end_matches('.')).to_owned(),
            Host::Ipv4(address) => address.to_string(),
            Host::Ipv6(address) => format!("[{address}]"),
        };
        (!host.is_empty()).then_some(HostPattern { host, port })
    }

    pub fn host(&self) -> &str {
        &self.host
    }

    pub fn port(&self) -> Option<u16> {
        self.port
    }

    /// Whether every link on the other host is on this domain.
    pub fn contains(&self, other: &HostPattern) -> bool {
        is_below(&other.host, &self.host) && self.takes_port_of(other)
    }

    /// Whether every link on the other host is on this one.
    pub fn takes_all_of(&self, other: &HostPattern) -> bool {
        self.host == other.host && self.takes_port_of(other)
    }

    /// Whether a link can be on both, each with the hosts below it.
    pub fn meets(&self, other: &HostPattern) -> bool {
        let is_port_fine = match (self.port, other.port) {
            (Some(own), Some(other)) => own == other,
            _ => true,
        };
        is_port_fine && (is_below(&self.host, &other.host) || is_below(&other.host, &self.host))
    }

    fn takes_port_of(&self, other: &HostPattern) -> bool {
        self.port.is_none() || self.port == other.port
    }

    /// Whether the link is on exactly this host.
    pub fn is_host_of(&self, link: &Comparable, scheme: &str) -> bool {
        link.host() == Some(&self.host) && self.port_fits(link, scheme)
    }

    /// Whether the link is on this domain or one below it.
    pub fn is_domain_of(&self, link: &Comparable, scheme: &str) -> bool {
        let below = link.host().is_some_and(|host| is_below(host, &self.host));
        below && self.port_fits(link, scheme)
    }

    fn port_fits(&self, link: &Comparable, scheme: &str) -> bool {
        let Some(port) = self.port else {
            return true;
        };
        let default = match scheme {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        };
        link.port().or(default) == Some(port)
    }
}

/// Whether the host is the domain or below it.
fn is_below(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|start| start.is_empty() || start.ends_with('.'))
}

/// Text a rule looks for in a link, in both spellings of [`Comparable`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TextPattern {
    ascii: String,
    unicode: String,
}

impl TextPattern {
    /// Text for the start of a link. A scheme and `www.` are dropped, as they
    /// are from the link. `None` when nothing is left to compare.
    pub fn prefix(text: &str) -> Option<TextPattern> {
        let text = text.trim();
        if let Some(path) = windows_path(text) {
            return TextPattern::any(&path);
        }
        let text = match text.split_once("://") {
            Some((scheme, rest)) if is_scheme(scheme) => rest,
            _ => text,
        };
        TextPattern::any(strip_www_ignoring_case(text))
    }

    /// Text for any place in a link.
    pub fn any(text: &str) -> Option<TextPattern> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let ascii = uppercase_escapes(&encode_non_ascii(text)).to_lowercase();
        let unicode = decode_readable(&ascii).to_lowercase();
        Some(TextPattern { ascii, unicode })
    }

    /// The host at the start of the text, when a path after it shows where
    /// the host ends.
    pub fn site(&self) -> Option<HostPattern> {
        let (host, _) = self.unicode.split_once('/')?;
        HostPattern::parse(host)
    }

    /// The text in readable characters.
    pub fn unicode(&self) -> &str {
        &self.unicode
    }

    /// Whether every link that starts with the other text starts with this one.
    pub fn is_start_of(&self, other: &TextPattern) -> bool {
        other.ascii.starts_with(&self.ascii) && other.unicode.starts_with(&self.unicode)
    }

    pub fn starts(&self, link: &Comparable) -> bool {
        starts_ignoring_case(link.ascii(), &self.ascii)
            || starts_ignoring_case(link.unicode(), &self.unicode)
    }

    pub fn occurs(&self, link: &Comparable) -> bool {
        link.ascii().to_lowercase().contains(&self.ascii)
            || link.unicode().to_lowercase().contains(&self.unicode)
    }
}

fn starts_with_drive(text: &str) -> bool {
    matches!(text.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic())
}

/// A path as Windows writes it, in the form that a file link has: `/C:/a` for
/// `C:\a`, and `server/a` for `\\server\a`.
fn windows_path(text: &str) -> Option<String> {
    let path = text.replace('\\', "/");
    if starts_with_drive(text) && path[2..].starts_with('/') {
        return Some(format!("/{path}"));
    }
    text.starts_with(r"\\").then(|| path[2..].to_owned())
}

/// `lowercase` is already in lowercase.
fn starts_ignoring_case(text: &str, lowercase: &str) -> bool {
    let mut text = text.chars().flat_map(char::to_lowercase);
    lowercase.chars().all(|c| text.next() == Some(c))
}

fn is_scheme(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes.next().is_some_and(|byte| byte.is_ascii_alphabetic())
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
}

/// Drops every leading `www.` that leaves a name with a dot, so the result
/// has none left to drop.
fn strip_www(mut host: &str) -> &str {
    while let Some(rest) = host
        .strip_prefix("www.")
        .filter(|rest| rest.contains('.') && !rest.starts_with('.'))
    {
        host = rest;
    }
    host
}

/// The text without what [`Comparable`] leaves out at the start of a link: the
/// scheme and `www.`.
pub fn without_start(text: &str) -> &str {
    let rest = match text.split_once("://") {
        Some((scheme, rest)) if scheme.is_empty() || is_scheme(scheme) => rest,
        _ => text,
    };
    strip_www_ignoring_case(rest)
}

/// The same for text a user typed, where the host may end anywhere.
fn strip_www_ignoring_case(mut text: &str) -> &str {
    while text
        .get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("www."))
    {
        text = &text[4..];
    }
    text
}

/// Writes the letters of percent escapes in uppercase, because both cases
/// mean the same.
fn uppercase_escapes(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    let needs = (0..bytes.len()).any(|at| {
        escape_at(bytes, at).is_some() && bytes[at + 1..at + 3].iter().any(u8::is_ascii_lowercase)
    });
    if !needs {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('%') {
        out.push_str(&rest[..at]);
        if escape_at(rest.as_bytes(), at).is_some() {
            out.push_str(&rest[at..at + 3].to_ascii_uppercase());
            rest = &rest[at + 3..];
        } else {
            out.push('%');
            rest = &rest[at + 1..];
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// The byte a percent escape at this position stands for.
fn escape_at(bytes: &[u8], at: usize) -> Option<u8> {
    let digit = |byte: u8| char::from(byte).to_digit(16);
    if *bytes.get(at)? != b'%' {
        return None;
    }
    let value = digit(*bytes.get(at + 1)?)? * 16 + digit(*bytes.get(at + 2)?)?;
    u8::try_from(value).ok()
}

/// Percent-encodes spaces and characters outside ASCII, as a browser does
/// in a path.
fn encode_non_ascii(text: &str) -> Cow<'_, str> {
    if text.bytes().all(|byte| byte.is_ascii() && byte != b' ') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len() * 2);
    for byte in text.bytes() {
        if byte.is_ascii() && byte != b' ' {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    Cow::Owned(out)
}

/// The address of a file with the characters that its path has. Only spaces
/// stay escaped, as they are in a [`TextPattern`].
fn decode_path(address: &str) -> String {
    let end = address.find(['?', '#']).unwrap_or(address.len());
    let (path, rest) = address.split_at(end);
    let path = percent_decode_str(path).decode_utf8_lossy();
    path.replace(' ', "%20") + rest
}

/// Turns escapes of characters outside ASCII into the characters. Escapes of
/// ASCII stay, because `%2F` and `/` do not mean the same in a link.
fn decode_readable(text: &str) -> Cow<'_, str> {
    let bytes = text.as_bytes();
    if !(0..bytes.len()).any(|at| escape_at(bytes, at).is_some_and(|byte| !byte.is_ascii())) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < bytes.len() {
        let mut run = Vec::new();
        let mut end = at;
        while let Some(byte) = escape_at(bytes, end).filter(|byte| !byte.is_ascii()) {
            run.push(byte);
            end += 3;
        }
        if run.is_empty() {
            let step = text[at..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&text[at..at + step]);
            at += step;
            continue;
        }
        for chunk in run.utf8_chunks() {
            out.push_str(chunk.valid());
            for byte in chunk.invalid() {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
        at = end;
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comparable(text: &str) -> Comparable {
        Comparable::new(&Link::parse(text).unwrap())
    }

    #[test]
    fn a_link_keeps_the_text_it_arrived_with() {
        for text in [
            "https://example.com",
            "HTTPS://Example.COM/a b",
            "https://example.com/?q=a+b&c=%7e",
            "https://example.com/\"quoted\"/$(id)/`x`",
            "mailto:someone@example.com",
        ] {
            assert_eq!(Link::parse(text).unwrap().as_str(), text);
        }
    }

    #[test]
    fn space_and_control_characters_do_not_reach_a_browser() {
        assert_eq!(
            Link::parse(" \n https://example.com/ \r\n")
                .unwrap()
                .as_str(),
            "https://example.com/"
        );
        assert_eq!(
            Link::parse("https://example.com/a\n--flag")
                .unwrap()
                .as_str(),
            "https://example.com/a--flag"
        );
    }

    #[test]
    fn text_that_is_not_a_link_is_refused() {
        for text in [
            "--new-window",
            "-P",
            "example.com",
            "a b",
            "/etc/passwd",
            r"C:\page.html",
            "c:/page.html",
            "C:page.html",
        ] {
            assert!(
                matches!(Link::parse(text), Err(LinkError::NotALink(_))),
                "{text}"
            );
        }
        assert_eq!(Link::parse("  "), Err(LinkError::Empty));
        assert_eq!(
            Link::parse("javascript:alert(1)"),
            Err(LinkError::RefusedScheme("javascript".to_owned()))
        );
    }

    #[test]
    fn the_compared_form_has_no_scheme_www_or_credentials() {
        for (text, expected) in [
            (
                "https://www.Example.com/Path?q=1#f",
                "example.com/Path?q=1#f",
            ),
            ("http://example.com", "example.com/"),
            ("https://example.com.:8443/a", "example.com:8443/a"),
            ("https://example.com:443/a", "example.com/a"),
            ("https://www.www.example.com/", "example.com/"),
            ("https://www.com/", "www.com/"),
            ("https://trusted.com@evil.example/", "evil.example/"),
            ("https://example.com/%c3%bc%2f", "example.com/%C3%BC%2F"),
            ("mailto:a@example.com", "a@example.com"),
            ("file:///Users/me/page.html", "/Users/me/page.html"),
            ("http://[2001:DB8::1]/x", "[2001:db8::1]/x"),
        ] {
            assert_eq!(comparable(text).ascii(), expected, "{text}");
        }
    }

    #[test]
    fn an_internationalized_link_has_a_readable_form() {
        let link = comparable("https://www.bücher.example/größe/%2F");
        assert_eq!(link.ascii(), "xn--bcher-kva.example/gr%C3%B6%C3%9Fe/%2F");
        assert_eq!(link.unicode(), "bücher.example/größe/%2F");
        assert_eq!(
            comparable("https://a.example/%FF%C3%BC").unicode(),
            "a.example/%FFü"
        );
        assert_eq!(comparable("https://a.example/x").unicode(), "a.example/x");
    }

    /// A small deterministic generator: the property needs many links, not
    /// random ones.
    fn generated_links() -> impl Iterator<Item = String> {
        const PARTS: &[&str] = &[
            "www.",
            "WWW.",
            "a",
            "B",
            "example",
            ".com",
            ".",
            "bücher",
            "xn--bcher-kva",
            "/",
            "//",
            "?",
            "#",
            "%c3%bc",
            "%C3",
            "%2f",
            "%",
            "ß",
            " ",
            ":8080",
            ":443",
            "@",
            "user:pw@",
            "&x=1",
            "+",
            "日本",
            "www",
        ];
        let mut state = 0x2545_F491_4F6C_DD1D_u64;
        (0..20_000).map(move |_| {
            let mut text = String::from("https://");
            for _ in 0..7 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                text.push_str(PARTS[(state % PARTS.len() as u64) as usize]);
            }
            text
        })
    }

    #[test]
    fn comparing_a_compared_form_changes_nothing() {
        let mut checked = 0;
        for text in generated_links() {
            // A host made of dots only has nothing to compare.
            let Some(link) = Link::parse(&text).ok().filter(|link| link.host().is_some()) else {
                continue;
            };
            let once = Comparable::new(&link);
            for spelling in [once.ascii(), once.unicode()] {
                let again = comparable(&format!("https://{spelling}"));
                assert_eq!(again, once, "{text} as {spelling}");
            }
            checked += 1;
        }
        assert!(checked > 1000, "only {checked} generated links parse");
    }

    #[test]
    fn a_host_is_read_the_way_users_write_it() {
        for text in [
            "example.com",
            " Example.com ",
            "www.example.com",
            "*.example.com",
            "https://example.com/path?q",
            "example.com.",
        ] {
            assert_eq!(
                HostPattern::parse(text),
                HostPattern::parse("example.com"),
                "{text}"
            );
        }
        for text in [
            "",
            "a b",
            "me@example.com",
            "https://",
            "exa%6dple.com",
            "x:port",
        ] {
            assert_eq!(HostPattern::parse(text), None, "{text}");
        }
    }

    #[test]
    fn a_port_in_a_pattern_must_fit() {
        let local = HostPattern::parse("localhost:3000").unwrap();
        assert!(local.is_host_of(&comparable("http://localhost:3000/"), "http"));
        assert!(!local.is_host_of(&comparable("http://localhost:4000/"), "http"));
        let secure = HostPattern::parse("example.com:443").unwrap();
        assert!(secure.is_host_of(&comparable("https://example.com/"), "https"));
        assert!(!secure.is_host_of(&comparable("http://example.com/"), "http"));
        let any = HostPattern::parse("example.com").unwrap();
        assert!(any.is_host_of(&comparable("https://example.com:8443/"), "https"));
    }

    #[test]
    fn text_is_found_in_either_spelling_and_case() {
        let link = comparable("https://www.bücher.example/Größe?q=1");
        for text in [
            "bücher",
            "BÜCHER.example/",
            "xn--bcher-kva",
            "gr%c3%b6%C3%9Fe",
            "größe?Q=1",
        ] {
            assert!(TextPattern::any(text).unwrap().occurs(&link), "{text}");
        }
        assert!(!TextPattern::any("buecher").unwrap().occurs(&link));
        for text in [
            "bücher.example/gr",
            "https://www.Bücher.example",
            "xn--bcher-kva.example/",
        ] {
            assert!(TextPattern::prefix(text).unwrap().starts(&link), "{text}");
        }
        assert!(!TextPattern::prefix("example").unwrap().starts(&link));
        assert_eq!(TextPattern::prefix("https://www."), None);
        assert_eq!(TextPattern::any("  "), None);
    }

    #[test]
    fn a_path_from_the_file_manager_is_a_file_link() {
        #[cfg(windows)]
        let (path, link) = (r"C:\a page.html", "file:///C:/a%20page.html");
        #[cfg(not(windows))]
        let (path, link) = ("/tmp/a page.html", "file:///tmp/a%20page.html");
        let read = |text: &str| Link::from_argument(text).map(|link| link.to_string());
        assert_eq!(read(path).as_deref(), Ok(link));
        assert_eq!(
            read("https://a.example/").as_deref(),
            Ok("https://a.example/")
        );
        assert!(read("--version").is_err());
    }
}

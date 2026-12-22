//! Takes the destination out of a redirect wrapper, without the network.
//!
//! Mail security services and social networks replace a link with one of their
//! own that carries the destination inside. Only wrappers whose link holds
//! the whole destination are here; the others need a request and belong to
//! [`super::expand`].

use base64::Engine as _;
use base64::alphabet;
use base64::engine::DecodePaddingMode;
use base64::engine::general_purpose::{GeneralPurpose, GeneralPurposeConfig};

use super::Hosts;
use crate::link::Link;

/// How often a destination may itself be a wrapper.
const MAX_LAYERS: usize = 5;

/// Where a wrapper keeps the destination.
#[derive(Clone, Copy, Debug)]
enum Place {
    /// In the first of these query parameters that holds a link.
    Parameter(&'static [&'static str]),
    /// In a query parameter, in Base64 after a prefix of this many bytes.
    Base64Parameter(&'static str, usize),
    /// The whole query is the destination.
    Query,
    /// In the first part of the path that is a percent-encoded link.
    PathPart,
    /// Between `/RU=` and the next `/` of the path.
    YahooPath,
    /// Proofpoint's second format: `-` stands for `%` and `_` for `/`.
    ProofpointV2,
    /// Proofpoint's third format: the link between `__` and `__;`, with its
    /// special characters moved behind it.
    ProofpointV3,
}

/// A service that wraps links.
#[derive(Clone, Copy, Debug)]
struct Wrapper {
    /// The name in the log.
    name: &'static str,
    hosts: Hosts,
    /// The start of the path.
    path: &'static str,
    place: Place,
    /// Where the format is documented, or when it was seen on the service
    /// itself.
    #[cfg_attr(not(test), expect(dead_code, reason = "evidence for a reader"))]
    source: &'static str,
}

const PROOFPOINT: &str =
    "https://help.proofpoint.com/Threat_Insight_Dashboard/API_Documentation/URL_Decoder_API";

const WRAPPERS: &[Wrapper] = &[
    // Mail security.
    Wrapper {
        name: "Microsoft Safe Links",
        hosts: Hosts::Below(&[
            "safelinks.protection.outlook.com",
            "safelinks.protection.office365.us",
            "safelinks.protection.outlook.cn",
        ]),
        path: "/",
        place: Place::Parameter(&["url"]),
        source: "https://learn.microsoft.com/en-us/defender-office-365/safe-links-about",
    },
    Wrapper {
        name: "Microsoft Teams Safe Links",
        hosts: Hosts::Below(&["statics.teams.cdn.office.net"]),
        path: "/evergreen-assets/safelinks/",
        place: Place::Parameter(&["url"]),
        source: "The page answered on 22 December 2026; the parameter is undocumented",
    },
    Wrapper {
        name: "Proofpoint URL Defense",
        hosts: Hosts::Below(&[
            "urldefense.proofpoint.com",
            "urldefense.com",
            "urldefense.us",
        ]),
        path: "/v3/",
        place: Place::ProofpointV3,
        source: PROOFPOINT,
    },
    Wrapper {
        name: "Proofpoint URL Defense",
        hosts: Hosts::Below(&["urldefense.proofpoint.com", "urldefense.com"]),
        path: "/v2/",
        place: Place::ProofpointV2,
        source: PROOFPOINT,
    },
    Wrapper {
        name: "Proofpoint URL Defense",
        hosts: Hosts::Below(&["urldefense.proofpoint.com"]),
        path: "/v1/",
        place: Place::Parameter(&["u"]),
        source: PROOFPOINT,
    },
    Wrapper {
        name: "Barracuda Link Protection",
        hosts: Hosts::Below(&["linkprotect.cudasvc.com"]),
        path: "/url",
        place: Place::Parameter(&["a"]),
        source: "Undocumented format of links in circulation: /url?a=<encoded link>",
    },
    Wrapper {
        name: "Cisco Secure Email",
        hosts: Hosts::Below(&["secure-web.cisco.com"]),
        path: "/",
        place: Place::PathPart,
        source: "Undocumented format of links in circulation: /<token>/<encoded link>",
    },
    Wrapper {
        name: "Sophos Email",
        hosts: Hosts::Below(&["protection.sophos.com"]),
        path: "/",
        place: Place::Base64Parameter("u", 0),
        source: "Undocumented format of links in circulation: ?u=<Base64 of the link>",
    },
    Wrapper {
        name: "Symantec Click-time Protection",
        hosts: Hosts::Below(&["clicktime.symantec.com"]),
        path: "/",
        place: Place::Parameter(&["u"]),
        source: "Undocumented format of links in circulation: ?u=<encoded link>",
    },
    Wrapper {
        name: "Trellix Email Security",
        hosts: Hosts::Below(&["protect.fireeye.com", "protect2.fireeye.com"]),
        path: "/",
        place: Place::Parameter(&["u"]),
        source: "Undocumented format of links in circulation: ?u=<encoded link>",
    },
    // Mail delivery.
    Wrapper {
        name: "Amazon SES click tracking",
        hosts: Hosts::Below(&["awstrack.me"]),
        path: "/L0/",
        place: Place::PathPart,
        source: "Undocumented format of links in circulation: /L0/<encoded link>/",
    },
    // Search engines.
    Wrapper {
        name: "Google",
        hosts: Hosts::SitesOf("google"),
        path: "/url",
        place: Place::Parameter(&["url", "q"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Bing",
        hosts: Hosts::Below(&["bing.com"]),
        path: "/ck/",
        place: Place::Base64Parameter("u", 2),
        source: "Undocumented format of result links: u=a1<Base64 of the link>",
    },
    Wrapper {
        name: "DuckDuckGo",
        hosts: Hosts::Below(&["duckduckgo.com"]),
        path: "/l/",
        place: Place::Parameter(&["uddg"]),
        source: "Undocumented format of result links: uddg=<encoded link>",
    },
    Wrapper {
        name: "Yahoo Search",
        hosts: Hosts::Below(&["search.yahoo.com"]),
        path: "/",
        place: Place::YahooPath,
        source: "Undocumented format of result links: /RU=<encoded link>/",
    },
    // Social networks and communities.
    Wrapper {
        name: "Facebook",
        hosts: Hosts::Below(&["l.facebook.com", "lm.facebook.com"]),
        path: "/l.php",
        place: Place::Parameter(&["u"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Facebook",
        hosts: Hosts::Below(&["facebook.com"]),
        path: "/flx/warn/",
        place: Place::Parameter(&["u"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Instagram",
        hosts: Hosts::Below(&["l.instagram.com"]),
        path: "/",
        place: Place::Parameter(&["u"]),
        source: "Undocumented format of outbound links: ?u=<encoded link>",
    },
    Wrapper {
        name: "Threads",
        hosts: Hosts::Below(&["l.threads.net", "l.threads.com"]),
        path: "/",
        place: Place::Parameter(&["u"]),
        source: "Undocumented format of outbound links: ?u=<encoded link>",
    },
    Wrapper {
        name: "WhatsApp",
        hosts: Hosts::Below(&["l.wl.co"]),
        path: "/l",
        place: Place::Parameter(&["u"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "LinkedIn",
        hosts: Hosts::Below(&["linkedin.com"]),
        path: "/redir/",
        place: Place::Parameter(&["url"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "LinkedIn",
        hosts: Hosts::Below(&["linkedin.com"]),
        path: "/safety/go",
        place: Place::Parameter(&["url"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "YouTube",
        hosts: Hosts::Below(&["youtube.com"]),
        path: "/redirect",
        place: Place::Parameter(&["q"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Reddit",
        hosts: Hosts::Below(&["out.reddit.com"]),
        path: "/",
        place: Place::Parameter(&["url"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Tumblr",
        hosts: Hosts::Below(&["t.umblr.com"]),
        path: "/redirect",
        place: Place::Parameter(&["z"]),
        source: "Undocumented format of outbound links: z=<encoded link>",
    },
    Wrapper {
        name: "href.li",
        hosts: Hosts::Below(&["href.li"]),
        path: "/",
        place: Place::Query,
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "DeviantArt",
        hosts: Hosts::Below(&["deviantart.com"]),
        path: "/users/outgoing",
        place: Place::Query,
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "Steam",
        hosts: Hosts::Below(&["steamcommunity.com"]),
        path: "/linkfilter/",
        place: Place::Parameter(&["u", "url"]),
        source: "Seen on 22 December 2026",
    },
    Wrapper {
        name: "VK",
        hosts: Hosts::Below(&["vk.com", "vk.ru"]),
        path: "/away.php",
        place: Place::Parameter(&["to"]),
        source: "Seen on 22 December 2026",
    },
];

/// The destination of a wrapped link, and the services that wrapped it from
/// the outside in. `None` when the link is not wrapped.
pub fn unwrap(link: &Link) -> Option<(Link, Vec<&'static str>)> {
    let mut services = Vec::new();
    let mut current: Option<Link> = None;
    while services.len() < MAX_LAYERS {
        let Some((inside, service)) = one_layer(current.as_ref().unwrap_or(link)) else {
            break;
        };
        services.push(service);
        current = Some(inside);
    }
    current.map(|link| (link, services))
}

fn one_layer(link: &Link) -> Option<(Link, &'static str)> {
    if !link.is_web() {
        return None;
    }
    let host = link.host()?;
    let path = link.url().path();
    let wrapper = WRAPPERS
        .iter()
        .find(|wrapper| wrapper.hosts.include(host) && path.starts_with(wrapper.path))?;
    let inside = wrapper.place.read(link)?;
    // Something else than a web link is not a destination: a search for the
    // word "url" also has a parameter of that name.
    let inside = Link::parse(&inside).ok().filter(Link::is_web)?;
    (inside != *link).then_some((inside, wrapper.name))
}

impl Place {
    fn read(self, link: &Link) -> Option<String> {
        let url = link.url();
        let parameter = |name: &str| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        match self {
            Place::Parameter(names) => names
                .iter()
                .filter_map(|name| parameter(name))
                .find(|value| is_web(value)),
            Place::Base64Parameter(name, skip) => {
                let value = parameter(name)?;
                decode_base64(value.get(skip..)?)
            }
            Place::Query => Some(match url.fragment() {
                // The fragment belongs to the destination: the browser never
                // sent it to the service.
                Some(fragment) => format!("{}#{fragment}", url.query()?),
                None => url.query()?.to_owned(),
            })
            .map(|query| {
                if is_web(&query) {
                    query
                } else {
                    decode_percent(&query)
                }
            }),
            Place::PathPart => url
                .path_segments()?
                .map(decode_percent)
                .find(|part| is_web(part)),
            Place::YahooPath => {
                let rest = url.path().split_once("/RU=")?.1;
                Some(decode_percent(rest.split('/').next()?))
            }
            Place::ProofpointV2 => {
                // The parameter is read as it stands: its `-` and `_` are
                // the encoding.
                let value = url
                    .query()?
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("u="))?;
                Some(decode_percent(&value.replace('-', "%").replace('_', "/")))
            }
            Place::ProofpointV3 => proofpoint_v3(link.url().as_str()),
        }
    }
}

fn is_web(text: &str) -> bool {
    let start = |scheme: &str| {
        text.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    };
    start("https://") || start("http://")
}

fn decode_percent(text: &str) -> String {
    percent_encoding::percent_decode_str(text)
        .decode_utf8_lossy()
        .into_owned()
}

/// Base64 in either alphabet, with or without padding.
fn decode_base64(text: &str) -> Option<String> {
    let bytes = decode_base64_bytes(text)?;
    String::from_utf8(bytes).ok()
}

fn decode_base64_bytes(text: &str) -> Option<Vec<u8>> {
    const ENGINE: GeneralPurpose = GeneralPurpose::new(
        &alphabet::URL_SAFE,
        GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    // `+` arrives as a space when the sender did not encode it.
    let text = text.replace(['+', ' '], "-").replace('/', "_");
    ENGINE.decode(text).ok()
}

/// Proofpoint's third format. The characters outside letters, digits and a
/// few signs are replaced by `*` in the link and listed behind it in Base64.
/// `**` and a letter stand for a run of them, whose length the letter gives.
fn proofpoint_v3(text: &str) -> Option<String> {
    const LENGTHS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let rest = text.split_once("/v3/__")?.1;
    let (wrapped, rest) = rest.split_once("__;")?;
    let hidden = decode_base64_bytes(rest.split_once('!')?.0)?;
    let hidden = String::from_utf8(hidden).ok()?;
    let mut hidden = hidden.chars();
    let mut link = String::with_capacity(wrapped.len());
    let mut wrapped = wrapped.chars().peekable();
    while let Some(c) = wrapped.next() {
        if c != '*' {
            link.push(c);
            continue;
        }
        let run = if wrapped.next_if_eq(&'*').is_some() {
            let letter = wrapped.next()?;
            LENGTHS.iter().position(|&l| char::from(l) == letter)? + 2
        } else {
            1
        };
        for _ in 0..run {
            link.push(hidden.next()?);
        }
    }
    // A mail server on the way may have merged the two slashes.
    if let Some((scheme, rest)) = link.split_once(":/")
        && !rest.starts_with('/')
    {
        return Some(format!("{scheme}://{rest}"));
    }
    Some(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unwrapped(link: &str) -> Option<String> {
        unwrap(&Link::parse(link).unwrap()).map(|(link, _)| link.to_string())
    }

    #[test]
    fn every_service_gives_the_destination() {
        const PLAIN: &str = "https://example.com/a?b=1&c=2";
        const ENCODED: &str = "https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2";
        let parameter = |start: &str| format!("{start}{ENCODED}&more=1");
        for (service, link) in [
            ("Microsoft Safe Links", parameter("https://nam02.safelinks.protection.outlook.com/?url=")),
            ("Microsoft Teams Safe Links", parameter("https://statics.teams.cdn.office.net/evergreen-assets/safelinks/1/atp-safelinks.html?url=")),
            ("Proofpoint URL Defense", parameter("https://urldefense.proofpoint.com/v1/url?u=")),
            ("Proofpoint URL Defense", "https://urldefense.proofpoint.com/v2/url?u=https-3A__example.com_a-3Fb-3D1-26c-3D2&d=DwMFAg".to_owned()),
            ("Proofpoint URL Defense", "https://urldefense.com/v3/__https://example.com/a?b=1&c=2__;!!abc!def$".to_owned()),
            ("Barracuda Link Protection", parameter("https://linkprotect.cudasvc.com/url?a=")),
            ("Cisco Secure Email", format!("https://secure-web.cisco.com/1aBcD-token/{ENCODED}")),
            ("Sophos Email", "https://eu-west-1.protection.sophos.com/?d=example.com&u=aHR0cHM6Ly9leGFtcGxlLmNvbS9hP2I9MSZjPTI=&i=x".to_owned()),
            ("Symantec Click-time Protection", parameter("https://clicktime.symantec.com/3abc/v1?u=")),
            ("Trellix Email Security", parameter("https://protect2.fireeye.com/v1/url?k=1&u=")),
            ("Amazon SES click tracking", format!("https://abc123.r.us-east-1.awstrack.me/L0/{ENCODED}/1/0100/x=1")),
            ("Google", parameter("https://www.google.com/url?q=")),
            ("Google", parameter("https://www.google.co.uk/url?sa=t&url=")),
            ("Bing", "https://www.bing.com/ck/a?!&&p=1&u=a1aHR0cHM6Ly9leGFtcGxlLmNvbS9hP2I9MSZjPTI&ntb=1".to_owned()),
            ("DuckDuckGo", parameter("https://duckduckgo.com/l/?uddg=")),
            ("Yahoo Search", format!("https://r.search.yahoo.com/_ylt=A/RV=2/RO=10/RU={ENCODED}/RK=2/RS=x")),
            ("Facebook", parameter("https://l.facebook.com/l.php?u=")),
            ("Facebook", parameter("https://www.facebook.com/flx/warn/?u=")),
            ("Instagram", parameter("https://l.instagram.com/?u=")),
            ("Threads", parameter("https://l.threads.com/?u=")),
            ("WhatsApp", parameter("https://l.wl.co/l?u=")),
            ("LinkedIn", parameter("https://www.linkedin.com/redir/redirect?url=")),
            ("LinkedIn", parameter("https://www.linkedin.com/safety/go?url=")),
            ("YouTube", parameter("https://www.youtube.com/redirect?event=video_description&q=")),
            ("Reddit", parameter("https://out.reddit.com/t3_x?url=")),
            ("Tumblr", parameter("https://t.umblr.com/redirect?z=")),
            ("href.li", format!("https://href.li/?{PLAIN}")),
            ("DeviantArt", format!("https://www.deviantart.com/users/outgoing?{PLAIN}")),
            ("Steam", parameter("https://steamcommunity.com/linkfilter/?u=")),
            ("VK", parameter("https://vk.com/away.php?to=")),
        ] {
            let (destination, services) = unwrap(&Link::parse(&link).unwrap())
                .unwrap_or_else(|| panic!("{link} is wrapped"));
            assert_eq!(destination.as_str(), PLAIN, "{link}");
            assert_eq!(services, [service], "{link}");
        }
    }

    #[test]
    fn every_wrapper_has_a_vector_and_a_source() {
        // The table above has one row per entry here, so a new entry without
        // a vector changes the count.
        assert_eq!(WRAPPERS.len(), 29);
        for wrapper in WRAPPERS {
            assert!(!wrapper.source.is_empty(), "{}", wrapper.name);
        }
    }

    #[test]
    fn proofpoints_hidden_characters_come_back() {
        // One `*` per hidden character, and `**B` for a run of three.
        assert_eq!(
            unwrapped(
                "https://urldefense.com/v3/__https://example.com/a*b**Bc__;w7zDpMO2w58!!x!y$"
            ),
            Some("https://example.com/aübäößc".to_owned())
        );
        assert_eq!(
            unwrapped("https://urldefense.com/v3/__https:/example.com/a__;!!x!y$"),
            Some("https://example.com/a".to_owned())
        );
        // More `*` than hidden characters: the link is damaged and stays.
        assert_eq!(
            unwrapped("https://urldefense.com/v3/__https://example.com/a*b__;!!x!y$"),
            None
        );
    }

    #[test]
    fn nested_wrappers_are_all_removed() {
        let inner = "https%3A%2F%2Fwww.google.com%2Furl%3Fq%3Dhttps%253A%252F%252Fexample.com%252F";
        let link = format!("https://eur01.safelinks.protection.outlook.com/?url={inner}&data=x");
        let (destination, services) = unwrap(&Link::parse(&link).unwrap()).unwrap();
        assert_eq!(destination.as_str(), "https://example.com/");
        assert_eq!(services, ["Microsoft Safe Links", "Google"]);
    }

    #[test]
    fn a_wrapper_around_itself_ends() {
        let mut link = "https://example.com/".to_owned();
        for _ in 0..8 {
            let encoded: String = url::form_urlencoded::byte_serialize(link.as_bytes()).collect();
            link = format!("https://l.instagram.com/?u={encoded}");
        }
        let (rest, services) = unwrap(&Link::parse(&link).unwrap()).unwrap();
        assert_eq!(services.len(), MAX_LAYERS);
        assert_eq!(rest.host(), Some("l.instagram.com"));
    }

    #[test]
    fn links_that_are_not_wrapped_stay() {
        for link in [
            "https://example.com/?url=https%3A%2F%2Fother.example%2F",
            "https://www.google.com/search?q=https%3A%2F%2Fexample.com%2F",
            "https://www.google.com/url?q=weather",
            "https://www.youtube.com/watch?v=abc&q=https%3A%2F%2Fexample.com",
            "https://l.facebook.com/l.php?u=javascript%3Aalert(1)",
            "https://l.facebook.com/l.php",
            "https://google.com.evil.example/url?q=https%3A%2F%2Fexample.com",
            "https://protection.sophos.com/?u=%%%",
            "https://urldefense.com/v3/broken",
            "mailto:a@example.com?url=https%3A%2F%2Fexample.com",
        ] {
            assert_eq!(unwrapped(link), None, "{link}");
        }
    }
}

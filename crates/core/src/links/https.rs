//! Upgrades a plain http link to https.

use url::Host;

use crate::link::Link;

/// Names that exist only in a local network or on the machine itself. They
/// rarely have a certificate. Sources: RFC 6761 (`localhost`, `test`), RFC
/// 6762 (`local`), RFC 8375 (`home.arpa`), ICANN's reservation of `internal`
/// of 29 July 2024; `lan` and `home` are common router defaults.
const LOCAL: &[&str] = &[
    "home",
    "home.arpa",
    "internal",
    "lan",
    "local",
    "localhost",
    "test",
];

/// The https form of an http link on the public web. A link to a local host,
/// to an address or to a port of its own stays, because nothing says that an
/// https server listens there.
pub fn upgrade(link: &Link) -> Option<Link> {
    let url = link.url();
    if url.scheme() != "http" || url.port().is_some() {
        return None;
    }
    let Host::Domain(_) = url.host()? else {
        return None;
    };
    let host = link.host()?;
    let local = !host.contains('.') || LOCAL.iter().any(|name| super::is_below(host, name));
    if local {
        return None;
    }
    // The scheme is the first four bytes in any case. A port 80 written out
    // must go, so such a link is built from the address instead.
    let text = link.as_str();
    let authority = &text[text.find("//")? + 2..];
    let end = authority
        .find(['/', '?', '#', '\\'])
        .unwrap_or(authority.len());
    if authority[..end].ends_with(":80") || authority[..end].ends_with(':') {
        let mut url = url.clone();
        url.set_scheme("https").ok()?;
        return Link::from_url(url).ok();
    }
    Link::parse(&format!("https{}", &text[4..])).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn upgraded(link: &str) -> Option<String> {
        upgrade(&Link::parse(link).unwrap()).map(|link| link.to_string())
    }

    #[test]
    fn a_public_http_link_is_upgraded_and_otherwise_kept() {
        for (link, expected) in [
            ("http://example.com", "https://example.com"),
            (
                "HTTP://example.com/a b?x=%7e#f",
                "https://example.com/a b?x=%7e#f",
            ),
            ("http://example.com:80/a", "https://example.com/a"),
        ] {
            assert_eq!(upgraded(link).as_deref(), Some(expected), "{link}");
        }
    }

    #[test]
    fn local_hosts_addresses_and_other_links_stay() {
        for link in [
            "https://example.com/",
            "http://localhost/",
            "http://app.localhost/",
            "http://printer.local/",
            "http://nas.home.arpa/",
            "http://router/",
            "http://192.168.0.1/",
            "http://8.8.8.8/",
            "http://[::1]/",
            "http://example.com:8080/",
            "file:///a.html",
            "mailto:a@example.com",
        ] {
            assert_eq!(upgraded(link), None, "{link}");
        }
    }
}

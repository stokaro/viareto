//! The endings under which people register names, such as `com` and `co.uk`.
//!
//! `docs/rules.md` says what a site is. The list is a part of the Public
//! Suffix List, see `THIRD_PARTY_NOTICES.md`.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::LazyLock;

const LIST: &str = include_str!("../../data/public_suffix_list.dat");

/// The endings in ASCII. `*.` in front stands for every name below, and `!`
/// for a name that this leaves out.
static ENDINGS: LazyLock<HashSet<Cow<'static, str>>> = LazyLock::new(|| {
    let lines = LIST.lines().map(str::trim);
    let endings = lines.filter(|line| !line.is_empty() && !line.starts_with("//"));
    endings.map(in_ascii).collect()
});

fn in_ascii(ending: &'static str) -> Cow<'static, str> {
    if ending.is_ascii() {
        return Cow::Borrowed(ending);
    }
    let (sign, name) = match ending.strip_prefix("*.") {
        Some(name) => ("*.", name),
        None => ("", ending),
    };
    let name = idna::domain_to_ascii(name).unwrap_or_default();
    Cow::Owned(format!("{sign}{name}"))
}

/// The ending of a host, when a registry has it. The host is in lowercase
/// ASCII. The ending can be the whole host.
/// <https://github.com/publicsuffix/list/wiki/Format#algorithm>
pub fn ending(host: &str) -> Option<&str> {
    let mut found = None;
    let mut rest = Some(host);
    while let Some(name) = rest {
        let below = name.split_once('.').map(|(_, below)| below);
        if ENDINGS.contains(format!("!{name}").as_str()) {
            return below;
        }
        let is_wild = below.is_some_and(|below| ENDINGS.contains(format!("*.{below}").as_str()));
        if found.is_none() && (is_wild || ENDINGS.contains(name)) {
            found = Some(name);
        }
        rest = below;
    }
    found
}

/// The name that somebody has registered: `example` for `www.example.co.uk`.
/// Nothing for an address, a name of the local network and an ending itself.
pub fn site(host: &str) -> Option<&str> {
    let names = host.strip_suffix(ending(host)?)?.strip_suffix('.')?;
    names.rsplit('.').next().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_site_is_the_name_before_its_ending() {
        for (host, expected) in [
            ("youtube.com", Some("youtube")),
            ("www.youtube.co.uk", Some("youtube")),
            ("m.youtube.de", Some("youtube")),
            ("youtube.example.com", Some("example")),
            ("notyoutube.com", Some("notyoutube")),
            ("a.b.youtube.com.au", Some("youtube")),
            ("example.city.kawasaki.jp", Some("city")),
            ("www.kawasaki.jp", None),
            ("a.b.kawasaki.jp", Some("a")),
            ("anything.ck", None),
            ("shop.anything.ck", Some("shop")),
            ("www.ck", Some("www")),
            ("xn--bcher-kva.xn--p1ai", Some("xn--bcher-kva")),
            // The customers of a company are below its site.
            ("youtube.github.io", Some("github")),
            ("com", None),
            ("co.uk", None),
            ("localhost", None),
            ("youtube.local", None),
            ("192.168.1.1", None),
            ("[::1]", None),
            ("", None),
        ] {
            assert_eq!(site(host), expected, "{host}");
        }
    }

    #[test]
    fn the_whole_list_is_there() {
        assert!(ENDINGS.len() > 6000, "{}", ENDINGS.len());
        for ending in ENDINGS.iter() {
            let name = ending.trim_start_matches(['*', '!', '.']);
            assert!(!name.is_empty() && name.is_ascii(), "{ending}");
            assert_eq!(name, name.to_lowercase(), "{ending}");
        }
        assert!(!ENDINGS.contains("github.io"));
    }
}

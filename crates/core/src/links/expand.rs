//! Follows shortened links to their destination.
//!
//! This is the only thing Viareto does on the network by itself. It asks only
//! hosts on the built-in or the user's list, one request at a time, and the
//! user can turn it off.

use std::time::Duration;

use super::is_below;
use crate::link::{HostPattern, Link};
use crate::ports::{Answer, Network, NetworkError};
use crate::say;

/// How long one server may take to answer.
pub const STEP_DEADLINE: Duration = Duration::from_secs(2);

/// How many requests one link may cause.
pub const MAX_STEPS: usize = 5;

/// Hosts whose links do nothing but redirect. Each one answered on 22
/// December 2026.
const SHORTENERS: &[&str] = &[
    // Services anyone can use.
    "bit.ly",
    "buff.ly",
    "clck.ru",
    "cutt.ly",
    "dlvr.it",
    "dub.sh",
    "goo.gl",
    "hubs.la",
    "hubs.ly",
    "ift.tt",
    "is.gd",
    "j.mp",
    "ow.ly",
    "rb.gy",
    "rebrand.ly",
    "s.id",
    "shorturl.at",
    "snip.ly",
    "t.ly",
    "tiny.cc",
    "tinyurl.com",
    "trib.al",
    "u.nu",
    "v.gd",
    "vk.cc",
    "x.gd",
    "zpr.io",
    "eepurl.com",
    // Services of one site for its own links.
    "a.co",
    "aka.ms",
    "amzn.eu",
    "amzn.to",
    "apple.co",
    "bbc.in",
    "bloom.bg",
    "chng.it",
    "cnn.it",
    "ebay.to",
    "etsy.me",
    "fb.me",
    "flip.it",
    "g.co",
    "git.io",
    "go.nature.com",
    "gofund.me",
    "ibm.co",
    "lnkd.in",
    "maps.app.goo.gl",
    "msft.it",
    "mzl.la",
    "nyti.ms",
    "on.ft.com",
    "on.soundcloud.com",
    "oreil.ly",
    "pin.it",
    "qr.ae",
    "redd.it",
    "reut.rs",
    "sforce.co",
    "spoti.fi",
    "spotify.link",
    "t.co",
    "tmblr.co",
    "vm.tiktok.com",
    "vt.tiktok.com",
    "wapo.st",
    "wp.me",
];

/// Hosts that sign a user in. A request to one could use up a token that is
/// meant for the browser, so none is made even when the user lists the host.
const SIGN_IN: &[&str] = &[
    "accounts.google.com",
    "appleid.apple.com",
    "auth0.com",
    "idmsa.apple.com",
    "login.live.com",
    "login.microsoft.com",
    "login.microsoftonline.com",
    "login.microsoftonline.us",
    "login.partner.microsoftonline.cn",
    "login.yahoo.com",
    "okta.com",
    "oktapreview.com",
    "onelogin.com",
    "signin.aws.amazon.com",
];

/// One host of the user's list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ShortHost {
    host: String,
    subdomains: bool,
}

impl ShortHost {
    /// Reads `example.com`, or `*.example.com` for the host with everything
    /// below it.
    pub fn parse(line: &str) -> Option<ShortHost> {
        let line = line.trim();
        let (name, subdomains) = match line.strip_prefix("*.") {
            Some(name) => (name, true),
            None => (line, false),
        };
        // The pattern checks the name; `www.` counts here, because a request
        // goes to exactly this host.
        HostPattern::parse(name)?;
        let url = url::Url::parse(&format!("https://{name}")).ok()?;
        let plain = url.path() == "/" && url.port().is_none() && !name.contains(['/', ':']);
        let host = url.host_str()?.trim_end_matches('.').to_owned();
        plain.then_some(ShortHost { host, subdomains })
    }

    fn includes(&self, host: &str) -> bool {
        host == self.host || (self.subdomains && is_below(host, &self.host))
    }
}

/// Reads the user's list. An error has the position of the line in the list.
pub fn parse_hosts(lines: &[String]) -> Result<Vec<ShortHost>, Vec<usize>> {
    let parsed: Vec<Option<ShortHost>> = lines.iter().map(|line| ShortHost::parse(line)).collect();
    let bad: Vec<usize> = parsed
        .iter()
        .enumerate()
        .filter_map(|(index, host)| host.is_none().then_some(index))
        .collect();
    if bad.is_empty() {
        Ok(parsed.into_iter().flatten().collect())
    } else {
        Err(bad)
    }
}

/// One request and where it led.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Step {
    pub from: Link,
    pub to: Link,
}

/// What following a link found.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Expansion {
    /// The redirects, in order. The last one has the link to go on with.
    pub steps: Vec<Step>,
    /// Why it ended before a page that is not a shortened link.
    pub error: Option<String>,
}

/// Whether a request for this link would be made at all.
pub fn is_shortened(link: &Link, more: &[ShortHost]) -> bool {
    let Some(host) = link.host().filter(|_| link.is_web()) else {
        return false;
    };
    let listed = SHORTENERS.contains(&host.strip_prefix("www.").unwrap_or(host))
        || more.iter().any(|short| short.includes(host));
    listed && link.url().path() != "/" && !SIGN_IN.iter().any(|sign_in| is_below(host, sign_in))
}

/// Follows a link as long as it stays on the lists.
pub fn expand(link: &Link, more: &[ShortHost], network: &dyn Network) -> Expansion {
    let mut expansion = Expansion::default();
    let mut current = link.clone();
    let mut asked: Vec<String> = Vec::new();
    while is_shortened(&current, more) {
        let host = current.host().unwrap_or_default().to_owned();
        // A server that sends its own http link to https is no loop.
        let same_with_https = expansion.steps.last().is_some_and(|step: &Step| {
            step.from.url().scheme() == "http"
                && current.url().scheme() == "https"
                && step.from.host() == current.host()
        });
        if asked.contains(&host) && !same_with_https {
            expansion.error = Some(say!("expand-duplicate", host = host));
            break;
        }
        if expansion.steps.len() == MAX_STEPS {
            expansion.error = Some(say!("expand-too-many", max_steps = MAX_STEPS));
            break;
        }
        asked.push(host);
        match next(&current, network) {
            Ok(Some(to)) => {
                expansion.steps.push(Step {
                    from: current,
                    to: to.clone(),
                });
                current = to;
            }
            Ok(None) => break,
            Err(error) => {
                expansion.error = Some(error);
                break;
            }
        }
    }
    expansion
}

fn next(link: &Link, network: &dyn Network) -> Result<Option<Link>, String> {
    let answer = network
        .ask(link, STEP_DEADLINE)
        .map_err(|error: NetworkError| error.to_string())?;
    let target = match answer {
        Answer::Redirect(target) => target,
        Answer::Page(html) => match meta_refresh(&html) {
            Some(target) => target,
            None => return Ok(None),
        },
    };
    // A redirect may be relative to the link it answers.
    let target = link.url().join(target.trim()).map_err(|error| {
        say!(
            "expand-invalid",
            target = format!("{target:?}"),
            error = error.to_string()
        )
    })?;
    let target = Link::from_url(target).map_err(|error| error.to_string())?;
    if !target.is_web() {
        return Err(say!("expand-scheme", scheme = target.url().scheme()));
    }
    Ok((target != *link).then_some(target))
}

/// The address in `<meta http-equiv="refresh" content="0; url=…">`.
fn meta_refresh(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut from = 0;
    while let Some(start) = lower[from..].find("<meta").map(|at| from + at) {
        let end = start + lower[start..].find('>')?;
        from = end;
        let tag = &html[start..end];
        let is_refresh =
            attribute(tag, "http-equiv").is_some_and(|value| value.eq_ignore_ascii_case("refresh"));
        if !is_refresh {
            continue;
        }
        let content = attribute(tag, "content")?;
        let (_, rest) = content.split_once([';', ','])?;
        let rest = rest.trim_start();
        let url = match rest.get(..3) {
            Some(name) if name.eq_ignore_ascii_case("url") => {
                rest[3..].trim_start().strip_prefix('=')?.trim_start()
            }
            _ => rest,
        };
        let url = url.trim_matches(['\'', '"', ' ']);
        return (!url.is_empty()).then(|| url.replace("&amp;", "&"));
    }
    None
}

/// The value of an attribute in the text of a tag.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    loop {
        let at = from + lower[from..].find(name)?;
        from = at + name.len();
        let starts_word = lower[..at].ends_with(|c: char| c.is_ascii_whitespace() || c == '"');
        let Some(value) = tag[from..].trim_start().strip_prefix('=') else {
            continue;
        };
        if !starts_word {
            continue;
        }
        let value = value.trim_start();
        return Some(match value.chars().next() {
            Some(quote @ ('"' | '\'')) => {
                let value = &value[1..];
                &value[..value.find(quote).unwrap_or(value.len())]
            }
            _ => value.split_ascii_whitespace().next().unwrap_or(""),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeSystem;

    fn link(text: &str) -> Link {
        Link::parse(text).unwrap()
    }

    fn end(expansion: &Expansion) -> Option<&str> {
        expansion.steps.last().map(|step| step.to.as_str())
    }

    #[test]
    fn a_chain_of_short_links_is_followed_to_the_first_other_host() {
        let system = FakeSystem::default();
        system.redirect("https://t.co/a", "https://bit.ly/b");
        system.redirect("https://bit.ly/b", "https://example.com/page");
        system.redirect("https://example.com/page", "https://example.com/other");
        let expansion = expand(&link("https://t.co/a"), &[], &system);
        assert_eq!(end(&expansion), Some("https://example.com/page"));
        assert_eq!(expansion.steps.len(), 2);
        assert_eq!(expansion.error, None);
        assert_eq!(
            *system.asked.borrow(),
            ["https://t.co/a", "https://bit.ly/b"]
        );
    }

    #[test]
    fn only_listed_hosts_are_asked() {
        let system = FakeSystem::default();
        for text in [
            "https://example.com/a",
            "https://notbit.ly/a",
            "https://bit.ly/",
            "https://bit.ly.evil.example/a",
            "mailto:a@bit.ly",
            "file:///bit.ly/a",
        ] {
            assert_eq!(
                expand(&link(text), &[], &system),
                Expansion::default(),
                "{text}"
            );
        }
        assert!(system.asked.borrow().is_empty());
    }

    #[test]
    fn the_users_hosts_are_asked_too() {
        let system = FakeSystem::default();
        system.redirect("https://s.example/a", "https://example.com/");
        system.redirect("https://x.go.example/a", "https://example.com/");
        let more = parse_hosts(&["s.example".to_owned(), "*.go.example".to_owned()]).unwrap();
        for text in ["https://s.example/a", "https://x.go.example/a"] {
            assert_eq!(
                end(&expand(&link(text), &more, &system)),
                Some("https://example.com/")
            );
        }
        assert!(!is_shortened(&link("https://x.s.example/a"), &more));
    }

    #[test]
    fn a_bad_line_of_the_list_is_named() {
        let lines = [
            "ok.example",
            "",
            "https://a.example/x",
            "b.example:80",
            "*.c.example",
        ]
        .map(str::to_owned);
        assert_eq!(parse_hosts(&lines), Err(vec![1, 2, 3]));
    }

    #[test]
    fn a_loop_and_a_long_chain_end() {
        let system = FakeSystem::default();
        system.redirect("https://t.co/a", "https://bit.ly/b");
        system.redirect("https://bit.ly/b", "https://t.co/c");
        let expansion = expand(&link("https://t.co/a"), &[], &system);
        assert_eq!(end(&expansion), Some("https://t.co/c"));
        assert_eq!(expansion.error.as_deref(), Some("t.co appears twice"));

        let more = parse_hosts(&["*.s.example".to_owned()]).unwrap();
        for step in 0..10 {
            system.redirect(
                &format!("https://h{step}.s.example/a"),
                &format!("https://h{}.s.example/a", step + 1),
            );
        }
        system.asked.borrow_mut().clear();
        let expansion = expand(&link("https://h0.s.example/a"), &more, &system);
        assert_eq!(expansion.steps.len(), MAX_STEPS);
        assert_eq!(system.asked.borrow().len(), MAX_STEPS);
        assert!(expansion.error.is_some());
    }

    #[test]
    fn an_upgrade_to_https_on_the_same_host_is_no_loop() {
        let system = FakeSystem::default();
        system.redirect("http://bit.ly/a", "https://bit.ly/a");
        system.redirect("https://bit.ly/a", "https://example.com/");
        let expansion = expand(&link("http://bit.ly/a"), &[], &system);
        assert_eq!(end(&expansion), Some("https://example.com/"));
        assert_eq!(expansion.error, None);
    }

    #[test]
    fn a_failure_keeps_what_was_found() {
        let system = FakeSystem::default();
        system.redirect("https://t.co/a", "https://bit.ly/b");
        system
            .answers
            .borrow_mut()
            .insert("https://bit.ly/b".to_owned(), Err(NetworkError::TimedOut));
        let expansion = expand(&link("https://t.co/a"), &[], &system);
        assert_eq!(end(&expansion), Some("https://bit.ly/b"));
        assert!(expansion.error.unwrap().contains("did not answer in time"));
    }

    #[test]
    fn sign_in_pages_are_never_asked() {
        let system = FakeSystem::default();
        system.redirect(
            "https://aka.ms/x",
            "https://login.microsoftonline.com/a?code=1",
        );
        let more = parse_hosts(&["*.microsoftonline.com".to_owned()]).unwrap();
        let expansion = expand(&link("https://aka.ms/x"), &more, &system);
        assert_eq!(
            end(&expansion),
            Some("https://login.microsoftonline.com/a?code=1")
        );
        assert_eq!(system.asked.borrow().len(), 1);
    }

    #[test]
    fn a_redirect_to_something_else_than_a_web_link_is_refused() {
        let system = FakeSystem::default();
        for target in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "viareto:open?url=x",
            "http://",
        ] {
            system.redirect("https://bit.ly/a", target);
            let expansion = expand(&link("https://bit.ly/a"), &[], &system);
            assert_eq!(expansion.steps, [], "{target}");
            assert!(expansion.error.is_some(), "{target}");
        }
    }

    #[test]
    fn relative_redirects_and_refresh_pages_are_understood() {
        let system = FakeSystem::default();
        let page = |html: &str| {
            system.answers.borrow_mut().insert(
                "https://t.co/a".to_owned(),
                Ok(Answer::Page(html.to_owned())),
            );
            end(&expand(&link("https://t.co/a"), &[], &system)).map(str::to_owned)
        };
        for html in [
            r#"<head><META http-equiv="refresh" content="0;URL=https://example.com/?a=1&amp;b=2"></head>"#,
            r"<meta charset=utf-8><meta content='0; url=https://example.com/?a=1&b=2' http-equiv=refresh>",
            r#"<meta http-equiv="Refresh" content="3, 'https://example.com/?a=1&b=2'">"#,
        ] {
            assert_eq!(
                page(html).as_deref(),
                Some("https://example.com/?a=1&b=2"),
                "{html}"
            );
        }
        for html in [
            "",
            "<p>hello</p>",
            r#"<meta http-equiv="refresh" content="30">"#,
            "<meta",
            r#"<meta name="refresh" content="0;url=https://example.com/">"#,
        ] {
            assert_eq!(page(html), None, "{html}");
        }
        system.redirect("https://git.io/a", "/b");
        // The answer stays on a host that was already asked.
        let expansion = expand(&link("https://git.io/a"), &[], &system);
        assert_eq!(end(&expansion), Some("https://git.io/b"));
    }
}

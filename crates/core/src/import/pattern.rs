//! Turns the link patterns of other routers into conditions of Viareto.
//!
//! The others compare the whole link. Viareto compares it without its scheme,
//! the user name and a leading `www.`, see `docs/rules.md`. So a pattern loses
//! these parts here, and one that is about nothing else cannot be kept.

use regex_syntax::escape;

use crate::link::HostPattern;
use crate::rules::MatcherKind;

/// A condition, with what the user should know about it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Fit {
    pub kind: MatcherKind,
    pub value: String,
    /// The pattern of the other router, when the value is hard to read.
    pub was: Option<String>,
    pub note: Option<String>,
}

impl Fit {
    pub fn new(kind: MatcherKind, value: impl Into<String>) -> Fit {
        Fit {
            kind,
            value: value.into(),
            was: None,
            note: None,
        }
    }

    fn with(self, note: String) -> Fit {
        Fit {
            note: Some(note),
            ..self
        }
    }
}

/// A pattern without an equal condition.
fn rewritten(pattern: &str, value: String) -> Fit {
    Fit {
        kind: MatcherKind::Regex,
        value,
        was: Some(pattern.to_owned()),
        note: Some(format!(
            "Viareto has no condition like “{pattern}”, so it became a regular expression."
        )),
    }
}

/// The note for a pattern about the hosts below a domain. Viareto drops `www.`
/// and could not tell `www.a.example` from `a.example`.
fn with_domain(host: &str) -> String {
    format!("It is about the hosts below {host}. In Viareto it takes {host} itself too.")
}

fn strip_www(text: &str) -> &str {
    text.strip_prefix("www.").unwrap_or(text)
}

/// Whether the text is a plain host, with or without a port.
fn is_host(text: &str) -> bool {
    let is_plain = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | ':');
    text.chars().all(is_plain) && !text.starts_with('.') && HostPattern::parse(text).is_some()
}

/// Checks the part before `://`, in which `*` stands for any text.
fn check_scheme(scheme: &str) -> Result<(), String> {
    let is_like = |name: &str| {
        let (start, end) = scheme.split_once('*').unwrap_or((scheme, ""));
        let has_star = scheme.contains('*');
        let fits = name.starts_with(start) && name[start.len()..].ends_with(end);
        fits && (has_star || name.len() == scheme.len())
    };
    if scheme.is_empty() || is_like("http") || is_like("https") {
        return Ok(());
    }
    Err(format!(
        "it is about links that begin with {scheme}:, and Viareto gets only web links"
    ))
}

/// A pattern of Finicky, in which `*` stands for any text. It is about the
/// whole link, and one without a scheme fits every scheme.
pub fn wildcard(pattern: &str) -> Result<Fit, String> {
    let pattern = pattern.trim();
    if pattern.is_empty() {
        return Err("the pattern is empty".to_owned());
    }
    let (scheme, rest) = pattern
        .split_once("://")
        .map_or((None, pattern), |(scheme, rest)| (Some(scheme), rest));
    if let Some(scheme) = scheme {
        check_scheme(scheme)?;
    } else if let Some((scheme, _)) = rest.split_once(':')
        && ["mailto", "tel", "sms", "data"].contains(&scheme)
    {
        check_scheme(scheme)?;
    }
    if !pattern.replace("\\*", "").contains('*') {
        if scheme.is_none() {
            return Err(
                "it has no scheme and no *, and Finicky compares such a pattern with the whole \
                 link, so it never matched"
                    .to_owned(),
            );
        }
        let rest = strip_www(rest).replace("\\*", "*");
        // Finicky sees the link with the slash that ends a host.
        let slash = if rest.contains('/') { "" } else { "/" };
        let value = format!("^{}{slash}$", escape(&rest));
        return Ok(rewritten(pattern, value));
    }
    let rest = strip_www(rest);
    let is_plain = |text: &str| !text.contains('*') && !text.contains('\\');
    let end = rest.strip_suffix('*');
    // `*text*` is text at any place.
    if let Some(inner) = end.and_then(|text| text.strip_prefix('*'))
        && is_plain(inner)
        && !inner.is_empty()
        && !inner.starts_with('.')
    {
        return Ok(Fit::new(MatcherKind::Contains, strip_www(inner)));
    }
    if let Some(start) = end.filter(|text| is_plain(text)) {
        if start.is_empty() {
            return Err("it matches every link, and a rule needs a condition".to_owned());
        }
        return Ok(match start.strip_suffix('/') {
            Some(host) if is_host(host) => Fit::new(MatcherKind::Hostname, host),
            _ => Fit::new(MatcherKind::Prefix, start),
        });
    }
    if let Some(host) = rest
        .strip_prefix("*.")
        .and_then(|rest| rest.strip_suffix("/*"))
        && is_host(host)
    {
        return Ok(Fit::new(MatcherKind::Domain, host).with(with_domain(host)));
    }
    let parts = rest.split("\\*").map(|part| {
        let texts = part.split('*').map(escape);
        texts.collect::<Vec<_>>().join(".*")
    });
    let value = parts.collect::<Vec<_>>().join("\\*");
    // `*.a.example` fits `www.a.example`, which has no `www.` here.
    let value = match value.strip_prefix(".*\\.") {
        Some(rest) => format!("^(?:.*\\.)?{rest}$"),
        None => format!("^{value}$"),
    };
    Ok(rewritten(pattern, value))
}

/// A pattern of Browsers: `[scheme://]host[/path][?query][#fragment]` with
/// `*` for one part and `**` for any number of parts. Case does not matter.
pub fn glob(pattern: &str) -> Result<Fit, String> {
    let pattern = pattern.trim();
    let (scheme, rest) = pattern.split_once("://").unwrap_or(("*", pattern));
    check_scheme(&scheme.to_lowercase())?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, "*"));
    let (rest, query) = rest.split_once('?').unwrap_or((rest, "**"));
    let at = rest.find('/').unwrap_or(rest.len());
    let (host, path) = (
        &rest[..at],
        if at == rest.len() { "/**" } else { &rest[at..] },
    );
    if host.is_empty() {
        return Err("it has no host".to_owned());
    }
    if host.contains(':') {
        return Err("Browsers compares the host without its port, so it never matched".to_owned());
    }
    let is_free = |text: &str| text.chars().all(|c| c == '*');
    let takes_rest = query == "**" && is_free(fragment) && !fragment.is_empty();
    let host = strip_www(host);
    if takes_rest && path == "/**" {
        if is_host(host) {
            return Ok(Fit::new(MatcherKind::Hostname, host));
        }
        if let Some(domain) = host.strip_prefix("**.").filter(|host| is_host(host)) {
            return Ok(Fit::new(MatcherKind::Domain, domain));
        }
    }
    if takes_rest
        && is_host(host)
        && let Some(folder) = path.strip_suffix("**")
        && folder.ends_with('/')
        && !folder.contains(['*', '?', '[', '{', '\\'])
    {
        return Ok(Fit::new(MatcherKind::Prefix, format!("{host}{folder}")));
    }
    // A part that can be empty can be missing too.
    let after = |sign: &str, text: &str, separator: Option<char>| {
        let own = parts(text, separator)?;
        Ok::<_, String>(if text.is_empty() {
            String::new()
        } else if is_free(text) {
            format!("(?:{sign}{own})?")
        } else {
            format!("{sign}{own}")
        })
    };
    // `*.a.example` fits `www.a.example`, which has no `www.` here.
    let host = match host.strip_prefix("*.") {
        Some(rest) => format!("(?:[^./:]+\\.)?{}", parts(rest, Some('.'))?),
        None => parts(host, Some('.'))?,
    };
    let value = format!(
        "(?i)^{host}(?::\\d+)?{}{}{}$",
        parts(path, Some('/'))?,
        after("\\?", query, Some('&'))?,
        after("#", fragment, None)?,
    );
    Ok(rewritten(pattern, value))
}

/// The expression for a glob whose parts end at the separator.
fn parts(glob: &str, separator: Option<char>) -> Result<String, String> {
    let (one, any) = match separator {
        // Neither the path nor the query goes on after these.
        Some('/') => ("[^/?#]", "[^?#]"),
        Some('&') => ("[^&#]", "[^#]"),
        Some('.') => ("[^./:?#]", "[^/:?#]"),
        _ => (".", "."),
    };
    let sign = separator
        .map(|c| escape(&c.to_string()))
        .unwrap_or_default();
    let mut text = String::new();
    let mut rest = glob;
    let mut before = None;
    while let Some(next) = rest.chars().next() {
        let is_start = before.is_none() || before == separator;
        rest = &rest[next.len_utf8()..];
        match next {
            '*' if rest.starts_with('*') && separator.is_some() && is_start => {
                rest = rest.trim_start_matches('*');
                match separator.and_then(|c| rest.strip_prefix(c)) {
                    // Any number of whole parts, or none.
                    Some(after) => {
                        text.push_str(&format!("(?:{any}*{sign})?"));
                        rest = after;
                        before = separator;
                        continue;
                    }
                    None => text.push_str(&format!("{any}*")),
                }
            }
            '*' => {
                rest = rest.trim_start_matches('*');
                text.push_str(&format!("{one}*"));
            }
            '?' => text.push_str(one),
            '[' => {
                let end = rest.char_indices().skip(1).find(|(_, c)| *c == ']');
                let (end, _) = end.ok_or("it has a [ without its other half")?;
                let class = &rest[..end];
                let (not, class) = match class.strip_prefix(['!', '^']) {
                    Some(class) => ("^", class),
                    None => ("", class),
                };
                let class = class.replace('\\', "\\\\").replace('[', "\\[");
                text.push_str(&format!("[{not}{class}]"));
                rest = &rest[end + 1..];
            }
            '{' => {
                let end = rest.find('}').ok_or("it has a { without its other half")?;
                let choices = rest[..end].split(',').map(|part| parts(part, separator));
                let choices: Vec<String> = choices.collect::<Result<_, _>>()?;
                text.push_str(&format!("(?:{})", choices.join("|")));
                rest = &rest[end + 1..];
            }
            '\\' => {
                let next = rest.chars().next().ok_or("it ends with a \\")?;
                rest = &rest[next.len_utf8()..];
                text.push_str(&escape(&next.to_string()));
            }
            next => text.push_str(&escape(&next.to_string())),
        }
        before = Some(next);
    }
    Ok(text)
}

/// A regular expression for the whole link. Its beginning can say what the
/// scheme is and that `www.` may be there, and Viareto drops both.
pub fn expression(source: &str, flags: &str) -> Result<Fit, String> {
    const SCHEMES: [&str; 12] = [
        "https?://",
        "http(s)?://",
        "http(s?)://",
        "(https?)://",
        "(?:https?)://",
        "(http|https)://",
        "(?:http|https)://",
        "https://",
        "http://",
        ".*://",
        "\\w+://",
        "[a-z]+://",
    ];
    const WWW: [&str; 6] = [
        "(www\\.)?",
        "(?:www\\.)?",
        "(www.)?",
        "(?:www.)?",
        "www\\.",
        "www.",
    ];
    let source = source.replace("\\/", "/");
    let (anchor, mut rest) = match source.strip_prefix('^') {
        Some(rest) => ("^", rest),
        None => ("", source.as_str()),
    };
    let mut start = anchor;
    if let Some(after) = SCHEMES.iter().find_map(|text| rest.strip_prefix(text)) {
        rest = after;
        // After a scheme comes the host, so this is the beginning.
        start = "^";
    } else if anchor.is_empty() && rest.starts_with("://") {
        rest = &rest[3..];
        start = "^";
    } else if !anchor.is_empty() && !rest.starts_with(".*") {
        return Err(format!(
            "/{source}/ begins with another part of the scheme than Viareto can leave out"
        ));
    }
    if let Some(after) = WWW.iter().find_map(|text| rest.strip_prefix(text)) {
        rest = after;
    }
    if rest.is_empty() {
        return Err(format!("/{source}/ is only about the scheme"));
    }
    if rest.contains("://") || rest.contains("http") {
        return Err(format!(
            "/{source}/ looks at the scheme, and Viareto compares a link without it"
        ));
    }
    let mut options: String = flags.chars().filter(|flag| "ims".contains(*flag)).collect();
    if !options.is_empty() {
        options = format!("(?{options})");
    }
    // The hosts below a domain, of which `www.` is one that Viareto drops.
    let below = [".*\\.", ".+\\."];
    let below = below.iter().find_map(|text| rest.strip_prefix(text));
    let value = match below.filter(|_| start == "^") {
        Some(rest) => format!("{options}^(?:.*\\.)?{rest}"),
        None => format!("{options}{start}{rest}"),
    };
    let fit = Fit::new(MatcherKind::Regex, value);
    Ok(
        if start == anchor && rest.len() == source.len() - anchor.len() {
            fit
        } else {
            fit.with("Viareto compares a link without its scheme and www., so the expression begins after them.".to_owned())
        },
    )
}

/// The host or its end, as BrowserPicker compares it.
pub fn host(text: &str) -> Result<Fit, String> {
    let text = text.trim();
    let host = strip_www(text.trim_start_matches('.'));
    if !is_host(host) {
        return Err(format!("“{text}” is not a host"));
    }
    let fit = Fit::new(MatcherKind::Domain, host);
    Ok(if text.starts_with('.') {
        fit.with(with_domain(host))
    } else {
        fit
    })
}

/// The beginning of the whole link.
pub fn prefix(text: &str) -> Result<Fit, String> {
    let text = text.trim();
    let rest = match text.split_once("://") {
        Some((scheme, rest)) => {
            check_scheme(&scheme.to_lowercase())?;
            strip_www(rest)
        }
        None if "https://".starts_with(text) => "",
        // Without a scheme it is the beginning of no link.
        None => return Err(format!("no link begins with “{text}”")),
    };
    if rest.is_empty() {
        return Err("it matches every link, and a rule needs a condition".to_owned());
    }
    Ok(Fit::new(MatcherKind::Prefix, rest))
}

/// Text at any place in the whole link.
pub fn contains(text: &str) -> Result<Fit, String> {
    let text = text.trim();
    if let Some((_, rest)) = text.split_once("://") {
        let fit = prefix(&format!("https://{rest}"))?;
        return Ok(fit.with(format!(
            "Viareto compares a link without its scheme, so “{text}” is now the beginning of it."
        )));
    }
    if text.is_empty() || "https:".contains(text) {
        return Err(format!("“{text}” is only about the scheme"));
    }
    Ok(Fit::new(MatcherKind::Contains, strip_www(text)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::Link;
    use crate::request::{Channel, Source};
    use crate::rules::{Matcher, Rule, Rules, Subject};
    use crate::target::Target;

    /// Whether a condition matches a link, by the matcher of the application.
    fn fits(fit: &Fit, link: &str) -> bool {
        let mut rule = Rule::new("a", "a", Target::Prompt);
        rule.matchers = vec![Matcher::new(fit.kind.clone(), &[&fit.value])];
        assert_eq!(rule.problems(), [], "{fit:?}");
        let link = Link::parse(link).unwrap();
        let source = Source::Unknown(String::new());
        let rules = Rules::compile(std::slice::from_ref(&rule));
        let subject = Subject::new(&link, &source, Channel::Click);
        rules.explain(&subject).next().unwrap().1.is_ok()
    }

    fn check(fit: Result<Fit, String>, kind: MatcherKind, value: &str, yes: &[&str], no: &[&str]) {
        let fit = fit.unwrap();
        assert_eq!((&fit.kind, fit.value.as_str()), (&kind, value));
        for link in yes {
            assert!(fits(&fit, link), "{link} for {fit:?}");
        }
        for link in no {
            assert!(!fits(&fit, link), "{link} for {fit:?}");
        }
    }

    #[test]
    fn patterns_of_finicky_match_the_same_links() {
        use MatcherKind::{Contains, Domain, Hostname, Prefix, Regex};
        let yes = ["https://a.example/", "http://a.example/x?y=1#z"];
        for pattern in [
            "a.example/*",
            "https://a.example/*",
            "http*://www.a.example/*",
        ] {
            let no = ["https://b.a.example/", "https://a.example.org/"];
            check(wildcard(pattern), Hostname, "a.example", &yes, &no);
        }
        check(
            wildcard("a.example*"),
            Prefix,
            "a.example",
            &["https://a.example/", "https://a.example.org/"],
            &["https://b.a.example/"],
        );
        check(
            wildcard("https://a.example/team/*"),
            Prefix,
            "a.example/team/",
            &["https://a.example/team/", "https://www.a.example/team/1"],
            &["https://a.example/teams"],
        );
        check(
            wildcard("*.a.example/*"),
            Domain,
            "a.example",
            &["https://b.a.example/", "https://c.b.a.example/x"],
            &["https://ba.example/"],
        );
        check(
            wildcard("*meet*"),
            Contains,
            "meet",
            &["https://a.example/meet", "https://meet.example/"],
            &["https://a.example/"],
        );
        check(
            wildcard("https://a.example/page"),
            Regex,
            r"^a\.example/page$",
            &["https://a.example/page"],
            &["https://a.example/page/", "https://a.example/page?x=1"],
        );
        check(
            wildcard("https://a.example"),
            Regex,
            r"^a\.example/$",
            &["https://a.example/"],
            &["https://a.example/x"],
        );
        check(
            wildcard("https://a.example/*/pull/*"),
            Regex,
            r"^a\.example/.*/pull/.*$",
            &["https://a.example/x/y/pull/7"],
            &["https://a.example/x/issues/7"],
        );
        check(
            wildcard("*.a.example/x*"),
            Regex,
            r"^(?:.*\.)?a\.example/x.*$",
            &["https://b.a.example/xy", "https://www.a.example/x"],
            &["https://b.a.example/y"],
        );
        check(
            wildcard(r"a.example/\**"),
            Regex,
            r"^a\.example/\*.*$",
            &["https://a.example/*x"],
            &["https://a.example/x"],
        );
        for (pattern, why) in [
            ("", "empty"),
            ("a.example", "never matched"),
            ("*", "every link"),
            ("https://*", "every link"),
            ("zoommtg://*", "zoommtg:"),
            ("mailto:*", "mailto:"),
        ] {
            let error = wildcard(pattern).unwrap_err();
            assert!(error.contains(why), "{pattern}: {error}");
        }
    }

    #[test]
    fn patterns_of_browsers_match_the_same_links() {
        use MatcherKind::{Domain, Hostname, Prefix, Regex};
        for pattern in ["a.example", "a.example/**", "https://www.a.example/**?**#*"] {
            check(
                glob(pattern),
                Hostname,
                "a.example",
                &["https://a.example/", "https://a.example/x/y?z=1&a=2#b"],
                &["https://b.a.example/", "https://a.example.org/"],
            );
        }
        check(
            glob("**.a.example"),
            Domain,
            "a.example",
            &["https://a.example/", "https://c.b.a.example/x"],
            &["https://ba.example/"],
        );
        check(
            glob("a.example/Team/**"),
            Prefix,
            "a.example/Team/",
            &["https://a.example/team/", "https://a.example/team/x/y?z"],
            &["https://a.example/teams"],
        );
        let one = r"(?i)^(?:[^./:]+\.)?a\.example(?::\d+)?/[^?#]*(?:\?[^#]*)?(?:#.*)?$";
        check(
            glob("*.a.example"),
            Regex,
            one,
            &["https://b.a.example/x", "https://B.a.example:8080/?y#z"],
            &["https://c.b.a.example/", "https://ba.example/"],
        );
        check(
            glob("a.example/x/*?tab=*"),
            Regex,
            r"(?i)^a\.example(?::\d+)?/x/[^/?#]*\?tab=[^&#]*(?:#.*)?$",
            &[
                "https://a.example/x/1?tab=2",
                "https://a.example/x/1?tab=2#z",
            ],
            &[
                "https://a.example/x/1/2?tab=2",
                "https://a.example/x/1?tab=2&b=3",
            ],
        );
        check(
            glob("a.{example,test}/x[0-9]/**/z"),
            Regex,
            r"(?i)^a\.(?:example|test)(?::\d+)?/x[0-9]/(?:[^?#]*/)?z(?:\?[^#]*)?(?:#.*)?$",
            &["https://a.test/x1/z", "https://a.example/x1/2/3/z?q"],
            &["https://a.test/xa/z", "https://a.test/x1/y"],
        );
        for (pattern, why) in [
            ("ftp://a.example", "ftp:"),
            ("https:///x", "no host"),
            ("localhost:3000", "port"),
            ("a.example/[x", "["),
            ("a.example/{x", "{"),
        ] {
            let error = glob(pattern).unwrap_err();
            assert!(error.contains(why), "{pattern}: {error}");
        }
    }

    #[test]
    fn an_expression_begins_after_the_scheme() {
        use MatcherKind::Regex;
        for source in [
            r"^https?:\/\/(www\.)?a\.example\/",
            r"^https://www\.a\.example/",
            r"https?://a\.example/",
            r"://a\.example/",
        ] {
            check(
                expression(source, ""),
                Regex,
                r"^a\.example/",
                &["https://a.example/x", "http://www.a.example/"],
                &["https://b.example/?u=a.example/"],
            );
        }
        check(
            expression(r"A\.example\/\d+", "gi"),
            Regex,
            r"(?i)A\.example/\d+",
            &["https://b.a.example/7"],
            &["https://a.example/x"],
        );
        check(
            expression(r"^https?:\/\/.*\.a\.example\/", ""),
            Regex,
            r"^(?:.*\.)?a\.example/",
            &["https://b.a.example/", "https://www.a.example/"],
            &["https://ba.example/"],
        );
        assert_eq!(expression(r"a\.example", "").unwrap().note, None);
        assert!(expression(r"^https:\/\/a", "").unwrap().note.is_some());
        for source in [
            r"^https?:\/\/",
            "^(ftp|gopher):",
            r"^https://a|^https://b",
            "^http$",
        ] {
            assert!(expression(source, "").is_err(), "{source}");
        }
    }

    #[test]
    fn texts_of_browser_picker_match_the_same_links() {
        use MatcherKind::{Contains, Domain, Prefix};
        let yes = ["https://a.example/", "https://b.a.example/"];
        check(
            host("a.example"),
            Domain,
            "a.example",
            &yes,
            &["https://ba.example/"],
        );
        assert!(host(".a.example").unwrap().note.is_some());
        assert!(host("a b").is_err());
        check(
            prefix("https://a.example/x"),
            Prefix,
            "a.example/x",
            &["https://a.example/xy"],
            &["https://a.example/y"],
        );
        for text in ["https://", "http", "a.example", "ftp://a.example"] {
            assert!(prefix(text).is_err(), "{text}");
        }
        check(
            contains("/wiki/"),
            Contains,
            "/wiki/",
            &["https://a.example/wiki/x"],
            &yes,
        );
        check(
            contains("https://a.example/"),
            Prefix,
            "a.example/",
            &yes[..1],
            &yes[1..],
        );
        assert!(contains("https").is_err() && contains(" ").is_err());
    }
}

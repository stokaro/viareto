//! What the user copied: the link to open in it, and its tidier form.

use crate::link::Link;
use crate::links::{clean, music};
use crate::settings;

/// The first link in a copied text.
///
/// A link in the middle of a text needs its scheme or `www.`. A text that is
/// nothing but an address may leave the scheme out, when it cannot be taken
/// for something else, such as the name of a file.
pub fn link_in(text: &str) -> Option<Link> {
    let text = text.trim();
    alone(text).or_else(|| links(text).next())
}

/// Every link in a selected text, each one once.
pub fn links_in(text: &str) -> Vec<Link> {
    let text = text.trim();
    if let Some(link) = alone(text) {
        return vec![link];
    }
    let mut found = Vec::new();
    for link in links(text) {
        if !found.contains(&link) {
            found.push(link);
        }
    }
    found
}

/// The link that is the whole text.
fn alone(text: &str) -> Option<Link> {
    if is_one_word(text) && !text.contains(['<', '>', '"']) {
        if web_start(text) == Some(0) {
            // Copied on its own, so a dot at the end belongs to it.
            return web(text);
        }
        return with_other_scheme(text);
    }
    None
}

/// The links between the words of a text.
fn links(text: &str) -> impl Iterator<Item = Link> {
    let is_alone = is_one_word(text);
    text.split(|letter: char| letter.is_whitespace() || matches!(letter, '<' | '>' | '"'))
        .filter_map(move |word| {
            if let Some(start) = web_start(word) {
                return web(without_end(&word[start..]));
            }
            let word =
                without_end(word.trim_start_matches(['(', '[', '{', '\'', '*', '“', '„', '«']));
            let has_www = word
                .get(..4)
                .is_some_and(|start| start.eq_ignore_ascii_case("www."));
            (is_alone || has_www)
                .then(|| without_scheme(word))
                .flatten()
        })
}

fn is_one_word(text: &str) -> bool {
    !text.is_empty() && !text.contains(char::is_whitespace)
}

/// Where `http://` or `https://` begins.
fn web_start(text: &str) -> Option<usize> {
    let text = text.to_ascii_lowercase();
    ["https://", "http://"]
        .iter()
        .filter_map(|scheme| text.find(scheme))
        .min()
}

fn web(text: &str) -> Option<Link> {
    Link::parse(text)
        .ok()
        .filter(|link| link.is_web() && link.host().is_some())
}

/// A link such as `zoommtg://…`. `name:value` can be anything.
fn with_other_scheme(text: &str) -> Option<Link> {
    let (_, rest) = text.split_once("://")?;
    let link = Link::parse(text).ok()?;
    (!rest.is_empty() && !link.is_web() && !link.is_file() && !link.is_own()).then_some(link)
}

/// Takes off what belongs to the sentence around a link and not to the link.
fn without_end(mut word: &str) -> &str {
    if let Some((link, _)) = word.split_once("](") {
        word = link;
    }
    while let Some(last) = word.chars().next_back() {
        let opening = match last {
            ')' => Some('('),
            ']' => Some('['),
            '}' => Some('{'),
            _ => None,
        };
        let belongs_to_text = match opening {
            // `…/Rust_(language)` has both.
            Some(opening) => word.matches(last).count() > word.matches(opening).count(),
            None => matches!(
                last,
                '.' | ','
                    | ';'
                    | ':'
                    | '!'
                    | '?'
                    | '\''
                    | '*'
                    | '…'
                    | '”'
                    | '“'
                    | '’'
                    | '»'
                    | '。'
                    | '，'
                    | '、'
                    | '！'
                    | '？'
                    | '）'
                    | '】'
                    | '」'
                    | '』'
            ),
        };
        if !belongs_to_text {
            break;
        }
        word = &word[..word.len() - last.len_utf8()];
    }
    word
}

/// Domains that are common at the end of an address without a scheme.
const DOMAINS: &[&str] = &[
    "app", "biz", "blog", "cloud", "com", "dev", "edu", "gov", "info", "int", "mil", "net", "news",
    "online", "org", "page", "shop", "site", "store", "tech", "wiki", "xyz",
];

/// The domains of countries.
const COUNTRIES: &str = " ac ad ae af ag ai al am ao aq ar as at au aw ax az ba bb bd be bf bg bh \
    bi bj bm bn bo br bs bt bw by bz ca cc cd cf cg ch ci ck cl cm cn co cr cu cv cw cx cy cz de \
    dj dk dm do dz ec ee eg er es et eu fi fj fk fm fo fr ga gb gd ge gf gg gh gi gl gm gn gp gq \
    gr gs gt gu gw gy hk hm hn hr ht hu id ie il im in io iq ir is it je jm jo jp ke kg kh ki km \
    kn kp kr kw ky kz la lb lc li lk lr ls lt lu lv ly ma mc md me mg mh mk ml mm mn mo mp mq mr \
    ms mt mu mv mw mx my mz na nc ne nf ng ni nl no np nr nu nz om pa pe pf pg ph pk pl pm pn pr \
    ps pt pw py qa re ro rs ru rw sa sb sc sd se sg sh si sj sk sl sm sn so sr ss st su sv sx sy \
    sz tc td tf tg th tj tk tl tm tn to tr tt tv tw tz ua ug uk us uy uz va vc ve vg vi vn vu wf \
    ws ye yt za zm zw ";

/// Those of them that are more often the end of a file's name.
const FILES: &[&str] = &[
    "ai", "am", "bz", "cc", "in", "la", "md", "mk", "ml", "mm", "pl", "pm", "ps", "py", "rs", "sh",
    "so", "tf",
];

/// An address the way people write it, such as `example.com/page` or
/// `localhost:3000`.
fn without_scheme(text: &str) -> Option<Link> {
    let end = text.find(['/', '?', '#']).unwrap_or(text.len());
    let (authority, rest) = text.split_at(end);
    // `me@example.com` is a mail address.
    if authority.contains(['@', '%', '\\']) {
        return None;
    }
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port)) => (host, Some(port.parse::<u16>().ok()?)),
        None => (authority, None),
    };
    let host = host.to_lowercase();
    let has_more = port.is_some() || rest.starts_with('/');
    let is_address = host.parse::<std::net::Ipv4Addr>().is_ok();
    if host == "localhost" || is_address {
        // `10.0.0.1` alone can be the number of a version.
        return has_more.then(|| web(&format!("http://{text}"))).flatten();
    }
    let labels: Vec<&str> = host.split('.').collect();
    let is_label = |label: &&str| {
        !label.is_empty()
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|letter| letter.is_alphanumeric() || letter == '-')
    };
    if labels.len() < 2 || !labels.iter().all(is_label) {
        return None;
    }
    let last = labels[labels.len() - 1];
    let has_www = labels[0] == "www" && labels.len() > 2;
    let is_country = last.len() == 2 && COUNTRIES.contains(&format!(" {last} "));
    let is_domain = is_country || last.starts_with("xn--") || DOMAINS.contains(&last);
    let is_clear = has_www || has_more || !FILES.contains(&last);
    (is_domain && is_clear)
        .then(|| web(&format!("https://{text}")))
        .flatten()
}

/// What the copied text becomes with the user's options. `None` when it stays
/// as it is. Only a text that is one link and nothing else is changed.
pub fn tidy(text: &str, options: &settings::Clipboard) -> Option<String> {
    let copied = text.trim();
    if !is_one_word(copied) {
        return None;
    }
    let new = if options.mail
        && let Some(address) = mail_address(copied)
    {
        address
    } else {
        tidy_link(copied, options)?
    };
    // The space around it stays.
    Some(text.replacen(copied, &new, 1))
}

fn tidy_link(copied: &str, options: &settings::Clipboard) -> Option<String> {
    let mut link = web(copied)?;
    let mut has_changed = false;
    if options.clean
        && let Some(cleaned) = clean::clean(&link)
    {
        link = cleaned.link;
        has_changed = true;
    }
    if options.music
        && let Some(shared) = music::share(&link)
    {
        link = shared;
        has_changed = true;
    }
    has_changed.then(|| link.to_string())
}

/// The addresses of a `mailto:` link, without the subject and the rest.
fn mail_address(copied: &str) -> Option<String> {
    let scheme = copied.get(..7)?;
    if !scheme.eq_ignore_ascii_case("mailto:") {
        return None;
    }
    let addresses = copied[7..].split('?').next()?;
    let addresses = percent_encoding::percent_decode_str(addresses)
        .decode_utf8()
        .ok()?;
    let is_address = |address: &str| {
        let address = address.trim();
        !address.contains(|letter: char| letter.is_control())
            && matches!(address.split_once('@'), Some((name, host)) if !name.is_empty() && !host.is_empty())
    };
    addresses
        .split(',')
        .all(is_address)
        .then(|| addresses.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Option<String> {
        link_in(text).map(|link| link.to_string())
    }

    #[test]
    fn the_first_link_of_a_text_is_found() {
        for (text, expected) in [
            ("https://a.example/", "https://a.example/"),
            ("  https://a.example/b.\n", "https://a.example/b."),
            ("HTTPS://A.example/b", "HTTPS://A.example/b"),
            (
                "See https://a.example/b. Then http://c.example",
                "https://a.example/b",
            ),
            ("(https://a.example/b)", "https://a.example/b"),
            (
                "at https://a.example/Rust_(language), or",
                "https://a.example/Rust_(language)",
            ),
            (
                "[a link](https://a.example/b?c=1&d=2)!",
                "https://a.example/b?c=1&d=2",
            ),
            (
                "[https://a.example](https://b.example)",
                "https://a.example",
            ),
            ("<https://a.example/b>", "https://a.example/b"),
            (
                "<a href=\"https://a.example/b\">b</a>",
                "https://a.example/b",
            ),
            ("见 https://a.example/b。", "https://a.example/b"),
            (
                "go to www.a.example.com/b, please",
                "https://www.a.example.com/b",
            ),
            (
                "https://a.example/?next=https://b.example/",
                "https://a.example/?next=https://b.example/",
            ),
            (
                "zoommtg://zoom.example/join?a=1",
                "zoommtg://zoom.example/join?a=1",
            ),
        ] {
            assert_eq!(found(text).as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn every_link_of_a_selection_is_found_once() {
        let found = |text: &str| -> Vec<String> {
            links_in(text).iter().map(ToString::to_string).collect()
        };
        assert_eq!(
            found(
                "First https://a.example/b, then www.example.org\nand <https://a.example/b>. \
                 Not notes.txt or example.com."
            ),
            ["https://a.example/b", "https://www.example.org"]
        );
        assert_eq!(found(" example.com/page "), ["https://example.com/page"]);
        assert_eq!(found("https://a.example/b."), ["https://a.example/b."]);
        assert_eq!(found("a shopping list"), [""; 0]);
        assert_eq!(found(""), [""; 0]);
    }

    #[test]
    fn an_address_alone_may_have_no_scheme() {
        for (text, expected) in [
            ("example.com", "https://example.com"),
            ("Example.com/Page?a=1", "https://Example.com/Page?a=1"),
            ("www.example.museum/", ""),
            ("docs.rs/serde", "https://docs.rs/serde"),
            ("example.co.uk", "https://example.co.uk"),
            ("bücher.de", "https://bücher.de"),
            ("example.com:8443", "https://example.com:8443"),
            ("localhost:3000/x", "http://localhost:3000/x"),
            ("127.0.0.1:8080", "http://127.0.0.1:8080"),
        ] {
            let expected = Some(expected).filter(|link| !link.is_empty());
            assert_eq!(found(text).as_deref(), expected, "{text}");
        }
    }

    #[test]
    fn other_text_is_no_link() {
        for text in [
            "",
            "hello",
            "hello world",
            "I use example.com a lot",
            "TODO: buy milk",
            "redis:alpine",
            "main.rs",
            "README.md",
            "notes.txt",
            "10.0.0.1",
            "1.2.3",
            "me@example.com",
            "mailto:me@example.com",
            "javascript:alert(1)",
            "javascript://example.com/%0aalert(1)",
            "viareto://open?url=x",
            "file:///etc/hosts",
            "C:\\Users\\me",
            "/usr/local/bin",
            "https://",
            "a..com",
            "-a.com",
            "std::io::Error",
        ] {
            assert_eq!(found(text), None, "{text}");
        }
    }

    const ALL: fn() -> settings::Clipboard = || settings::Clipboard {
        clean: true,
        mail: true,
        music: true,
        ..settings::Clipboard::default()
    };

    #[test]
    fn a_copied_link_gets_tidy() {
        let tidy = |text: &str| tidy(text, &ALL());
        for (text, expected) in [
            (
                "https://a.example/?id=1&utm_source=x",
                "https://a.example/?id=1",
            ),
            (
                " https://a.example/?utm_source=x\n",
                " https://a.example/\n",
            ),
            (
                "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1f",
                "https://song.link/s/4uLU6hMCjMI75M1A2tKUQC",
            ),
            ("mailto:me@example.com", "me@example.com"),
            ("MAILTO:me%2Bx@example.com?subject=Hi", "me+x@example.com"),
            (
                "mailto:a@example.com,b@example.com",
                "a@example.com,b@example.com",
            ),
        ] {
            let new = tidy(text);
            assert_eq!(new.as_deref(), Some(expected), "{text}");
            // The application sees its own change, and that is the end of it.
            assert_eq!(tidy(expected), None, "{expected}");
        }
        for text in [
            "",
            "https://a.example/?id=1",
            "see https://a.example/?utm_source=x",
            "a.example/?utm_source=x",
            "mailto:",
            "mailto:?subject=x",
            "mailto:nobody",
            "mailto:a@example.com%0Ab",
        ] {
            assert_eq!(tidy(text), None, "{text}");
        }
    }

    #[test]
    fn each_option_does_its_own_part() {
        let tracked = "https://open.spotify.com/album/4LH4d3cOWNNsVw41Gqt2kv?si=1";
        let mail = "mailto:me@example.com";
        let none = settings::Clipboard::default();
        assert_eq!(tidy(tracked, &none), None);
        assert_eq!(tidy(mail, &none), None);
        let clean = settings::Clipboard {
            clean: true,
            ..none.clone()
        };
        assert_eq!(
            tidy(tracked, &clean).as_deref(),
            Some("https://open.spotify.com/album/4LH4d3cOWNNsVw41Gqt2kv")
        );
        assert_eq!(tidy(mail, &clean), None);
        let music = settings::Clipboard {
            music: true,
            ..none
        };
        assert_eq!(
            tidy(tracked, &music).as_deref(),
            Some("https://album.link/s/4LH4d3cOWNNsVw41Gqt2kv")
        );
    }
}

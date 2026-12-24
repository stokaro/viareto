//! One link in place of another in the formats of a clipboard.
//!
//! Windows has names of its own for them, and a head for HTML:
//! <https://learn.microsoft.com/en-us/windows/win32/dataxchg/html-clipboard-format>.
//! Linux uses media types.

/// One link that takes the place of another.
pub struct Change<'a> {
    pub from: &'a str,
    pub to: &'a str,
}

/// The places in the text that the head of the HTML names.
#[cfg(any(test, windows))]
const PLACES: [&str; 6] = [
    "StartHTML",
    "EndHTML",
    "StartFragment",
    "EndFragment",
    "StartSelection",
    "EndSelection",
];

impl Change<'_> {
    /// An address without `mailto:` is no link. Where a link belongs, the old
    /// one stays.
    fn has_link(&self) -> bool {
        self.to.starts_with("https://") || self.to.starts_with("http://")
    }

    /// The new content of the format with this media type. `None` when the old
    /// one stays.
    #[cfg(any(test, target_os = "linux"))]
    pub fn of_type(&self, format: &str, content: &[u8]) -> Option<Vec<u8>> {
        if !self.has_link() {
            return None;
        }
        match format {
            "text/html" | "text/rtf" | "text/richtext" | "application/rtf" => {
                self.in_marks(content)
            }
            // The title of the link is in the second line, if there is one.
            "text/uri-list" | "_NETSCAPE_URL" => {
                let text = std::str::from_utf8(content).ok()?;
                let lines = text.split_inclusive('\n').map(|line| {
                    let link = line.trim_end_matches(['\r', '\n']);
                    match link == self.from {
                        true => format!("{}{}", self.to, &line[link.len()..]),
                        false => line.to_owned(),
                    }
                });
                let new = lines.collect::<String>();
                (new != text).then(|| new.into_bytes())
            }
            "text/x-moz-url" | "text/x-moz-url-data" => {
                let mut new = self.in_lines(content)?;
                if !content.ends_with(&[0, 0]) {
                    // Only Windows needs a null at the end.
                    new.truncate(new.len() - 2);
                }
                Some(new)
            }
            _ => None,
        }
    }

    /// The new content of the format with this name on Windows. `None` when
    /// the old one stays.
    #[cfg(any(test, windows))]
    pub fn of(&self, format: &str, content: &[u8]) -> Option<Vec<u8>> {
        if !self.has_link() {
            return None;
        }
        match format {
            "HTML Format" => self.in_html(std::str::from_utf8(content).ok()?),
            "Rich Text Format" => self.in_marks(content),
            "UniformResourceLocator" => {
                let link = content.split(|byte| *byte == 0).next()?;
                (link == self.from.as_bytes()).then(|| [self.to.as_bytes(), &[0]].concat())
            }
            "UniformResourceLocatorW" | "text/x-moz-url" | "text/x-moz-url-data" => {
                self.in_lines(content)
            }
            _ => None,
        }
    }

    /// In a text with marks, which has the link in more than one place.
    fn in_marks(&self, content: &[u8]) -> Option<Vec<u8>> {
        let (new, moves) = self.in_text(std::str::from_utf8(content).ok()?);
        (!moves.is_empty()).then(|| new.into_bytes())
    }

    /// The text with the new link, and where the old one ended with the
    /// number of bytes that came or went.
    fn in_text(&self, text: &str) -> (String, Vec<(usize, isize)>) {
        let escaped = |link: &str| link.replace('&', "&amp;");
        let (from, to) = (escaped(self.from), escaped(self.to));
        let pairs = [(from.as_str(), to.as_str()), (self.from, self.to)];
        let (mut new, mut moves, mut at) = (String::new(), Vec::new(), 0);
        loop {
            let found = pairs.iter().filter_map(|(from, to)| {
                let start = at + text[at..].find(from)?;
                Some((start, start + from.len(), *to))
            });
            // The first of two at the same place is the escaped one.
            let Some((start, end, to)) = found.min_by_key(|(start, ..)| *start) else {
                break;
            };
            new.push_str(&text[at..start]);
            new.push_str(to);
            moves.push((end, to.len().cast_signed() - (end - start).cast_signed()));
            at = end;
        }
        new.push_str(&text[at..]);
        (new, moves)
    }

    #[cfg(any(test, windows))]
    fn in_html(&self, text: &str) -> Option<Vec<u8>> {
        let place = |line: &str| {
            let (name, number) = line.split_once(':')?;
            let number = number.trim_end();
            PLACES
                .contains(&name)
                .then_some((name.len() + 1, number.len()))
        };
        // The head has the address of the page as well, which stays.
        let lines = text.split_inclusive('\n');
        let numbers = lines.clone().map_while(|line| {
            (!line.starts_with('<')).then(|| {
                let (at, length) = place(line)?;
                line[at..at + length].parse::<usize>().ok()
            })
        });
        let start = numbers.flatten().min()?;
        let (head, body) = text.split_at_checked(start)?;
        let (body, moves) = self.in_text(body);
        if moves.is_empty() {
            return None;
        }
        let mut new = String::new();
        for line in head.split_inclusive('\n') {
            let number = place(line).and_then(|(at, length)| {
                let old = line[at..at + length].parse::<usize>().ok()?;
                Some((at, length, old))
            });
            let Some((at, length, old)) = number else {
                new.push_str(line);
                continue;
            };
            let before = moves.iter().filter(|(end, _)| start + end <= old);
            let by: isize = before.map(|(_, by)| by).sum();
            let number = format!("{:0length$}", old.checked_add_signed(by)?);
            // A longer head would move every place again.
            if number.len() != length {
                return None;
            }
            new.push_str(&line[..at]);
            new.push_str(&number);
            new.push_str(&line[at + length..]);
        }
        new.push_str(&body);
        Some(new.into_bytes())
    }

    /// In lines of UTF-16. Firefox puts the title of a link below it.
    fn in_lines(&self, content: &[u8]) -> Option<Vec<u8>> {
        let text = wide(content);
        let lines = text.split('\n').map(|line| match line == self.from {
            true => self.to,
            false => line,
        });
        let new = lines.collect::<Vec<_>>().join("\n");
        (new != text).then(|| as_wide(&new))
    }
}

/// The text of a content in UTF-16. It ends with a null.
pub fn wide(content: &[u8]) -> String {
    let units = content.as_chunks::<2>().0.iter();
    let units = units.map(|pair| u16::from_le_bytes(*pair));
    let units: Vec<u16> = units.take_while(|unit| *unit != 0).collect();
    String::from_utf16_lossy(&units)
}

pub fn as_wide(text: &str) -> Vec<u8> {
    let units = text.encode_utf16().chain([0]);
    units.flat_map(u16::to_le_bytes).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANGE: Change<'_> = Change {
        from: "https://a.example/?a=1&utm_source=x&b=2",
        to: "https://a.example/?a=1&b=2",
    };

    fn html(link: &str) -> String {
        let page = "https://a.example/?a=1&utm_source=x&b=2#page";
        let before = "<html><body>\r\n<!--StartFragment-->";
        let fragment = format!("<a href=\"{link}\">Přehled</a>");
        let after = "<!--EndFragment-->\r\n</body></html>";
        let head = |places: [usize; 4]| {
            format!(
                "Version:0.9\r\nStartHTML:{:08}\r\nEndHTML:{:08}\r\nStartFragment:{:08}\r\n\
                 EndFragment:{:08}\r\nSourceURL:{page}\r\n",
                places[0], places[1], places[2], places[3]
            )
        };
        let start = head([0; 4]).len();
        let fragment_start = start + before.len();
        let fragment_end = fragment_start + fragment.len();
        let end = fragment_end + after.len();
        head([start, end, fragment_start, fragment_end]) + before + &fragment + after
    }

    #[test]
    fn the_places_in_html_move_with_the_link() {
        let old = html("https://a.example/?a=1&amp;utm_source=x&amp;b=2");
        let new = CHANGE.of("HTML Format", old.as_bytes()).unwrap();
        let wanted = html("https://a.example/?a=1&amp;b=2");
        assert_eq!(String::from_utf8(new).unwrap(), wanted);
        // Without the escapes, as some programs write it.
        let new = CHANGE.of("HTML Format", html(CHANGE.from).as_bytes());
        assert_eq!(new.unwrap(), html(CHANGE.to).as_bytes());
        // There is nothing to change, or no text.
        let other = html("https://b.example/");
        assert_eq!(CHANGE.of("HTML Format", other.as_bytes()), None);
        for broken in ["", "<html>", "StartHTML:99999\r\n<b>", "StartHTML:x\r\n"] {
            assert_eq!(CHANGE.of("HTML Format", broken.as_bytes()), None);
        }
    }

    #[test]
    fn a_number_that_grows_out_of_its_place_leaves_the_html() {
        let long = Change {
            from: "https://a.example/",
            to: "https://a.example/a-longer-one-than-before",
        };
        let text = "StartHTML:30\r\nEndHTML:99\r\n----<a href=\"https://a.example/\">Title</a>";
        assert_eq!(long.of("HTML Format", text.as_bytes()), None);
    }

    #[test]
    fn a_link_changes_only_as_a_whole() {
        let rtf =
            br#"{\rtf1{\field{\*\fldinst{HYPERLINK "https://a.example/?a=1&utm_source=x&b=2"}}}}"#;
        let new = CHANGE.of("Rich Text Format", rtf).unwrap();
        assert!(String::from_utf8(new).unwrap().contains(CHANGE.to));
        let narrow = [CHANGE.from.as_bytes(), b"\0"].concat();
        let new = [CHANGE.to.as_bytes(), b"\0"].concat();
        assert_eq!(CHANGE.of("UniformResourceLocator", &narrow), Some(new));
        let titled = as_wide(&format!("{}\nTitle", CHANGE.from));
        let new = as_wide(&format!("{}\nTitle", CHANGE.to));
        assert_eq!(CHANGE.of("text/x-moz-url", &titled), Some(new));
        for format in ["UniformResourceLocator", "UniformResourceLocatorW"] {
            assert_eq!(CHANGE.of(format, &as_wide("https://b.example/")), None);
        }
        // The page that the link was copied from is none of ours.
        let page = as_wide(CHANGE.from);
        assert_eq!(CHANGE.of("Chromium internal source URL", &page), None);
    }

    #[test]
    fn the_media_types_get_the_new_link_too() {
        let (from, to) = (CHANGE.from, CHANGE.to);
        let html = |link: &str| format!("<a href=\"{}\">Title</a>", link.replace('&', "&amp;"));
        let wide = |text: &str| {
            let units = text.encode_utf16();
            units.flat_map(u16::to_le_bytes).collect::<Vec<u8>>()
        };
        let cases = [
            ("text/html", html(from).into_bytes(), html(to).into_bytes()),
            ("text/rtf", from.into(), to.into()),
            (
                "text/uri-list",
                format!("{from}\r\nhttps://b.example/\r\n").into_bytes(),
                format!("{to}\r\nhttps://b.example/\r\n").into_bytes(),
            ),
            (
                "_NETSCAPE_URL",
                format!("{from}\nTitle").into_bytes(),
                format!("{to}\nTitle").into_bytes(),
            ),
            (
                "text/x-moz-url",
                wide(&format!("{from}\nTitle")),
                wide(&format!("{to}\nTitle")),
            ),
            ("text/x-moz-url-data", as_wide(from), as_wide(to)),
        ];
        for (format, old, new) in cases {
            assert_eq!(CHANGE.of_type(format, &old), Some(new.clone()), "{format}");
            assert_eq!(CHANGE.of_type(format, &new), None, "{format}");
        }
        // The page that the link was copied from is none of ours.
        for format in ["chromium/x-source-url", "text/x-moz-url-priv"] {
            assert_eq!(CHANGE.of_type(format, from.as_bytes()), None);
        }
    }

    #[test]
    fn an_address_does_not_take_the_place_of_a_link() {
        let mail = Change {
            from: "mailto:a@b.example",
            to: "a@b.example",
        };
        let narrow = b"mailto:a@b.example\0";
        assert_eq!(mail.of("UniformResourceLocator", narrow), None);
        assert_eq!(mail.of_type("text/uri-list", b"mailto:a@b.example"), None);
    }

    #[test]
    fn a_wide_text_ends_at_its_null() {
        assert_eq!(wide(&as_wide("příklad 例")), "příklad 例");
        assert_eq!(wide(&[b'a', 0, 0, 0, b'b', 0]), "a");
        assert_eq!(wide(&[]), "");
    }
}

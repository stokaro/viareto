//! A condition on the query of a link.

use std::borrow::Cow;

use percent_encoding::percent_decode_str;

use crate::link::Link;

/// A parameter as a rule names it: `client_id`, `client_id=acme` or
/// `client_id=acme-*`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParameterPattern {
    name: String,
    /// The parts of the value between the asterisks. Nothing for any value.
    value: Option<Vec<String>>,
}

impl ParameterPattern {
    pub fn parse(text: &str) -> Result<ParameterPattern, String> {
        let text = text.trim().trim_start_matches(['?', '&']);
        let (name, value) = match text.split_once('=') {
            Some((name, value)) => (name, Some(value)),
            None => (text, None),
        };
        if name.is_empty() {
            return Err("the name of the parameter is missing".to_owned());
        }
        if text.contains('&') {
            return Err("write one parameter, such as account=work".to_owned());
        }
        if name.contains(['/', '?', '*']) || name.contains(char::is_whitespace) {
            return Err(format!("{name:?} is not the name of a parameter"));
        }
        Ok(ParameterPattern {
            name: name.to_owned(),
            value: value.map(|value| value.split('*').map(str::to_owned).collect()),
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the link has the parameter, at any place and any number of
    /// times.
    pub fn fits(&self, link: &Link) -> bool {
        let query = link.url().query().unwrap_or_default();
        query.split('&').any(|pair| {
            let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
            decoded(name) == self.name && self.takes(value)
        })
    }

    /// `value` is as the link has it. A form writes a space as a plus sign,
    /// and other links mean the sign itself.
    fn takes(&self, value: &str) -> bool {
        let Some(parts) = &self.value else {
            return true;
        };
        fits(parts, &decoded(value))
            || value.contains('+') && fits(parts, &decoded(&value.replace('+', " ")))
    }

    /// Whether every link with the other parameter has this one.
    pub fn covers(&self, other: &ParameterPattern) -> bool {
        self.name == other.name
            && match (&self.value, &other.value) {
                (None, _) => true,
                (Some(_), None) => false,
                (Some(own), Some(other)) => {
                    own == other || matches!(other.as_slice(), [text] if fits(own, text))
                }
            }
    }
}

fn decoded(text: &str) -> Cow<'_, str> {
    percent_decode_str(text).decode_utf8_lossy()
}

/// Whether the text has these parts in their order, with anything between
/// them. The first one is at its start and the last one at its end.
fn fits(parts: &[String], text: &str) -> bool {
    let [first, middle @ .., last] = parts else {
        return parts.first().is_some_and(|only| only == text);
    };
    let Some(mut rest) = text.strip_prefix(first.as_str()) else {
        return false;
    };
    for part in middle {
        let Some(at) = rest.find(part.as_str()) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(text: &str) -> ParameterPattern {
        ParameterPattern::parse(text).unwrap()
    }

    #[test]
    fn a_parameter_is_compared_by_its_name_and_its_value() {
        let link =
            "https://a.example/x?client_id=acme-7&Lang=de&q=a%20b&q=c+d&empty=&flag&n%C3%A9=%C3%BC";
        let link = Link::parse(link).unwrap();
        for (text, expected) in [
            ("client_id", true),
            ("?client_id", true),
            ("client", false),
            ("Client_Id", false),
            ("lang=de", false),
            ("Lang=de", true),
            ("Lang=DE", false),
            ("client_id=acme", false),
            ("client_id=acme-7", true),
            ("client_id=acme-*", true),
            ("client_id=*-7", true),
            ("client_id=a*e*7", true),
            ("client_id=a*7*e", false),
            ("client_id=acme-7*7", false),
            ("client_id=*", true),
            // Any of several, and a space in both spellings.
            ("q=a b", true),
            ("q=c d", true),
            ("q=c+d", true),
            ("q=c", false),
            ("empty", true),
            ("empty=", true),
            ("flag", true),
            ("flag=", true),
            ("Lang=", false),
            ("né=ü", true),
            ("gone", false),
        ] {
            assert_eq!(pattern(text).fits(&link), expected, "{text}");
        }
        for (other, expected) in [
            ("https://a.example/?b=1&a=2", true),
            ("https://a.example/?a=2&b=1", true),
            ("https://a.example/?a=1&a=2", true),
            ("https://a.example/?a=1", false),
            ("https://a.example/a=2", false),
            ("https://a.example/#a=2", false),
            ("https://a.example/?next=https://b.example/?a=2", false),
            ("https://a.example/", false),
        ] {
            let link = Link::parse(other).unwrap();
            assert_eq!(pattern("a=2").fits(&link), expected, "{other}");
        }
    }

    #[test]
    fn a_text_that_is_no_parameter_is_refused() {
        for text in ["", "=x", "a=1&b=2", "a b", "x.com/?a", "a*=1", "?"] {
            assert!(ParameterPattern::parse(text).is_err(), "{text}");
        }
        assert_eq!(pattern(" &a=b ").name(), "a");
    }

    #[test]
    fn one_parameter_can_cover_another() {
        for (own, other, expected) in [
            ("a", "a", true),
            ("a", "a=1", true),
            ("a=1", "a", false),
            ("a=1", "a=1", true),
            ("a=1*", "a=12", true),
            ("a=1*", "a=1*", true),
            ("a=1*", "a=12*", false),
            ("a=1", "b=1", false),
        ] {
            let covers = pattern(own).covers(&pattern(other));
            assert_eq!(covers, expected, "{own} and {other}");
        }
    }
}

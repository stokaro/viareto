//! A link that shows whether links reach Viareto.
//!
//! The one who sends it and the one who gets it can be two processes, so the
//! link carries a number that only the sender knows. Whoever gets the link and
//! finds that somebody waits for this number writes down what the system said
//! about the click, and opens nothing.

use std::fmt::Write as _;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::link::Link;
use crate::ports::Trials;
use crate::request::Source;

/// How long the link may take. It can start the application first.
pub const PATIENCE: Duration = Duration::from_secs(10);

/// No server ever has a name below `invalid`, so nobody gets a request when
/// the link opens somewhere else.
/// <https://www.rfc-editor.org/rfc/rfc6761#section-6.4>
const START: &str = "https://viareto.invalid/test/";
const DIGITS: usize = 32;

/// One test, by its number.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Trial(String);

impl Trial {
    pub fn new(number: [u8; DIGITS / 2]) -> Trial {
        let mut digits = String::with_capacity(DIGITS);
        for byte in number {
            let _ = write!(digits, "{byte:02x}");
        }
        Trial(digits)
    }

    /// The number, which is safe as the name of a file.
    pub fn number(&self) -> &str {
        &self.0
    }

    pub fn link(&self) -> Link {
        Link::parse(&format!("{START}{}", self.0)).expect("the parts are plain")
    }

    /// The test that a link belongs to. Any page can have such a link, so this
    /// says nothing about whether somebody waits for it.
    pub fn of(link: &str) -> Option<Trial> {
        let number = link.strip_prefix(START)?;
        let is_digit = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        (number.len() == DIGITS && number.bytes().all(is_digit)).then(|| Trial(number.to_owned()))
    }
}

/// What the system said about the link when it arrived.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct Receipt {
    pub source: Source,
}

/// Takes the test links that somebody waits for out of a click.
pub fn take(links: &mut Vec<String>, source: &Source, trials: &dyn Trials) {
    links.retain(|link| {
        let receipt = || Receipt {
            source: source.clone(),
        };
        Trial::of(link).is_none_or(|trial| !trials.arrived(&trial, &receipt()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::fake::FakeSystem;

    #[test]
    fn a_link_leads_back_to_its_test() {
        let trial = Trial::new(*b"0123456789abcdef");
        assert_eq!(trial.number(), "30313233343536373839616263646566");
        assert_eq!(Trial::of(trial.link().as_str()), Some(trial));
    }

    #[test]
    fn no_other_link_is_a_test() {
        for link in [
            "https://viareto.invalid/test/",
            "https://viareto.invalid/test/../../../settings.json00000",
            "https://viareto.invalid/test/3031323334353637383961626364656",
            "https://viareto.invalid/test/303132333435363738396162636465660",
            "https://viareto.invalid/test/3031323334353637383961626364656G",
            "https://viareto.invalid/test/3031323334353637383961626364656F",
            "http://viareto.invalid/test/30313233343536373839616263646566",
            "https://a.example/test/30313233343536373839616263646566",
        ] {
            assert_eq!(Trial::of(link), None, "{link}");
        }
    }

    #[test]
    fn only_an_awaited_test_is_taken_out() {
        let system = FakeSystem::default();
        let awaited = system.begin().unwrap();
        let stranger = Trial::new([7; 16]).link().to_string();
        let source = Source::Unknown("a test".to_owned());
        let mut links = vec![
            "https://a.example/".to_owned(),
            awaited.link().to_string(),
            stranger.clone(),
        ];
        take(&mut links, &source, &system);
        // Nobody waits for the last one, so it opens like any link.
        assert_eq!(links, ["https://a.example/".to_owned(), stranger]);
        let receipt = system.wait(&awaited, PATIENCE);
        assert_eq!(receipt, Some(Receipt { source }));
    }
}

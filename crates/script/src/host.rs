//! The one function that scripts reach outside of the engine. It works on
//! texts and has no access to files, the network or the system.

use std::sync::{Arc, Mutex, PoisonError};

use url::{Url, form_urlencoded, quirks};

/// The lines are kept outside of the engine, where its limit for memory does
/// not count.
const MOST_LINES: usize = 1000;
const LONGEST_LINE: usize = 4000;

/// What the script writes. It is here even when the engine never comes back.
#[derive(Clone, Default)]
pub struct Console(Arc<Mutex<Vec<String>>>);

impl Console {
    fn write(&self, line: &str) {
        let mut lines = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if lines.len() < MOST_LINES {
            lines.push(match line.char_indices().nth(LONGEST_LINE) {
                Some((end, _)) => format!("{}…", &line[..end]),
                None => line.to_owned(),
            });
        } else if lines.len() == MOST_LINES {
            lines.push("The lines after this one were left out.".to_owned());
        }
    }

    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// `None` is `null` or `undefined` in the script.
pub fn call(arguments: &[Option<String>], console: &Console) -> Option<String> {
    let argument = |index: usize| arguments.get(index).and_then(Option::as_deref);
    match argument(0)? {
        "log" => {
            console.write(argument(1)?);
            None
        }
        "parse" => {
            let base = match argument(2) {
                Some(base) => Some(Url::parse(base).ok()?),
                None => None,
            };
            let url = Url::options().base_url(base.as_ref()).parse(argument(1)?);
            Some(parts(&url.ok()?))
        }
        "set" => {
            let mut url = Url::parse(argument(1)?).ok()?;
            set(&mut url, argument(2)?, argument(3)?)?;
            Some(parts(&url))
        }
        "scheme" => {
            let (_, rest) = argument(1)?.split_once(':')?;
            let scheme = argument(2)?.trim_end_matches(':');
            let is_scheme = scheme.starts_with(|first: char| first.is_ascii_alphabetic())
                && scheme
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte));
            is_scheme.then(|| format!("{scheme}:{rest}"))
        }
        "query" => {
            let pairs: Vec<_> = form_urlencoded::parse(argument(1)?.as_bytes()).collect();
            serde_json::to_string(&pairs).ok()
        }
        "form" => {
            let pairs: Vec<(String, String)> = serde_json::from_str(argument(1)?).ok()?;
            let mut form = form_urlencoded::Serializer::new(String::new());
            Some(form.extend_pairs(pairs).finish())
        }
        "uuid" => uuid(),
        _ => None,
    }
}

fn parts(url: &Url) -> String {
    let parts = [
        quirks::href(url),
        &quirks::origin(url),
        quirks::protocol(url),
        quirks::username(url),
        quirks::password(url),
        quirks::host(url),
        quirks::hostname(url),
        quirks::port(url),
        quirks::pathname(url),
        quirks::search(url),
        quirks::hash(url),
    ];
    serde_json::to_string(&parts).unwrap_or_default()
}

fn set(url: &mut Url, part: &str, value: &str) -> Option<()> {
    match part {
        "href" => quirks::set_href(url, value).ok(),
        "protocol" => quirks::set_protocol(url, value).ok(),
        "username" => quirks::set_username(url, value).ok(),
        "password" => quirks::set_password(url, value).ok(),
        "host" => quirks::set_host(url, value).ok(),
        "hostname" => quirks::set_hostname(url, value).ok(),
        "port" => quirks::set_port(url, value).ok(),
        "pathname" => {
            quirks::set_pathname(url, value);
            Some(())
        }
        "search" => {
            quirks::set_search(url, value);
            Some(())
        }
        "hash" => {
            quirks::set_hash(url, value);
            Some(())
        }
        _ => None,
    }
}

fn uuid() -> Option<String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    let number = (u128::from_be_bytes(bytes) & !(0xf << 76) & !(0x3 << 62)) | 4 << 76 | 2 << 62;
    let hex = format!("{number:032x}");
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    ))
}

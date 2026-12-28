//! The words that the user reads, in their language.
//!
//! The texts are in files below `crates/core/messages`, one folder for each
//! language, in the format of [Fluent](https://projectfluent.org). The code
//! asks for one with [`say!`](crate::say) by its name, with named values. What
//! a language does not have comes out in English. `docs/translation.md` is for
//! whoever writes them.

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use fluent_bundle::concurrent::FluentBundle;
use fluent_bundle::{FluentArgs, FluentResource, FluentValue};

/// A text by its name: `say!("menu-quit")`, or with values,
/// `say!("menu-messages", count = messages)`. A number chooses the form of the
/// plural.
#[macro_export]
macro_rules! say {
    ($name:literal $(, $value:ident = $is:expr)* $(,)?) => {
        $crate::text::say($name, &[$((stringify!($value), $crate::text::Value::from($is))),*])
    };
}

/// A message without values for a port or a table that borrows a label for
/// the whole life of the program. Cache the text separately for each language.
#[macro_export]
macro_rules! word {
    ($name:literal) => {{
        static WORD: $crate::text::Word = $crate::text::Word::named($name);
        WORD.get()
    }};
}

/// Storage for one call site of [`word!`](crate::word).
#[doc(hidden)]
pub struct Word {
    name: &'static str,
    labels: [OnceLock<String>; LANGUAGES.len()],
}

impl Word {
    pub const fn named(name: &'static str) -> Word {
        Word {
            name,
            labels: [const { OnceLock::new() }; LANGUAGES.len()],
        }
    }

    pub fn get(&'static self) -> &'static str {
        let at = current();
        self.labels[at].get_or_init(|| render(messages(at), self.name, &[]))
    }
}

/// A language of the interface.
#[derive(Debug)]
pub struct Language {
    /// The tag of the language, as the systems write it.
    pub tag: &'static str,
    /// Its own name for itself.
    pub name: &'static str,
    /// It is written from right to left.
    pub is_rtl: bool,
    files: &'static [&'static str],
}

/// The files of a language. Each one has all of them, so that a new file is
/// not forgotten anywhere.
macro_rules! files {
    ($tag:literal) => {
        &[
            include_str!(concat!("../messages/", $tag, "/checks.ftl")),
            include_str!(concat!("../messages/", $tag, "/common.ftl")),
            include_str!(concat!("../messages/", $tag, "/desktop.ftl")),
            include_str!(concat!("../messages/", $tag, "/destinations.ftl")),
            include_str!(concat!("../messages/", $tag, "/editors.ftl")),
            include_str!(concat!("../messages/", $tag, "/files.ftl")),
            include_str!(concat!("../messages/", $tag, "/imports.ftl")),
            include_str!(concat!("../messages/", $tag, "/links.ftl")),
            include_str!(concat!("../messages/", $tag, "/linux.ftl")),
            include_str!(concat!("../messages/", $tag, "/macos.ftl")),
            include_str!(concat!("../messages/", $tag, "/menu.ftl")),
            include_str!(concat!("../messages/", $tag, "/notices.ftl")),
            include_str!(concat!("../messages/", $tag, "/routing.ftl")),
            include_str!(concat!("../messages/", $tag, "/rules.ftl")),
            include_str!(concat!("../messages/", $tag, "/services.ftl")),
            include_str!(concat!("../messages/", $tag, "/settings.ftl")),
            include_str!(concat!("../messages/", $tag, "/system.ftl")),
            include_str!(concat!("../messages/", $tag, "/welcome.ftl")),
            include_str!(concat!("../messages/", $tag, "/windows-system.ftl")),
            include_str!(concat!("../messages/", $tag, "/windows.ftl")),
        ]
    };
}

/// English first: it stands in for what another one does not have.
pub static LANGUAGES: [Language; 2] = [
    Language {
        tag: "en",
        name: "English",
        is_rtl: false,
        files: files!("en"),
    },
    Language {
        tag: "ru",
        name: "Русский",
        is_rtl: false,
        files: files!("ru"),
    },
];

type Messages = FluentBundle<FluentResource>;

/// Starting the CLI or opening a link does not have to read every translation.
fn messages(at: usize) -> &'static Messages {
    static MESSAGES: [OnceLock<Messages>; LANGUAGES.len()] =
        [const { OnceLock::new() }; LANGUAGES.len()];
    MESSAGES[at].get_or_init(|| read(&LANGUAGES[at]))
}

static CURRENT: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    /// The language of a test, which must not change that of another one.
    static HERE: Cell<Option<usize>> = const { Cell::new(None) };
}

fn read(language: &Language) -> Messages {
    let tag = language.tag.parse().unwrap_or_default();
    let mut messages = FluentBundle::new_concurrent(vec![tag]);
    // The signs around a value keep its direction apart from that of the text.
    // They show up as boxes in some places, so only those get them that need
    // them.
    messages.set_use_isolating(language.is_rtl);
    for file in language.files {
        // `cargo xtask texts` finds a mistake. What can be read counts.
        let file = FluentResource::try_new((*file).to_owned()).unwrap_or_else(|(file, _)| file);
        messages.add_resource_overriding(file);
    }
    messages
}

fn current() -> usize {
    let here = HERE.with(Cell::get);
    here.unwrap_or_else(|| CURRENT.load(Ordering::Relaxed))
}

/// The language that [`say!`](crate::say) speaks now.
pub fn language() -> &'static Language {
    &LANGUAGES[current()]
}

/// The first one of these languages that Viareto has, by the tags of the
/// system, such as `de-AT` or `pt_BR.UTF-8`.
pub fn best<'a>(wanted: impl IntoIterator<Item = &'a str>) -> &'static Language {
    let first = |tag: &str| {
        let end = tag.find(['-', '_', '.', '@']).unwrap_or(tag.len());
        tag[..end].to_ascii_lowercase()
    };
    let mut wanted = wanted.into_iter().map(first);
    let found = wanted.find_map(|tag| LANGUAGES.iter().find(|one| one.tag == tag));
    found.unwrap_or(&LANGUAGES[0])
}

/// Speaks this language from now on. A window that is open keeps its words
/// until it is drawn again.
pub fn speak(language: &'static Language) {
    let at = LANGUAGES.iter().position(|one| one.tag == language.tag);
    CURRENT.store(at.unwrap_or(0), Ordering::Relaxed);
}

/// A command, protocol reply or support report always uses English.
pub fn english<T>(work: impl FnOnce() -> T) -> T {
    speaking(&LANGUAGES[0], work)
}

/// Does something in a language on this thread only.
pub fn speaking<T>(language: &'static Language, work: impl FnOnce() -> T) -> T {
    struct Before(Option<usize>);
    impl Drop for Before {
        fn drop(&mut self) {
            HERE.with(|here| here.set(self.0));
        }
    }
    let at = LANGUAGES.iter().position(|one| one.tag == language.tag);
    let _before = Before(HERE.with(|here| here.replace(at)));
    work()
}

/// What stands in the place of a name in a message.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Text(String),
    Number(u64),
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Text(text.to_owned())
    }
}

impl From<String> for Value {
    fn from(text: String) -> Value {
        Value::Text(text)
    }
}

impl From<&String> for Value {
    fn from(text: &String) -> Value {
        Value::Text(text.clone())
    }
}

impl From<bool> for Value {
    fn from(flag: bool) -> Value {
        Value::Text(flag.to_string())
    }
}

impl From<u64> for Value {
    fn from(number: u64) -> Value {
        Value::Number(number)
    }
}

impl From<usize> for Value {
    fn from(number: usize) -> Value {
        Value::Number(number as u64)
    }
}

impl From<u32> for Value {
    fn from(number: u32) -> Value {
        Value::Number(number.into())
    }
}

/// A text with its values. Use [`say!`](crate::say).
pub fn say(name: &'static str, values: &[(&'static str, Value)]) -> String {
    render(messages(current()), name, values)
}

fn render(own: &Messages, name: &'static str, values: &[(&'static str, Value)]) -> String {
    let mut arguments = FluentArgs::with_capacity(values.len());
    for (name, value) in values {
        arguments.set(
            *name,
            match value {
                Value::Text(text) => FluentValue::from(text.as_str()),
                Value::Number(number) => FluentValue::from(*number),
            },
        );
    }
    let written = |messages: &Messages| {
        let pattern = messages.get_message(name)?.value()?;
        let mut errors = Vec::new();
        let text = messages.format_pattern(pattern, Some(&arguments), &mut errors);
        // A translation with a mistake is worse than an English sentence.
        errors.is_empty().then(|| text.into_owned())
    };
    let found = written(own).or_else(|| written(messages(0)));
    debug_assert!(
        found.is_some(),
        "there is no message {name}, or a value is missing"
    );
    found.unwrap_or_else(|| name.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_chooses_the_form() {
        assert_eq!(say!("menu-messages", count = 1usize), "Show 1 Message…");
        assert_eq!(say!("menu-messages", count = 5usize), "Show 5 Messages…");
        // A value is a value, whatever it has in it.
        assert_eq!(
            say!("menu-start", browser = "{ $x } “A” <b>"),
            "Start { $x } “A” <b>"
        );
    }

    #[test]
    fn russian_counts_the_last_two_digits_and_keeps_names() {
        let russian = best(["xx", "ru_RU.UTF-8", "en"]);
        assert_eq!(russian.tag, "ru");
        assert_eq!(best(["RU-kz"]).tag, "ru");
        assert_eq!(best(["en-US", "ru"]).tag, "en");
        speaking(russian, || {
            for (count, noun) in [
                (0usize, "ссылок"),
                (1, "ссылка"),
                (2, "ссылки"),
                (4, "ссылки"),
                (5, "ссылок"),
                (11, "ссылок"),
                (12, "ссылок"),
                (14, "ссылок"),
                (21, "ссылка"),
                (22, "ссылки"),
                (111, "ссылок"),
                (123, "ссылки"),
            ] {
                assert_eq!(
                    say!("links-count", count = count),
                    format!("{count} {noun}")
                );
            }
            assert_eq!(
                say!("menu-start", browser = "{ $x } «A» <b>"),
                "Запустить { $x } «A» <b>"
            );
            assert_eq!(english(|| word!("menu-quit")), "Quit Viareto");
            assert_eq!(word!("menu-quit"), "Завершить Viareto");
        });
        assert_eq!(language().tag, "en");
    }

    #[test]
    fn a_missing_or_broken_message_uses_english_with_the_same_values() {
        let partial = read(&Language {
            tag: "ru",
            name: "Русский",
            is_rtl: false,
            files: &["menu-start = { $wrong }\nmenu-quit = Выйти\n"],
        });
        assert_eq!(render(&partial, "menu-quit", &[]), "Выйти");
        assert_eq!(
            render(&partial, "menu-start", &[("browser", "B".into())]),
            "Start B"
        );
        assert_eq!(
            render(&partial, "links-count", &[("count", 2usize.into())]),
            "2 links"
        );
    }

    #[test]
    fn a_borrowed_label_stays_in_its_language() {
        let label = || word!("menu-quit");
        let first = english(label);
        for language in &LANGUAGES {
            speaking(language, || {
                assert_eq!(label(), say!("menu-quit"));
                assert_eq!(english(label), first);
            });
        }
        assert_eq!(first, "Quit Viareto");
    }

    #[test]
    fn the_language_of_the_system_is_found() {
        for tags in [&["en-GB"][..], &["xx", "en_US.UTF-8"], &["C"], &[]] {
            assert_eq!(best(tags.iter().copied()).tag, "en", "{tags:?}");
        }
        assert_eq!(speaking(&LANGUAGES[0], || language().tag), "en");
    }

    #[test]
    fn every_file_can_be_read() {
        for language in &LANGUAGES {
            for file in language.files {
                let read = FluentResource::try_new((*file).to_owned());
                assert!(read.is_ok(), "{}: {:?}", language.tag, read.err());
            }
        }
    }
}

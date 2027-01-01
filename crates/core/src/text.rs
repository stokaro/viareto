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

use crate::ports::Numbers;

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
            #[cfg(feature = "direct-offer")]
            include_str!(concat!("../messages/", $tag, "/direct.ftl")),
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
            #[cfg(feature = "direct-offer")]
            include_str!(concat!("../messages/", $tag, "/updates.ftl")),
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

static NUMBERS: OnceLock<&'static dyn Numbers> = OnceLock::new();

/// The desktop supplies its regional format once at startup. The CLI has none.
pub fn use_numbers(numbers: &'static dyn Numbers) {
    let _ = NUMBERS.set(numbers);
}

#[derive(Clone, Copy)]
struct Style {
    at: usize,
    numbers: Option<&'static dyn Numbers>,
}

thread_local! {
    /// A script, report or test must not change the style of another thread.
    static HERE: Cell<Option<Style>> = const { Cell::new(None) };
}

fn style() -> Style {
    HERE.with(Cell::get).unwrap_or_else(|| Style {
        at: CURRENT.load(Ordering::Relaxed),
        numbers: NUMBERS.get().copied(),
    })
}

fn number(value: &FluentValue<'_>) -> Option<String> {
    let FluentValue::Number(n) = value else {
        return None;
    };
    // Only the written count changes. Fluent still selects the form with
    // the original number. Leave fractions and explicit formats to Fluent.
    if !n.options.use_grouping
        || n.options.minimum_fraction_digits.is_some()
        || n.value.fract() != 0.0
        || n.value < 1000.0
    {
        return None;
    }
    style().numbers?.integer(n.value as u64)
}

fn read(language: &Language) -> Messages {
    let tag = language.tag.parse().unwrap_or_default();
    let mut messages = FluentBundle::new_concurrent(vec![tag]);
    // The signs around a value keep its direction apart from that of the text.
    // They show up as boxes in some places, so only those get them that need
    // them.
    messages.set_use_isolating(language.is_rtl);
    messages.set_formatter(Some(|value, _| number(value)));
    for file in language.files {
        // `cargo xtask texts` finds a mistake. What can be read counts.
        let file = FluentResource::try_new((*file).to_owned()).unwrap_or_else(|(file, _)| file);
        messages.add_resource_overriding(file);
    }
    messages
}

fn current() -> usize {
    style().at
}

/// The language that [`say!`](crate::say) speaks now.
pub fn language() -> &'static Language {
    &LANGUAGES[current()]
}

/// A language this version offers in Settings. A file from another version
/// can name one that is absent here.
pub fn named(tag: &str) -> Option<&'static Language> {
    LANGUAGES
        .iter()
        .find(|one| one.tag.eq_ignore_ascii_case(tag))
}

/// The first one of these languages that Viareto has, by the tags of the
/// system, such as `de-AT` or `pt_BR.UTF-8`.
pub fn best<'a>(wanted: impl IntoIterator<Item = &'a str>) -> &'static Language {
    let found = wanted.into_iter().find_map(|tag| {
        let end = tag.find(['-', '_', '.', '@']).unwrap_or(tag.len());
        named(&tag[..end])
    });
    found.unwrap_or(&LANGUAGES[0])
}

/// Speaks this language from now on. A window that is open keeps its words
/// until it is drawn again. Inside `speaking`, change only that scope.
pub fn speak(language: &'static Language) {
    let at = index(language);
    if let Some(here) = HERE.with(Cell::get) {
        HERE.with(|cell| cell.set(Some(Style { at, ..here })));
    } else {
        CURRENT.store(at, Ordering::Relaxed);
    }
}

fn index(language: &Language) -> usize {
    LANGUAGES
        .iter()
        .position(|one| one.tag == language.tag)
        .unwrap_or(0)
}

/// A command, protocol reply or support report always uses English.
pub fn english<T>(work: impl FnOnce() -> T) -> T {
    with_style(
        Style {
            at: 0,
            numbers: None,
        },
        work,
    )
}

/// Does something in a language on this thread only.
pub fn speaking<T>(language: &'static Language, work: impl FnOnce() -> T) -> T {
    with_style(
        Style {
            at: index(language),
            ..style()
        },
        work,
    )
}

fn with_style<T>(style: Style, work: impl FnOnce() -> T) -> T {
    struct Before(Option<Style>);
    impl Drop for Before {
        fn drop(&mut self) {
            HERE.with(|here| here.set(self.0));
        }
    }
    let _before = Before(HERE.with(|here| here.replace(Some(style))));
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
    fn regional_grouping_leaves_the_count_and_the_language_independent() {
        use crate::ports::fake::FakeNumbers;

        let desktop = Style {
            at: index(best(["ru"])),
            numbers: Some(&FakeNumbers(Some(' '))),
        };
        let count = |count: usize| say!("menu-messages", count = count);
        with_style(desktop, || {
            assert_eq!(count(1021), "Показать 1 021 сообщение…");
            assert_eq!(count(1022), "Показать 1 022 сообщения…");
            assert_eq!(count(1011), "Показать 1 011 сообщений…");
            assert_eq!(english(|| count(1021)), "Show 1021 Messages…");
            speaking(best(["en"]), || {
                assert_eq!(count(1021), "Show 1 021 Messages…");
                assert_eq!(say!("menu-start", browser = "12345"), "Start 12345");
            });
            assert_eq!(count(1), "Показать 1 сообщение…");
        });
        with_style(
            Style {
                numbers: Some(&FakeNumbers(None)),
                ..desktop
            },
            || {
                assert_eq!(count(1021), "Показать 1021 сообщение…");
            },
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
        assert_eq!(best(["de", "RU-ru", "en"]).tag, "ru");
        assert_eq!(best(["RU_RU.UTF-8@variant"]).tag, "ru");
        assert_eq!(best(["en-GB", "ru"]).tag, "en");
        english(|| {
            speaking(best(["en"]), || {
                speak(best(["ru"]));
                assert_eq!(language().tag, "ru");
                assert_eq!(english(|| language().tag), "en");
            });
            assert_eq!(language().tag, "en");
        });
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

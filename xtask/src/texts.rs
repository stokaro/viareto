//! Compares the texts of the interface with the code that asks for them.
//!
//! The texts are in `crates/core/messages`, see `docs/translation.md`. English
//! has all of them, and what another language is missing comes out in English.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fluent_syntax::ast::{Entry, Expression, InlineExpression, Pattern, PatternElement};
use fluent_syntax::parser;
use proc_macro2::{Delimiter, TokenStream, TokenTree};

use crate::Result;

pub mod apple;

const MESSAGES: &str = "crates/core/messages";
const ENGLISH: &str = "en";

/// The macros whose texts are for whoever reads the code or a crash.
const FOR_US: &[&str] = &[
    "assert",
    "assert_eq",
    "assert_ne",
    "compile_error",
    "concat",
    "debug_assert",
    "debug_assert_eq",
    "include_str",
    "panic",
    "todo",
    "unreachable",
];

struct Message {
    file: String,
    values: BTreeSet<String>,
    has_comment: bool,
    native: Option<String>,
}

type Messages = BTreeMap<String, Message>;

fn languages(folder: &Path) -> Result<Vec<String>> {
    let mut languages = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            languages.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    languages.sort();
    Ok(languages)
}

pub fn check(root: &Path) -> Result<()> {
    let mut problems = Vec::new();
    let folder = root.join(MESSAGES);
    let languages = languages(&folder)?;
    let english = read(&folder.join(ENGLISH), ENGLISH, &mut problems)?;
    for (name, message) in &english {
        if !message.has_comment {
            problems.push(format!("{}: {name} has no comment", message.file));
        }
    }
    let mut used = BTreeSet::new();
    for path in sources(root)? {
        let text = fs::read_to_string(&path)?;
        let file = path.strip_prefix(root).unwrap_or(&path);
        let file = file.to_string_lossy().replace('\\', "/");
        let tokens: TokenStream = text
            .parse()
            .map_err(|error| format!("{file} cannot be read: {error}"))?;
        let mut source = Source {
            desktop: file.starts_with("apps/viareto/src/")
                || file.starts_with("apps/viareto-launcher/src/"),
            file: &file,
            english: &english,
            used: &mut used,
            problems: &mut problems,
        };
        source.walk(tokens, false);
    }
    for (name, message) in &english {
        // The bundle build compares the native keys with the property
        // list and the compiler's extracted strings instead of Rust calls.
        if message.native.is_none() && !used.contains(name) {
            problems.push(format!("{}: nobody uses {name}", message.file));
        }
    }
    let mut report = format!("texts: {} messages\n", english.len());
    for language in languages.iter().filter(|language| *language != ENGLISH) {
        let own = read(&folder.join(language), language, &mut problems)?;
        for (name, message) in &own {
            match english.get(name) {
                None => problems.push(format!("{}: English has no {name}", message.file)),
                Some(original) => {
                    if message.native.is_some() != original.native.is_some() {
                        problems.push(format!(
                            "{}: {name} belongs in {}",
                            message.file, original.file
                        ));
                    }
                    for value in message.values.difference(&original.values) {
                        problems.push(format!("{}: {name} has no ${value}", message.file));
                    }
                    for value in original.values.difference(&message.values) {
                        problems.push(format!("{}: {name} leaves out ${value}", message.file));
                    }
                }
            }
        }
        let missing: Vec<&str> = english
            .keys()
            .filter(|name| !own.contains_key(*name))
            .map(String::as_str)
            .collect();
        let _ = writeln!(report, "{language}: {} missing", missing.len());
        for name in missing {
            let _ = writeln!(report, "  {name}");
        }
    }
    print!("{report}");
    if problems.is_empty() {
        return Ok(());
    }
    problems.sort();
    Err(format!(
        "the texts do not fit the code:\n  {}",
        problems.join("\n  ")
    )
    .into())
}

/// The messages of one language.
fn read(folder: &Path, language: &str, problems: &mut Vec<String>) -> Result<Messages> {
    let mut messages = Messages::new();
    let mut files: Vec<PathBuf> = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<std::io::Result<_>>()?;
    files.sort();
    for path in files {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file = format!("{language}/{name}");
        let text = fs::read_to_string(&path)?;
        let resource = match parser::parse(text.as_str()) {
            Ok(resource) => resource,
            Err((resource, errors)) => {
                problems.extend(errors.iter().map(|error| format!("{file}: {error}")));
                resource
            }
        };
        // A comment of a group is for all of its messages.
        let mut group = false;
        for entry in &resource.body {
            match entry {
                Entry::GroupComment(comment) => {
                    group = comment.content.iter().any(|line| !line.trim().is_empty());
                }
                Entry::Message(message) => {
                    let mut values = BTreeSet::new();
                    match &message.value {
                        Some(value) => collect(value, &mut values),
                        None => problems.push(format!("{file}: {} is empty", message.id.name)),
                    }
                    let mut native = None;
                    if name == apple::FILE
                        && let Some(value) = &message.value
                    {
                        let id = message.id.name;
                        if !id.starts_with("intent-") && !id.starts_with("mac-service-") {
                            problems.push(format!("{file}: unknown native table for {id}"));
                        }
                        match apple::render(value) {
                            Ok(text) => native = Some(text),
                            Err(why) => problems.push(format!("{file}: {id}: {why}")),
                        }
                    }
                    let found = Message {
                        native,
                        file: file.clone(),
                        values,
                        has_comment: group || message.comment.is_some(),
                    };
                    if messages.insert(message.id.name.to_owned(), found).is_some() {
                        problems.push(format!("{file}: {} is there twice", message.id.name));
                    }
                }
                Entry::Junk { content } => {
                    let start = content.lines().next().unwrap_or_default();
                    problems.push(format!("{file}: cannot be read at “{start}”"));
                }
                _ => {}
            }
        }
    }
    Ok(messages)
}

/// The values that a message asks for.
fn collect(pattern: &Pattern<&str>, values: &mut BTreeSet<String>) {
    fn inline(expression: &InlineExpression<&str>, values: &mut BTreeSet<String>) {
        match expression {
            InlineExpression::VariableReference { id } => {
                values.insert(id.name.to_owned());
            }
            InlineExpression::Placeable { expression } => walk(expression, values),
            InlineExpression::FunctionReference { arguments, .. } => {
                for argument in &arguments.positional {
                    inline(argument, values);
                }
            }
            _ => {}
        }
    }
    fn walk(expression: &Expression<&str>, values: &mut BTreeSet<String>) {
        match expression {
            Expression::Select { selector, variants } => {
                inline(selector, values);
                for variant in variants {
                    collect(&variant.value, values);
                }
            }
            Expression::Inline(expression) => inline(expression, values),
        }
    }
    for element in &pattern.elements {
        if let PatternElement::Placeable { expression } = element {
            walk(expression, values);
        }
    }
}

/// The code of the program, without tests and examples.
fn sources(root: &Path) -> Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = Vec::new();
    let shared = root.join("shared");
    if shared.is_dir() {
        folders.push(shared);
    }
    for group in ["apps", "crates"] {
        for entry in fs::read_dir(root.join(group))? {
            folders.push(entry?.path().join("src"));
        }
    }
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            let name = path.file_name().unwrap_or_default();
            if path.is_dir() {
                if name != "tests" {
                    folders.push(path);
                }
            } else if path.extension().is_some_and(|one| one == "rs") && name != "tests.rs" {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

struct Source<'a> {
    file: &'a str,
    desktop: bool,
    english: &'a Messages,
    used: &'a mut BTreeSet<String>,
    problems: &'a mut Vec<String>,
}

impl Source<'_> {
    /// `for_us` is true where a text is not for the user.
    fn walk(&mut self, tokens: TokenStream, for_us: bool) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        let mut at = 0;
        while let Some(token) = tokens.get(at) {
            at += 1;
            match token {
                TokenTree::Punct(sign) if sign.as_char() == '#' => {
                    // An attribute, and maybe the tests after it. One for the
                    // whole file has an exclamation mark.
                    if matches!(tokens.get(at), Some(TokenTree::Punct(sign)) if sign.as_char() == '!')
                    {
                        at += 1;
                    }
                    if let Some(TokenTree::Group(group)) = tokens.get(at) {
                        at += 1;
                        if group.stream().to_string().replace(' ', "") == "cfg(test)" {
                            at = after_item(&tokens, at);
                        }
                    }
                }
                TokenTree::Ident(name) if is_macro(&tokens, at) => {
                    let name = name.to_string();
                    if let Some(TokenTree::Group(group)) = tokens.get(at + 1) {
                        at += 2;
                        if matches!(name.as_str(), "say" | "word") {
                            self.say(group.stream(), group.span_open().start().line);
                        } else {
                            let for_us = for_us || FOR_US.contains(&name.as_str());
                            self.walk(group.stream(), for_us);
                        }
                    }
                }
                TokenTree::Ident(name) if name == "expect" => {
                    if let Some(TokenTree::Group(group)) = tokens.get(at) {
                        at += 1;
                        self.walk(group.stream(), true);
                    }
                }
                TokenTree::Group(group) => self.walk(group.stream(), for_us),
                TokenTree::Literal(literal) if self.desktop && !for_us => {
                    let Some(text) = string(&literal.to_string()) else {
                        continue;
                    };
                    if is_text(&text) {
                        let line = literal.span().start().line;
                        self.problems.push(format!(
                            "{}:{line}: “{text}” is a text in the code",
                            self.file
                        ));
                    }
                }
                _ => {}
            }
        }
    }

    /// `"name", value = ..., other = ...`
    fn say(&mut self, tokens: TokenStream, line: usize) {
        let mut parts: Vec<Vec<TokenTree>> = vec![Vec::new()];
        for token in tokens {
            match &token {
                TokenTree::Punct(sign) if sign.as_char() == ',' => parts.push(Vec::new()),
                _ => parts.last_mut().expect("there is one").push(token),
            }
        }
        let mut parts = parts.into_iter().filter(|part| !part.is_empty());
        let name = match parts.next().as_deref() {
            Some([TokenTree::Literal(name)]) => string(&name.to_string()),
            _ => None,
        };
        // The macro itself is written with signs in the place of a name.
        let Some(name) = name else { return };
        let mut values = BTreeSet::new();
        for part in parts {
            let mut part = part.into_iter();
            if let Some(TokenTree::Ident(value)) = part.next() {
                values.insert(value.to_string());
            }
            self.walk(part.collect(), false);
        }
        let place = format!("{}:{line}", self.file);
        match self.english.get(&name) {
            None => self
                .problems
                .push(format!("{place}: there is no message {name}")),
            Some(message) if message.values != values => self.problems.push(format!(
                "{place}: {name} wants the values {:?} and gets {values:?}",
                message.values
            )),
            Some(_) => {}
        }
        self.used.insert(name);
    }
}

fn is_macro(tokens: &[TokenTree], at: usize) -> bool {
    matches!(tokens.get(at), Some(TokenTree::Punct(sign)) if sign.as_char() == '!')
        && matches!(tokens.get(at + 1), Some(TokenTree::Group(_)))
}

/// Behind the braces or the semicolon of the item that begins here.
fn after_item(tokens: &[TokenTree], at: usize) -> usize {
    let ends = |token: &TokenTree| match token {
        TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
        TokenTree::Punct(sign) => sign.as_char() == ';',
        _ => false,
    };
    let rest = tokens[at..].iter().position(ends);
    rest.map_or(tokens.len(), |rest| at + rest + 1)
}

/// The content of a string in the code, close enough to look at its words.
fn string(literal: &str) -> Option<String> {
    let raw = literal.strip_prefix('r').map(|rest| rest.trim_matches('#'));
    let inner = raw
        .unwrap_or(literal)
        .strip_prefix('"')?
        .strip_suffix('"')?;
    if raw.is_some() {
        return Some(inner.to_owned());
    }
    let mut text = String::new();
    let mut letters = inner.chars().peekable();
    while let Some(letter) = letters.next() {
        if letter != '\\' {
            text.push(letter);
            continue;
        }
        match letters.next()? {
            '\n' => while letters.next_if(|next| next.is_whitespace()).is_some() {},
            'n' => text.push('\n'),
            other => text.push(other),
        }
    }
    Some(text)
}

/// Whether somebody reads this, and no program: two words, or one that begins
/// with a capital letter.
fn is_text(text: &str) -> bool {
    // A word can sit next to a placeholder. A template with only
    // placeholders, such as a pair of numbers, has no words.
    if text.split_whitespace().nth(1).is_some() {
        let mut words = 0;
        let mut literal = false;
        for word in text.split_whitespace() {
            if word.starts_with('{') {
                words += 1;
                if let Some((_, rest)) = word.rsplit_once('}') {
                    literal |= rest.chars().any(char::is_alphabetic);
                }
            } else if word.chars().any(char::is_alphabetic) {
                words += 1;
                literal = true;
            }
        }
        return words > 1 && literal;
    }
    // A word between spaces can be a conjunction between list items.
    let trimmed = text.trim();
    if text != trimmed && !trimmed.is_empty() && trimmed.chars().all(char::is_lowercase) {
        return true;
    }
    let word = text.trim_end_matches(['…', '.', '!', '?', ':']);
    let mut letters = word.chars();
    if !letters.next().is_some_and(char::is_uppercase) {
        return false;
    }
    // Include two-letter buttons such as OK and No. Long words in capitals
    // are names such as DISPLAY.
    match letters.next() {
        Some(second) if letters.as_str().is_empty() => second.is_alphabetic(),
        Some(second) => second.is_lowercase() && letters.all(char::is_lowercase),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, text: &str) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// A desktop program with one source file.
    fn program(english: &str, code: &str) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        write(root.path(), "crates/core/src/lib.rs", "");
        write(root.path(), "crates/core/messages/en/a.ftl", english);
        write(root.path(), "apps/viareto/src/main.rs", code);
        root
    }

    const MESSAGES: &str = "# Ends it.\nquit = Quit\n## Links. $count is a number.\nlinks = \
                            { $count ->\n    [one] 1 link\n   *[other] { $count } links\n}\n";
    const CODE: &str = r#"//! About this file.
        /// About this function.
        fn a() { b(&[say!("quit")]); say!("links", count = of(1, "key")); }
        #[cfg(test)]
        mod tests { fn t() { assert_eq!(a(), "Quit it now"); x("Two words"); } }
    "#;

    #[test]
    fn private_modules_of_the_linux_shells_are_checked_too() {
        let root = program(MESSAGES, CODE);
        let path = "shared/linux/panel.rs";
        write(root.path(), path, r#"fn show() { say!("missing"); }"#);
        let problem = check(root.path()).unwrap_err().to_string();
        assert!(
            problem.contains(path) && problem.contains("missing"),
            "{problem}"
        );
    }

    #[test]
    fn new_desktop_files_are_checked_without_a_list() {
        let root = program(MESSAGES, CODE);
        for path in [
            "apps/viareto/src/start.rs",
            "apps/viareto-launcher/src/main.rs",
            "apps/viareto/src/app/new/dialog.rs",
        ] {
            for label in [
                "A file",
                "A Shortcut",
                "{how}Before: {before}",
                "Find a setting",
                " or ",
                "OK",
                "No",
            ] {
                write(
                    root.path(),
                    path,
                    &format!("fn view() {{ show(\"{label}\"); }}"),
                );
                let error = check(root.path()).unwrap_err().to_string();
                assert!(error.contains(path) && error.contains(label), "{error}");
            }
            write(root.path(), path, "");
        }
    }

    #[test]
    fn a_label_on_loan_still_needs_a_message() {
        let code = CODE.replace("say!(\"quit\")", "word!(\"quit\")");
        let root = program(MESSAGES, &code);
        check(root.path()).unwrap();
        let code = code.replace("word!(\"quit\")", "word!(\"links\")");
        let root = program(MESSAGES, &code);
        let reason = check(root.path()).unwrap_err().to_string();
        assert!(reason.contains("links wants the values"), "{reason}");
    }

    #[test]
    fn only_the_compiler_sees_the_build_diagnostic() {
        let root = program(MESSAGES, CODE);
        let path = "apps/viareto/src/start.rs";
        write(root.path(), path, r#"compile_error!("choose a shell");"#);
        check(root.path()).unwrap();
        write(root.path(), path, r#"show!("choose a shell");"#);
        let reason = check(root.path()).unwrap_err().to_string();
        assert!(reason.contains("choose a shell"), "{reason}");
    }

    #[test]
    fn texts_and_code_that_fit_pass() {
        let root = program(MESSAGES, CODE);
        check(root.path()).unwrap();
        // Another language can miss a message.
        write(
            root.path(),
            "crates/core/messages/de/a.ftl",
            "quit = Beenden\n",
        );
        check(root.path()).unwrap();
    }

    #[test]
    fn a_translation_keeps_the_values_even_when_it_changes_the_forms() {
        let root = program(MESSAGES, CODE);
        let file = "crates/core/messages/ru/a.ftl";
        write(root.path(), file, "links = Ссылки\n");
        let error = check(root.path()).unwrap_err().to_string();
        assert!(
            error.contains("ru/a.ftl: links leaves out $count"),
            "{error}"
        );
        write(
            root.path(),
            file,
            "links = { $count ->\n    [one] { $count } ссылка\n    [few] { $count } ссылки\n   *[other] { $count } ссылок\n}\n",
        );
        check(root.path()).unwrap();
    }

    #[test]
    fn every_mistake_is_named() {
        for (messages, code, why) in [
            (
                MESSAGES.replace("# Ends it.\n", ""),
                CODE.to_owned(),
                "quit has no comment",
            ),
            (
                MESSAGES.replace("quit =", "end ="),
                CODE.to_owned(),
                "no message quit",
            ),
            (
                MESSAGES.to_owned(),
                CODE.replace("say!(\"quit\")", ""),
                "nobody uses quit",
            ),
            (
                MESSAGES.to_owned(),
                CODE.replace("count =", "all ="),
                "links wants the values",
            ),
            (
                MESSAGES.to_owned(),
                CODE.replace("\"key\"", "\"Two words\""),
                "a text in the code",
            ),
            (
                MESSAGES.to_owned(),
                CODE.replace("\"key\"", "\"Close\""),
                "a text in the code",
            ),
            (
                MESSAGES.to_owned() + "\nbroken = { $x",
                CODE.to_owned(),
                "cannot be read",
            ),
            (
                MESSAGES.to_owned() + "\nquit = Again\n",
                CODE.to_owned(),
                "is there twice",
            ),
        ] {
            let root = program(&messages, &code);
            let error = check(root.path()).unwrap_err().to_string();
            assert!(error.contains(why), "{why}:\n{error}");
        }
        let root = program(MESSAGES, CODE);
        let german = "quit = { $name } beenden\nother = Mehr\n";
        write(root.path(), "crates/core/messages/de/a.ftl", german);
        let error = check(root.path()).unwrap_err().to_string();
        assert!(error.contains("quit has no $name"), "{error}");
        assert!(error.contains("English has no other"), "{error}");
    }

    #[test]
    fn a_text_is_told_from_a_key() {
        for text in [
            "Quit",
            "Settings…",
            "{count} links",
            ", mode {name}",
            "by the rule",
            "Find a setting",
        ] {
            assert!(is_text(text), "{text}");
        }
        for text in [
            "quit",
            "become-default",
            "PRIMARY",
            "tray/{key}",
            ", ",
            "{a} {b}",
            "a",
            "",
        ] {
            assert!(!is_text(text), "{text}");
        }
    }
}

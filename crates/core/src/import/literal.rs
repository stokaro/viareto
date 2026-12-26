//! Reads the literals of a JavaScript or JSON file without running it.
//!
//! The configuration of Finicky is a program. What it says with literals can
//! be read: texts, lists, objects, expressions, constants with such values,
//! and calls with such arguments. Everything else is [`Value::Function`] or
//! [`Value::Other`] with its lines, for the report.

use std::collections::BTreeMap;

/// Values inside each other, and constants that lead to others.
const MOST_NESTED: usize = 60;

/// Constants that name each other can stand for more values than fit into the
/// memory.
const MOST_VALUES: usize = 200_000;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    Text(String),
    Regex {
        source: String,
        flags: String,
    },
    List(Vec<Item>),
    Object(Vec<(String, Item)>),
    /// `finicky.matchHostnames("a.example")`.
    Call {
        name: String,
        arguments: Vec<Item>,
    },
    Function,
    /// Code that only a run could tell the value of.
    Other,
}

/// A value with its first and its last line.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub value: Value,
    pub lines: (usize, usize),
}

impl Item {
    pub fn text(&self) -> Option<&str> {
        match &self.value {
            Value::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn is(&self, wanted: bool) -> bool {
        self.value == Value::Bool(wanted)
    }

    /// The field of an object. The last one counts, as in the language.
    pub fn get(&self, name: &str) -> Option<&Item> {
        let Value::Object(fields) = &self.value else {
            return None;
        };
        let mut fields = fields.iter().rev();
        fields.find(|(key, _)| key == name).map(|(_, item)| item)
    }

    pub fn text_of(&self, name: &str) -> Option<&str> {
        let text = self.get(name)?.text()?.trim();
        (!text.is_empty()).then_some(text)
    }

    /// The items of a list. A single value counts as a list of one.
    pub fn items(&self) -> &[Item] {
        match &self.value {
            Value::List(items) => items,
            _ => std::slice::from_ref(self),
        }
    }

    /// The items of a list in a field, or nothing.
    pub fn list_of(&self, name: &str) -> &[Item] {
        match self.get(name) {
            Some(Item {
                value: Value::List(items),
                ..
            }) => items,
            _ => &[],
        }
    }

    /// "line 4" or "lines 4 to 9".
    pub fn place(&self) -> String {
        match self.lines {
            (first, last) if first == last => format!("line {first}"),
            (first, last) => format!("lines {first} to {last}"),
        }
    }
}

/// The value that a file exports or, in a JSON file, the value that it is.
pub fn read(content: &str) -> Result<Item, String> {
    let tokens = scan(content)?;
    let mut reader = Reader {
        tokens,
        at: 0,
        names: BTreeMap::new(),
        short: BTreeMap::new(),
        nested: 0,
        count: 0,
    };
    reader.at = reader.find_root()?;
    let item = reader.expression();
    match reader.broken() {
        Some(line) => Err(format!("a bracket that opens in line {line} never closes")),
        None => Ok(item),
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Word(String),
    /// One character, `=>` or `...`.
    Sign(&'static str),
    Text(String),
    /// A text with `${…}` in it.
    Filled,
    Number(f64),
    Regex(String, String),
    End,
}

#[derive(Clone, Debug)]
struct Token {
    kind: Kind,
    line: usize,
}

/// The signs that tell something about the structure. Every other one is "·".
const SIGNS: [&str; 17] = [
    "=>", "...", "{", "}", "[", "]", "(", ")", ",", ":", ";", "=", ".", "+", "-", "?", "!",
];

struct Scanner<'a> {
    rest: &'a str,
    line: usize,
}

impl Scanner<'_> {
    fn next(&mut self) -> Option<char> {
        let next = self.rest.chars().next()?;
        self.rest = &self.rest[next.len_utf8()..];
        self.line += usize::from(next == '\n');
        Some(next)
    }

    fn peek(&self) -> Option<char> {
        self.rest.chars().next()
    }

    fn skip(&mut self, count: usize) {
        for _ in 0..count {
            self.next();
        }
    }

    /// Passes over white space and comments.
    fn skip_blank(&mut self) -> Result<(), String> {
        loop {
            if self.rest.starts_with("//") {
                while self.peek().is_some_and(|next| next != '\n') {
                    self.next();
                }
            } else if self.rest.starts_with("/*") {
                let first = self.line;
                self.skip(2);
                while !self.rest.starts_with("*/") {
                    self.next()
                        .ok_or_else(|| format!("the comment in line {first} never ends"))?;
                }
                self.skip(2);
            } else if self.peek().is_some_and(char::is_whitespace) {
                self.next();
            } else {
                return Ok(());
            }
        }
    }

    /// The text up to its closing quote. `None` when it has a part that only
    /// a run could fill in.
    fn text(&mut self, quote: char) -> Result<Option<String>, String> {
        let first = self.line;
        let broken = || format!("the text in line {first} never ends");
        let mut text = Some(String::new());
        loop {
            let next = self.next().ok_or_else(broken)?;
            let mut push = |next: char| {
                if let Some(text) = &mut text {
                    text.push(next);
                }
            };
            match next {
                next if next == quote => return Ok(text),
                '\n' if quote != '`' => return Err(broken()),
                '\\' => {
                    if let Some(next) = self.escape().ok_or_else(broken)? {
                        push(next);
                    }
                }
                '$' if quote == '`' && self.peek() == Some('{') => {
                    text = None;
                    self.next();
                    self.filling().ok_or_else(broken)?;
                }
                next => push(next),
            }
        }
    }

    /// The code in `${…}`.
    fn filling(&mut self) -> Option<()> {
        let mut open = 1;
        while open > 0 {
            match self.next()? {
                '{' => open += 1,
                '}' => open -= 1,
                quote @ ('"' | '\'' | '`') => {
                    self.text(quote).ok()?;
                }
                _ => {}
            }
        }
        Some(())
    }

    /// The character after a backslash. Nothing for a line that goes on.
    fn escape(&mut self) -> Option<Option<char>> {
        Some(Some(match self.next()? {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'b' => '\u{8}',
            'f' => '\u{c}',
            'v' => '\u{b}',
            '0' => '\0',
            '\n' => return Some(None),
            'x' => char::from_u32(self.digits(2)?)?,
            'u' if self.peek() == Some('{') => {
                let end = self.rest.find('}')?;
                let number = u32::from_str_radix(&self.rest[1..end], 16).ok()?;
                self.skip(end + 1);
                char::from_u32(number)?
            }
            'u' => {
                let first = self.digits(4)?;
                let is_half = (0xD800..0xDC00).contains(&first);
                if is_half && self.rest.starts_with("\\u") {
                    self.skip(2);
                    let second = self.digits(4)?.checked_sub(0xDC00)?;
                    char::from_u32(0x10000 + ((first - 0xD800) << 10) + second)?
                } else {
                    char::from_u32(first).unwrap_or(char::REPLACEMENT_CHARACTER)
                }
            }
            other => other,
        }))
    }

    fn digits(&mut self, count: usize) -> Option<u32> {
        let number = u32::from_str_radix(self.rest.get(..count)?, 16).ok()?;
        self.skip(count);
        Some(number)
    }

    /// A regular expression after its first slash.
    fn regex(&mut self) -> Result<Kind, String> {
        let first = self.line;
        let mut source = String::new();
        let mut is_class = false;
        loop {
            match self.next() {
                None | Some('\n') => {
                    return Err(format!("the expression in line {first} never ends"));
                }
                Some('\\') => {
                    source.push('\\');
                    source.extend(self.next());
                    continue;
                }
                Some('/') if !is_class => break,
                Some(next) => {
                    is_class = next == '[' || is_class && next != ']';
                    source.push(next);
                }
            }
        }
        Ok(Kind::Regex(source, self.word()))
    }

    fn word(&mut self) -> String {
        let is_part = |next: char| next.is_alphanumeric() || matches!(next, '_' | '$');
        let mut word = String::new();
        while let Some(next) = self.peek().filter(|next| is_part(*next)) {
            word.push(next);
            self.next();
        }
        word
    }

    fn number(&mut self) -> Kind {
        let mut text = String::new();
        while let Some(next) = self.peek() {
            let is_part = next.is_ascii_alphanumeric()
                || matches!(next, '.' | '_')
                || matches!(next, '+' | '-') && text.ends_with(['e', 'E']);
            if !is_part {
                break;
            }
            text.push(next);
            self.next();
        }
        Kind::Number(text.replace('_', "").parse().unwrap_or(f64::NAN))
    }
}

fn scan(content: &str) -> Result<Vec<Token>, String> {
    let mut scanner = Scanner {
        rest: content.strip_prefix('\u{feff}').unwrap_or(content),
        line: 1,
    };
    let mut tokens: Vec<Token> = Vec::new();
    loop {
        scanner.skip_blank()?;
        let line = scanner.line;
        let Some(next) = scanner.peek() else {
            let kind = Kind::End;
            tokens.push(Token { kind, line });
            return Ok(tokens);
        };
        let kind = match next {
            '"' | '\'' | '`' => {
                scanner.next();
                scanner.text(next)?.map_or(Kind::Filled, Kind::Text)
            }
            '/' if starts_value(tokens.last()) => {
                scanner.next();
                scanner.regex()?
            }
            next if next.is_ascii_digit() => scanner.number(),
            next if next.is_alphabetic() || matches!(next, '_' | '$') => Kind::Word(scanner.word()),
            _ => {
                let mut signs = SIGNS.into_iter();
                let sign = signs.find(|sign| scanner.rest.starts_with(sign));
                scanner.skip(sign.map_or(1, str::len));
                Kind::Sign(sign.unwrap_or("·"))
            }
        };
        tokens.push(Token { kind, line });
    }
}

/// Whether a slash after this token begins an expression and divides nothing.
fn starts_value(before: Option<&Token>) -> bool {
    match before.map(|token| &token.kind) {
        None => true,
        Some(Kind::Sign(sign)) => !matches!(*sign, ")" | "]" | "}"),
        Some(Kind::Word(word)) => {
            matches!(word.as_str(), "return" | "typeof" | "case" | "in" | "of")
        }
        Some(_) => false,
    }
}

struct Reader {
    tokens: Vec<Token>,
    at: usize,
    /// Where the value of each constant of the file begins.
    names: BTreeMap<String, usize>,
    /// The names from `const { name } = object`, with the object.
    short: BTreeMap<String, String>,
    nested: usize,
    count: usize,
}

impl Reader {
    fn kind(&self, at: usize) -> &Kind {
        // The last token is the end.
        &self.tokens[at.min(self.tokens.len() - 1)].kind
    }

    fn is(&self, at: usize, sign: &str) -> bool {
        matches!(self.kind(at), Kind::Sign(it) if *it == sign)
    }

    fn is_word(&self, at: usize, word: &str) -> bool {
        matches!(self.kind(at), Kind::Word(it) if it == word)
    }

    fn line(&self, at: usize) -> usize {
        self.tokens[at.min(self.tokens.len() - 1)].line
    }

    /// Where the exported value begins. Notes the constants on the way.
    fn find_root(&mut self) -> Result<usize, String> {
        if self.is(0, "{") || self.is(0, "[") {
            return Ok(0);
        }
        let mut root = None;
        let mut at = 0;
        while *self.kind(at) != Kind::End {
            if self.is(at, "{") || self.is(at, "[") || self.is(at, "(") {
                at = self.after_bracket(at);
                continue;
            }
            let is_name = ["const", "let", "var"]
                .iter()
                .any(|word| self.is_word(at, word));
            if is_name && self.is(at + 1, "{") {
                self.note_short_names(at + 1);
            }
            if let (true, Kind::Word(name)) = (is_name, self.kind(at + 1).clone()) {
                // A type can be between the name and its value.
                let mut value = at + 2;
                while !matches!(self.kind(value), Kind::End | Kind::Sign("=" | ";")) {
                    value += 1;
                }
                if self.is(value, "=") {
                    self.names.insert(name, value + 1);
                    at = value + 1;
                    continue;
                }
            }
            if self.is_word(at, "export") && self.is_word(at + 1, "default") {
                root = Some(at + 2);
            }
            let is_module = self.is_word(at, "module")
                && self.is(at + 1, ".")
                && self.is_word(at + 2, "exports")
                && self.is(at + 3, "=");
            if is_module {
                root = Some(at + 4);
            }
            at += 1;
        }
        root.ok_or_else(|| "it exports no configuration".to_owned())
    }

    /// Reads `{ one, two: other } = object`.
    fn note_short_names(&mut self, start: usize) {
        let end = self.after_bracket(start);
        let Kind::Word(object) = self.kind(end + 1).clone() else {
            return;
        };
        if !self.is(end, "=") {
            return;
        }
        let mut at = start + 1;
        while let Kind::Word(field) = self.kind(at).clone() {
            let mut name = field.clone();
            if self.is(at + 1, ":")
                && let Kind::Word(other) = self.kind(at + 2)
            {
                name.clone_from(other);
                at += 2;
            }
            self.short.insert(name, format!("{object}.{field}"));
            at += 2;
        }
    }

    /// The place after the bracket that closes the one here.
    fn after_bracket(&self, start: usize) -> usize {
        let mut open = 0_usize;
        for at in start..self.tokens.len() {
            match self.kind(at) {
                Kind::Sign("{" | "[" | "(") => open += 1,
                Kind::Sign("}" | "]" | ")") => {
                    open = open.saturating_sub(1);
                    if open == 0 {
                        return at + 1;
                    }
                }
                _ => {}
            }
        }
        self.tokens.len() - 1
    }

    /// The line of a bracket without its other half.
    fn broken(&self) -> Option<usize> {
        let mut open = Vec::new();
        for token in &self.tokens {
            match token.kind {
                Kind::Sign("{" | "[" | "(") => open.push(token.line),
                Kind::Sign("}" | "]" | ")") => {
                    open.pop();
                }
                _ => {}
            }
        }
        open.pop()
    }

    fn ends_value(&self, at: usize) -> bool {
        matches!(
            self.kind(at),
            Kind::End | Kind::Sign("," | ";" | ")" | "]" | "}")
        )
    }

    fn skip_value(&mut self) {
        while !self.ends_value(self.at) {
            self.at = if self.is(self.at, "{") || self.is(self.at, "[") || self.is(self.at, "(") {
                self.after_bracket(self.at)
            } else {
                self.at + 1
            };
        }
    }

    fn expression(&mut self) -> Item {
        let start = self.at;
        self.nested += 1;
        self.count += 1;
        let mut value = if self.nested > MOST_NESTED || self.count > MOST_VALUES {
            Value::Other
        } else {
            self.simple()
        };
        self.nested -= 1;
        while value != Value::Function && !self.ends_value(self.at) {
            // A line without a semicolon ends before the next word.
            let is_next = self.line(self.at) > self.line(self.at.max(1) - 1);
            if is_next && matches!(self.kind(self.at), Kind::Word(_)) {
                break;
            }
            if self.is_word(self.at, "as") || self.is_word(self.at, "satisfies") {
                self.skip_value();
                break;
            }
            if self.is(self.at, "+") && matches!(value, Value::Text(_)) {
                self.at += 1;
                value = match (value, self.simple()) {
                    (Value::Text(one), Value::Text(two)) => Value::Text(one + &two),
                    _ => Value::Other,
                };
                continue;
            }
            value = Value::Other;
            self.skip_value();
        }
        let last = self.at.max(start + 1) - 1;
        Item {
            value,
            lines: (self.line(start), self.line(last)),
        }
    }

    fn simple(&mut self) -> Value {
        let at = self.at;
        self.at += 1;
        match self.kind(at).clone() {
            Kind::Text(text) => Value::Text(text),
            Kind::Number(number) => Value::Number(number),
            Kind::Regex(source, flags) => Value::Regex { source, flags },
            Kind::Sign("[") => self.list(),
            Kind::Sign("{") => self.object(),
            Kind::Sign("(") => {
                let after = self.after_bracket(at);
                if self.is_arrow(after) {
                    self.at = at;
                    return self.function();
                }
                let item = self.expression();
                self.at = after;
                item.value
            }
            Kind::Sign("-") => match self.simple() {
                Value::Number(number) => Value::Number(-number),
                _ => Value::Other,
            },
            Kind::Word(word) => match word.as_str() {
                "null" | "undefined" => Value::Null,
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                "function" | "async" => {
                    self.at = at;
                    self.function()
                }
                _ if self.is(at + 1, "=>") => {
                    self.at = at;
                    self.function()
                }
                _ => self.named(word),
            },
            Kind::Filled | Kind::Sign(_) => Value::Other,
            Kind::End => {
                self.at = at;
                Value::Other
            }
        }
    }

    /// Whether the parameters of a function end here. A type can follow them.
    fn is_arrow(&self, mut at: usize) -> bool {
        if self.is(at, ":") {
            while !self.ends_value(at) && !self.is(at, "=>") && !self.is(at, "=") {
                at += 1;
            }
        }
        self.is(at, "=>")
    }

    fn function(&mut self) -> Value {
        self.skip_value();
        Value::Function
    }

    /// A constant, a field of one, or a call.
    fn named(&mut self, word: String) -> Value {
        let mut path = vec![word];
        while self.is(self.at, ".") {
            let Kind::Word(word) = self.kind(self.at + 1).clone() else {
                break;
            };
            path.push(word);
            self.at += 2;
        }
        if self.is(self.at, "(") {
            let after = self.after_bracket(self.at);
            self.at += 1;
            let arguments = match self.list_to(")") {
                Value::List(items) => items,
                _ => Vec::new(),
            };
            self.at = after;
            let name = path.join(".");
            let name = self.short.get(&name).cloned().unwrap_or(name);
            return Value::Call { name, arguments };
        }
        let Some(value) = self.names.get(&path[0]).copied() else {
            return Value::Other;
        };
        let back = std::mem::replace(&mut self.at, value);
        let mut item = self.expression();
        self.at = back;
        for name in &path[1..] {
            match item.get(name) {
                Some(field) => item = field.clone(),
                None => return Value::Other,
            }
        }
        item.value
    }

    fn list(&mut self) -> Value {
        self.list_to("]")
    }

    fn list_to(&mut self, end: &str) -> Value {
        let mut items = Vec::new();
        loop {
            if self.is(self.at, end) || *self.kind(self.at) == Kind::End {
                self.at += 1;
                return Value::List(items);
            }
            if self.is(self.at, ",") {
                self.at += 1;
                continue;
            }
            let is_spread = self.is(self.at, "...");
            self.at += usize::from(is_spread);
            let before = self.at;
            let item = self.expression();
            match item.value {
                Value::List(inner) if is_spread => items.extend(inner),
                _ => items.push(item),
            }
            // A bracket that does not fit here.
            self.at += usize::from(self.at == before);
        }
    }

    fn object(&mut self) -> Value {
        let mut fields: Vec<(String, Item)> = Vec::new();
        loop {
            let at = self.at;
            match self.kind(at).clone() {
                Kind::Sign("}") | Kind::End => {
                    self.at += 1;
                    return Value::Object(fields);
                }
                Kind::Sign(",") => self.at += 1,
                Kind::Sign("...") => {
                    self.at += 1;
                    let item = self.expression();
                    match item.value {
                        Value::Object(inner) => fields.extend(inner),
                        _ => fields.push(("...".to_owned(), item)),
                    }
                }
                Kind::Word(name) | Kind::Text(name) => {
                    self.at += 1;
                    let item = if self.is(self.at, ":") {
                        self.at += 1;
                        self.expression()
                    } else if self.ends_value(self.at) {
                        // `{ match }` is short for `{ match: match }`.
                        self.at = at;
                        self.expression()
                    } else {
                        // `match(url) { … }`, also after `async`.
                        self.skip_value();
                        Item {
                            value: Value::Function,
                            lines: (self.line(at), self.line(self.at - 1)),
                        }
                    };
                    fields.push((name, item));
                }
                _ => {
                    self.at += 1;
                    self.skip_value();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value(content: &str) -> Value {
        read(content).unwrap().value
    }

    fn text(text: &str) -> Value {
        Value::Text(text.to_owned())
    }

    #[test]
    fn json_with_comments_and_commas_at_the_end_is_read() {
        let item = read(
            "\u{feff}{ // a comment\n \"a\": [1, -2.5e1, true, null,], /* and\n another */ \
             \"b\": \"x\\u00e9\\ud83d\\ude00\\n\", }",
        )
        .unwrap();
        let list = item.list_of("a").iter().map(|item| item.value.clone());
        let expected = [
            Value::Number(1.0),
            Value::Number(-25.0),
            Value::Bool(true),
            Value::Null,
        ];
        assert_eq!(list.collect::<Vec<_>>(), expected);
        assert_eq!(item.get("b").unwrap().value, text("xé😀\n"));
        assert_eq!(item.get("c"), None);
        assert_eq!(item.lines, (1, 3));
    }

    #[test]
    fn both_ways_to_export_and_constants_are_known() {
        let config = "import type { FinickyConfig } from '/a/finicky.d.ts';\n\
            const hosts: string[] = ['a.example', `b.example`]\n\
            const names = { work: \"Google Chrome\" + ':Work' } as const;\n\
            const rule = {\n match: [...hosts, /c\\/[/]d/i],\n browser: names.work };\n\
            function helper(a, b) { return a / b / 2; }\n\
            export default { handlers: [rule, { ...rule, browser: null }] } \
            satisfies FinickyConfig;";
        let item = read(config).unwrap();
        let [one, two] = item.list_of("handlers") else {
            panic!("{item:?}");
        };
        let matches: Vec<_> = one.list_of("match").iter().map(|it| &it.value).collect();
        let regex = Value::Regex {
            source: r"c\/[/]d".to_owned(),
            flags: "i".to_owned(),
        };
        assert_eq!(matches, [&text("a.example"), &text("b.example"), &regex]);
        assert_eq!(one.text_of("browser"), Some("Google Chrome:Work"));
        assert_eq!(two.get("browser").unwrap().value, Value::Null);
        assert_eq!(two.list_of("match").len(), 3);
        assert_eq!(
            value("module.exports = { a: 1 }"),
            value("export default { a: 1 }")
        );
    }

    #[test]
    fn code_is_never_run_and_has_its_lines() {
        let config = "const { matchDomains, matchHostnames: hosts } = finicky; export default {\n\
            a: (url: URL, { opener }): boolean => {\n return url.host === \"}\";\n },\n\
            b: url => url.href.includes(','),\n\
            c(url) { return `${url.host + \"}\"}`; },\n\
            async d() {},\n\
            e: function () { return 1 },\n\
            f: finicky.matchHostnames(['x.example', /y/]),\n\
            g: process.env.HOME,\n\
            h: 'a' + unknown,\n\
            i: yes ? 1 : 2,\n\
            j: `${a}`,\n\
            [k]: 1,\n\
            l: ('in' + 'side'),\n\
            m: new URL('https://a.example'),\n\
            n: hosts('z.example'), o: matchDomains(), p: other(),\n\
            }";
        let item = read(config).unwrap();
        for name in ["a", "b", "c", "d", "e", "async"] {
            let found = item.get(name).map(|item| &item.value);
            let expected = (name != "d").then_some(&Value::Function);
            assert_eq!(found, expected, "{name}");
        }
        assert_eq!(item.get("a").unwrap().place(), "lines 2 to 4");
        assert_eq!(item.get("b").unwrap().place(), "line 5");
        let Value::Call { name, arguments } = &item.get("f").unwrap().value else {
            panic!("no call");
        };
        assert_eq!(name, "finicky.matchHostnames");
        assert_eq!(arguments[0].items().len(), 2);
        for (name, call) in [
            ("n", "finicky.matchHostnames"),
            ("o", "finicky.matchDomains"),
            ("p", "other"),
        ] {
            let Value::Call { name, .. } = &item.get(name).unwrap().value else {
                panic!("no call");
            };
            assert_eq!(name, call);
        }
        for name in ["g", "h", "i", "j", "m"] {
            assert_eq!(item.get(name).unwrap().value, Value::Other, "{name}");
        }
        assert_eq!(item.get("k"), None);
        assert_eq!(item.text_of("l"), Some("inside"));
    }

    #[test]
    fn a_broken_file_says_where() {
        for (content, why) in [
            ("", "exports no configuration"),
            ("const a = 1;", "exports no configuration"),
            ("export default { a: [1, 2 }", "line 1 never closes"),
            ("{\n\"a\": \"b\n}", "text in line 2"),
            ("{ /* ", "comment in line 1"),
            ("{ a: /b\n }", "expression in line 1"),
            ("{ a: `b", "text in line 1"),
        ] {
            let error = read(content).unwrap_err();
            assert!(error.contains(why), "{content:?}: {error}");
        }
    }

    #[test]
    fn no_file_goes_on_forever() {
        // A constant that needs itself, and brackets inside each other.
        assert!(read("const a = [a, a]; export default a").is_ok());
        let deep = "[".repeat(100_000) + &"]".repeat(100_000);
        assert!(read(&deep).is_ok());
        for odd in [
            "{ : : }",
            "{ a: ) }",
            "[ } ]",
            "{ , , ... }",
            "[...]",
            "{ ( }",
        ] {
            let _ = read(odd);
        }
    }
}

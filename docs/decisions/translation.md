# Decision: the texts of the interface are Fluent files

Status: decided on 27 December 2026 for [#255](https://github.com/stokaro/viareto/issues/255), the first part of [#48](https://github.com/stokaro/viareto/issues/48).

## Question

In which form does Viareto keep its texts, so that somebody who does not write Rust can translate them, and with which library does it read them?

## Decision

- The format is [Fluent](https://projectfluent.org), read by [`fluent-bundle`](https://github.com/projectfluent/fluent-rs) (MIT or Apache-2.0). Firefox uses the same format for its interface, and the tools for translators know it.
- The files are in `crates/core/messages/LANGUAGE`, one for each part of the interface, and are compiled into the program. English is complete. Another language says what it has, and the rest comes out in English.
- The code asks for a text by its name: `say!("menu-messages", count = messages)`. `cargo xtask texts` compares the names and the values of the code with the files.
- `viareto-cli` speaks English. Its output is read by scripts and pasted into issues, and most tools of a terminal do the same.
- The report for somebody who helps stays English too.

## What the texts need

| Need | An example |
| --- | --- |
| Forms of the plural by the language | "1 link", "2 links"; Russian has three forms, Arabic six |
| Values in an order that the language chooses | "Opened in Firefox", "Firefox で開きました" |
| A comment for each text | What "Open" opens, and what `$place` is |
| A sentence in one piece | "Opened by the rule “Work”", not "Opened" and "by the rule" |
| The signs around a value in a language that runs from right to left | An address inside of an Arabic sentence |

Fluent has all five. A translator can also make a form of the plural, or any other choice, where English has none.

## Other ways

| Way | Why not |
| --- | --- |
| gettext, with the English text in the code | The code stays easy to read, and that speaks for it. But the text is its own name: two entries "Open" with two meanings need a trick, and a corrected comma in English loses every translation. Plural forms depend on one number only. The crate for the C library is one more thing to build on Windows and macOS |
| [`rust-i18n`](https://github.com/longbridge/rust-i18n) | Names and values in YAML, with a macro like ours. No forms of the plural |
| [`fluent-templates`](https://github.com/XAMPPRocky/fluent-templates), [`i18n-embed`](https://github.com/kellpossible/cargo-i18n) | They load Fluent files and choose the language. That is a hundred lines here, and the check of the names against the code is our own anyway |
| ICU MessageFormat with [ICU4X](https://github.com/unicode-org/icu4x) | The plural rules are there. A stable crate for whole messages is not |
| The formats of the platforms: string catalogs, resw and gettext | Three files for each language, and the core speaks as well |

## What it costs

Fluent brings about ten small crates, none with a toolkit. The texts are read once, when the first one is needed.

A name says less in the code than the sentence did. So the names begin with the place and say what the text is about, and the tests of the application still compare the English sentences.

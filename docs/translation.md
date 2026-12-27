# Translating Viareto

The texts of the interface are in [`crates/core/messages`](../crates/core/messages), one folder for each language. `en` is complete and is where a text begins. The format is [Fluent](https://projectfluent.org/fluent/guide/), and [the decision](decisions/translation.md) says why.

```ftl
# Opens the messages about problems. $count (number): how many there are.
menu-messages = { $count ->
    [one] Show 1 Message…
   *[other] Show { $count } Messages…
}
```

A text has a name, a comment that says where it stands, and values such as `$count`. English has the forms `one` and `other`. Your language has [its own](https://www.unicode.org/cldr/charts/latest/supplemental/language_plural_rules.html), such as `few` and `many`.

## Translate

1. Copy the files of `en` into a folder with the tag of your language, such as `de`, and translate what is behind the `=`. Leave the names and the values as they are. You need not keep the comments.
2. Add the language to `LANGUAGES` in [`crates/core/src/text.rs`](../crates/core/src/text.rs).
3. Run `cargo xtask texts`. It lists what is missing. Those texts come out in English, so a part is worth something too.

Write as the system writes in your language: take the words of its own settings for "Menu Bar", "Notification Area" or "Login Items", its form of address, and its signs for quotes. Texts can be longer than in English. A menu entry should stay short, everything else wraps.

What Viareto does not translate: its own name, the names of browsers and apps, what the user has written, and what the system says in an error.

## Write a text in the code

- Put it into the file of its place in `en`, with a comment for somebody who does not see the window: where it stands, what a button does, and what each value is.
- Ask for it with `say!("name", value = ...)`. Pass a number as a number.
- Keep a sentence in one piece. Two sentences can follow each other, but nothing is added to the middle or the end of one.
- Where the systems have different words, write one text for each.
- Words for the search of the settings are one text, with commas between them. A translator can put others there.

`cargo xtask check` fails on a name that no file has, on a text that nobody asks for, on values that do not fit, on a text without a comment, and on a text in the code. The last one looks only at the files in the list `MOVED` of `xtask/src/texts.rs`, until all of them are there.

`viareto-cli` speaks English, and so does the report for somebody who helps.

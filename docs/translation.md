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

The program includes [English](../crates/core/messages/en) and [Russian](../crates/core/messages/ru). It reads each language when first used. At startup the application takes the first supported language in [the system’s order](reference/platforms.md#preferred-languages). A regional tag such as `ru-RU` or `ru_RU.UTF-8` selects Russian. A list with no match selects English. **Language** in General [overrides the choice](settings.md#format) for this computer. The [window tests](../apps/viareto/tests/windows.rs) exercise the translation on every desktop.

The desktop keeps regional formats separate from the language of a sentence. Fluent chooses a plural form with the original number. It groups the digits of a count of 1,000 or more according to the region only when writing it. A failure to read the format leaves all the digits in place. Pass addresses, identifiers and text from a script as strings so they stay as written. The CLI and the support report leave numbers ungrouped.

In the history, the words for today and yesterday follow the interface language. Other days and the time of day use the calendar of the desktop. Changing the language does not change the date format or the clock.

In Russian, 1 and 21 take the same form of the noun, but a button that acts on a single rule must say so only for 1. Use `[1]` for exactly one item and `[one]` for the grammatical form. See `remove-rules-title` in [the Russian settings](../crates/core/messages/ru/settings.ftl). Leave the number as a value even in the `[one]` branch.

## Translate

1. Copy the files of `en` into a folder with the tag of your language, such as `de`, and translate what is behind the `=`. Leave the names and the values as they are. You need not keep the comments.
2. Add the language to `LANGUAGES` in [`crates/core/src/text.rs`](../crates/core/src/text.rs) and to `CFBundleLocalizations` in [Info.plist](../apps/viareto/macos/Info.plist). Give it its name in its own language. For a language written from right to left, set `is_rtl` on its entry. This asks Fluent to isolate inserted values and tells the shell which way to arrange the controls.
3. Run `cargo xtask texts`. It lists missing messages for each language. An absent message uses English. A translated message must keep the original set of values, including the text of any error. The order and number of uses of a value can change.
4. Run `cargo xtask gui-capture` on a test desktop. The [translation pictures](../screenshots/translation) show the rule editor with a domain and a parameter, and the settings.

Write as the system writes in your language: take the words of its own settings for "Menu Bar", "Notification Area" or "Login Items", its form of address, and its signs for quotes. Texts can be longer than in English. A menu entry should stay short, everything else wraps.

What Viareto does not translate: its own name, the names of browsers and apps, what the user has written, and what the system says in an error.

## Texts that macOS displays

Translate [apple.ftl](../crates/core/messages/en/apple.ftl) for the [Services menu](interface.md#the-services-menu-on-macos) and [Shortcuts](shortcuts.md). macOS reads these tables even when Viareto is closed. **Language** in General affects Viareto's own windows and menus. The app showing a service and the system running a shortcut can use another language.

Use plain text and include each value exactly once. You can move a value within the sentence. Leave the names of the values intact. The bundle build turns `{ $browser }` into a field in a shortcut, and `{ $reason }` into a place for an error message. The build rejects raw dollar and percent signs and includes English for missing messages.

The English text doubles as a lookup key. When changing a service, update the declaration in [Info.plist](../apps/viareto/macos/Info.plist) too. For an action, keep the English text in step with the [Swift source](../crates/platform-macos/shortcuts). The three `intent-sandbox-` messages replace the corresponding `intent-` messages for opening links and starting a browser in the sandboxed build. Translate both versions. The [bundle build](development.md#trying-the-macos-application) checks the complete set of keys against the service declarations and the strings that Xcode extracted. On the macOS picture runner, AppKit must also offer both translated service names for a selected link. This check covers the system menu. The separate Shortcuts check reads the actions and their resources without running a user shortcut.

## Check the layout

The [layout examples](../apps/viareto/src/app/tests/layout.rs) start with the actual General page in English. They change the visible words in that page and the names of all pages. The names of languages in the menu keep their own spelling.

- `general-long` uses longer English phrases. Each replacement has at least 40 percent more characters than the original. The test counts Unicode characters for each string, including the button, search prompt and choices. Width depends on the system font.
- `general-rtl` uses Arabic for the same controls. Check the side of the navigation, the names beside the pop-ups, the check boxes, the warning and the alignment of a second line. Viareto and the names of the systems stay in Latin script.

Both examples run only in the tests. They exercise one page, with the same keys, choices and actions. Arabic is not in the language menu. `cargo xtask gui-capture` draws them on a test desktop in both appearances. The GNOME test image includes [Noto Sans Arabic](https://packages.fedoraproject.org/pkgs/google-noto-fonts/google-noto-sans-arabic-fonts/). The GTK test asks [Pango](https://docs.gtk.org/Pango/method.Layout.get_unknown_glyphs_count.html) for missing glyphs in the visible labels. A row can fit even when every letter is a square.

The Plasma build draws the same ten frames in each appearance. These include the Apps page with two sample Slack workspaces and Diagnostics after the workspace list becomes unreadable, in both languages. Its test checks that the navigation drawer leaves room for the page and that the switch and language selector appear on the correct side of their labels in both directions.

## Write a text in the code

- Put it into the file of its place in `en`, with a comment for somebody who does not see the window: where it stands, what a button does, and what each value is.
- Ask for it with `say!("name", value = ...)`. Pass a number as a number.
- When a table or a system port needs a borrowed label without values, use `word!("name")`. It keeps one copy per language and reads the current language at each call.
- Keep a sentence in one piece. Two sentences can follow each other. When a part is optional, pass a flag and select on `true` and `false` in the same message. See `rule-line` in [editors.ftl](../crates/core/messages/en/editors.ftl).
- Where the systems have different words, write one text for each.
- Words for the search of a setting are one text, with commas between them. The application trims the spaces and ignores empty entries. A translator can put other words there.
- A shell receives the words from the application. Send back a reason for the application to explain, keeping the system’s own error message intact.

`cargo xtask check` fails on a name that no file has, on a text that nobody asks for, on values that do not fit, on a text without a comment, and on a text in the code. The last check looks for likely interface text in every Rust source file under `apps/viareto/src`, including new files. It skips tests and messages for the programmer, such as a failed assertion. It cannot tell every label from a key, so also check the wording when reviewing a change.

`viareto-cli` speaks English, and so does the report for somebody who helps. A script runs in the language of its caller. The editor translates the line number and the notice that its console is full. What the script writes or throws stays as it came.

Names and keys used to find browsers, profiles and modes must still work when the language changes. The default mode has the identity `default` in every language. When two computers change the same rule, the name of the extra copy in the shared file stays in English so both computers write the same thing. The message that explains the conflict uses the language of the window.

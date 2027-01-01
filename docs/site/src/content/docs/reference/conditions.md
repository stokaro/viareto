---
title: Conditions of a rule
description: Every kind of condition, what it matches, and how conditions and exceptions work together.
---

Viareto compares a link after it has [cleaned](/guides/clean-links/) it. It leaves out `https://`, a user name, and `www.` at the beginning. Capital and small letters count only in parameters and regular expressions.

## Conditions about the address

| In the editor | In the settings file | Matches | Example |
| --- | --- | --- | --- |
| **Domain** | `domain` | The site and everything below it | `example.com` matches `docs.example.com` |
| **Exact host** | `hostname` | Only this host | `example.com` does not match `docs.example.com` |
| **Site in any country** | `site` | The name under every ending | `youtube` matches `youtube.com` and `m.youtube.co.uk` |
| **Start of the link** | `prefix` | The beginning of the address | `github.com/stokaro/` |
| **Text in the link** | `contains` | Text anywhere in the address | `/issues/` |
| **Parameter** | `parameter` | A parameter after the `?` | `account=work` matches `?tab=1&account=work` |
| **Regular expression** | `regex` | An expression anywhere in the address | `^github\.com/[^/]+/[^/]+/pull/\d+` |

- **Ports.** `localhost` matches every port. `localhost:3000` matches only this one.
- **Parameters.** `account` alone matches any value. `*` stands for any text, as in `account=team-*`. A tracking parameter that Viareto removes cannot match.
- **Site in any country.** Somebody else may own the same name under another ending. Use a list of domains when that matters.
- **Files.** A web page on your computer is a link too. **Start of the link** can be its folder, such as `/Users/me/Reports/` or `C:\Users\me\Reports\`.

## Regular expressions

The expressions have the syntax of the [Rust `regex` library](https://docs.rs/regex/latest/regex/#syntax). Look-around, such as `(?=…)`, and references, such as `\1`, do not exist. The editor marks a mistake while you type.

An expression matches anywhere in the address. `^` ties it to the beginning and `$` to the end. `(?i)` at the beginning ignores capital and small letters. Do not write `https://` or `www.` after `^`, because Viareto compares without them.

## Conditions about the click

### Apps

**Clicked In** names the apps in which you click. One of them is enough. A link from an app that your system does not name matches no such rule, unless **Also when Viareto only guesses the app** is on.

### Held keys

**Held keys** matches when exactly these keys are down, such as <kbd>Shift</kbd>. **No key** matches a click without any. The key for the alternative browser is not offered, because it wins before any rule.

This works on a Mac, on Windows, and on Linux with X11. With Wayland no app can see the keys.

### Way it came

**Way it came** tells how the link reached Viareto: by a click in an app, from the clipboard, the share menu, a `viareto:` link, the command line, and more. On a Mac there are also Handoff, AirDrop, the Services menu, and automations. Links from AirDrop, Handoff, and the clipboard have no app.

### Window title

**Window title** matches text in the title of the window in which you clicked. It can tell two accounts of the same app apart, when the app writes the account into the title.

- **Mac:** only in the edition from viareto.com, after you allow it. The editor has the button for that.
- **Windows:** works without a permission.
- **Linux:** works with X11 and on KDE Plasma.

Viareto reads the title only when a link comes and a rule asks for it. It does not store it.

## Together and with exceptions

There are six kinds: the address, its parameters, held keys, the way, the window title, and the apps.

| Needed | The rule matches when |
| --- | --- |
| **One of each kind** | Of every kind in the rule, one condition fits |
| **All of them** | Every condition fits. Several apps count as one condition |
| **Any of them** | One condition fits, or one app |

An exception wins over everything. If one fits, the rule leaves the link out and the next rule is asked.

Something that Viareto does not know counts as not fitting.

| Rule | Link | Matches |
| --- | --- | --- |
| One of each kind: domains `a.example` and `b.example` | `https://b.example/` | Yes |
| One of each kind: domain `a.example`, app Chat | `https://a.example/` clicked in Mail | No |
| All of them: domain `a.example`, text `/x` | `https://a.example/` | No |
| Any of them: domain `a.example`, app Chat | `https://c.example/` clicked in Chat | Yes |
| The same, except text `/x` | `https://a.example/x` | No |

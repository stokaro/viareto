---
title: Conditions of a rule
description: Every kind of condition, what it matches, and how conditions and exceptions work together.
systems: [macOS, Windows, Linux]
needs: full
---

This page is for looking things up. If you want to learn how rules work, begin with [Work with rules](/guides/rules/) or take one of the [examples](/guides/rule-examples/).

Viareto compares a link after it has [cleaned](/guides/clean-links/) it, and without `https://`, a user name, and `www.` at the beginning. Whether a letter is capital or small counts only in parameters and regular expressions.

## Conditions about the address

| In the editor | In the settings file | Matches | Example |
| --- | --- | --- | --- |
| **Domain** | `domain` | The site and everything below it | `example.com` matches `docs.example.com` |
| **Exact host** | `hostname` | Only this host | `example.com` doesn't match `docs.example.com` |
| **Site in any country** | `site` | The name under every ending | `youtube` matches `youtube.com` and `m.youtube.co.uk` |
| **Start of the link** | `prefix` | The beginning of the address | `github.com/stokaro/` |
| **Text in the link** | `contains` | Text anywhere in the address | `/issues/` |
| **Parameter** | `parameter` | A parameter after the `?` | `account=work` matches `?tab=1&account=work` |
| **Regular expression** | `regex` | An expression anywhere in the address | `^github\.com/[^/]+/[^/]+/pull/\d+` |

### Ports

`localhost` matches every port. If you write one, as in `localhost:3000`, only this one matches.

### Parameters

`account` alone matches any value, and `*` stands for any text, as in `account=team-*`. A tracking parameter can't match, because Viareto removes it before your rules see the link.

### Sites in any country

Be careful with names that somebody else may own under another ending. If that matters (for a bank, say), use a list of domains.

### Files

A web page on your computer is a link too. **Start of the link** can be its folder, such as `/Users/me/Reports/` or `C:\Users\me\Reports\`.

## Regular expressions

The expressions have the syntax of the [Rust `regex` library](https://docs.rs/regex/latest/regex/#syntax), which has no look-around, such as `(?=…)`, and no references, such as `\1`. The editor marks a mistake while you type.

| To do this | Write |
| --- | --- |
| Match at the beginning only | `^` in front, as in `^wiki\.example/` |
| Match at the end only | `$` at the end, as in `\.pdf$` |
| Ignore capital and small letters | `(?i)` in front |

Without these, an expression matches anywhere in the address. Don't write `https://` or `www.` after `^`, because Viareto compares without them.

## Conditions about the click

### Apps

**Clicked In** names the apps in which you click, and one of them is enough. What if your system doesn't name the app? Then no such rule matches, unless **Also when Viareto only guesses the app** is on.

### Held keys

**Held keys** matches when exactly these keys are down, such as <kbd>Shift</kbd>, and **No key** matches a click without any. (You won't find the key for the alternative browser there, because it wins before any rule.)

This works on a Mac, on Windows, and on Linux with X11. With Wayland no app can see the keys.

### Way it came

**Way it came** tells how the link reached Viareto: by a click in an app, from the clipboard, the share menu, a `viareto:` link, the command line, and more. On a Mac there are also Handoff, AirDrop, the Services menu, and automations. Links from AirDrop, Handoff, and the clipboard have no app.

### Window title

**Window title** matches text in the title of the window in which you clicked. It can tell two accounts of the same app apart, when the app writes the account into the title.

| System | Does it work? |
| --- | --- |
| Mac | In the edition from viareto.com, after you allow it. The editor has the button for that |
| Windows | Yes, without a permission |
| Linux | With X11 and on KDE Plasma |

Viareto reads the title only when a link comes and a rule asks for it, and doesn't store it.

## Together and with exceptions

There are six kinds: the address, its parameters, held keys, the way, the window title, and the apps.

| Needed | The rule matches when |
| --- | --- |
| **One of each kind** | Of every kind in the rule, one condition fits |
| **All of them** | Every condition fits. Several apps count as one condition |
| **Any of them** | One condition fits, or one app |

An exception wins over everything: if one fits, the rule leaves the link out and the next rule is asked. And what Viareto doesn't know, such as the app on some systems, counts as not fitting.

Some examples, with `a.example` and `b.example` as sites:

| Rule | Link | Matches |
| --- | --- | --- |
| One of each kind: domains `a.example` and `b.example` | `https://b.example/` | Yes |
| One of each kind: domain `a.example`, app Chat | `https://a.example/` clicked in Mail | No |
| All of them: domain `a.example`, text `/x` | `https://a.example/` | No |
| Any of them: domain `a.example`, app Chat | `https://c.example/` clicked in Chat | Yes |
| The same, except text `/x` | `https://a.example/x` | No |

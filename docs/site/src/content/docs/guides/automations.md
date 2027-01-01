---
title: Run a program for a link
description: A rule can start a shortcut on a Mac, or a program or script on Windows and Linux.
---

A rule can hand its links to something of yours in place of a browser, for example to save articles for later.

| System | What a rule can start |
| --- | --- |
| Mac, edition from viareto.com | A shortcut of the Shortcuts app |
| Mac, edition from the App Store | Not available |
| Windows, Linux | A program or a script |

## Make the rule

1. Add a [rule](/guides/rules/) and its conditions.
2. Under **Open in**, choose **A Shortcut** or **A Program**.
3. Choose the shortcut, or the program and its arguments. Each line is one argument. `{context}` stands for the file described below.

## What it gets

Viareto writes a small JSON file and passes it on. It has the link, the link as it arrived, the app you clicked in, the keys you held, and the name of the rule:

```json
{
  "schema_version": 1,
  "link": "https://example.com/article",
  "arrived": "https://example.com/article?utm_source=mail",
  "channel": "click",
  "source": { "id": "com.example.mail", "name": "Mail Example", "confidence": "certain" },
  "keys": ["alt"],
  "rule": { "id": "rule-1", "name": "Save for later" }
}
```

In a shortcut, use the action "Read the File from a Rule". In a script, `viareto-cli context FILE --link` prints the link. This script adds each link to a file:

```sh
#!/bin/sh
link=$(viareto-cli context "$1" --link) || exit 1
printf '%s\n' "$link" >> "$HOME/links.txt"
```

Only your account can read the file, and Viareto deletes it when the program ends.

:::caution
A link is text from somebody else. Put it in quotes in a script, and never build a command from it.
:::

## If it fails

The link opens in your primary browser, and a message names the reason. That happens when the program does not start, ends with an error, or runs longer than 60 seconds.

Run a new shortcut once in the Shortcuts app before you use it in a rule. macOS may ask for a permission the first time, and the 60 seconds go on while it asks.

A rule that arrives from a file or another computer does not start anything until you open it and turn on **Allow this rule to run it**.

---
title: Run a program for a link
description: A rule can start a shortcut on a Mac, or a program or script on Windows and Linux.
systems: [macOS, Windows, Linux]
needs: full
---

Not every link has to end up in a browser. A rule can hand its links to something of yours instead, for example to save articles for later.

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

Viareto writes a small JSON file and passes it on. In the file are the link (also the way it arrived), the app you clicked in, the keys you held, and the name of the rule:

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

You don't have to read JSON yourself. In a shortcut, use the action "Read the File from a Rule". In a script, `viareto-cli context FILE --link` prints the link. This one adds each link to a list:

```sh
#!/bin/sh
link=$(viareto-cli context "$1" --link) || exit 1
printf '%s\n' "$link" >> "$HOME/links.txt"
```

Only your account can read the file, and Viareto deletes it when the program ends.

:::caution
A link is text from somebody else, and it can contain anything. Put it in quotes in a script, and never build a command from it.
:::

## If it fails

The link opens in your primary browser, and a message names the reason: the program didn't start, it ended with an error, or it ran longer than 60 seconds.

Run a new shortcut once in the Shortcuts app before you use it in a rule. The first time, macOS may ask for a permission, and the 60 seconds go on while it waits for you.

A rule from a file or from another computer doesn't start anything at first. Open it, look at what it runs, and turn on **Allow this rule to run it**.

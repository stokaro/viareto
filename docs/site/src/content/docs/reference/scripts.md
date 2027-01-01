---
title: Script objects
description: What a script gets, what it can change, and its limits.
---

[Change links with a script](/guides/scripts/) shows where scripts are and how to try them.

A script is the body of a JavaScript function. `return` ends it early. The value it returns does not count.

| Name | Meaning |
| --- | --- |
| `$.url` | The link, as a [`URL`](https://developer.mozilla.org/docs/Web/API/URL) object. Change it, or put another `URL` or a text in its place |
| `$.url.setAnyProtocol(scheme)` | Changes the scheme to any other one, such as the one of an app. `$.url.protocol` cannot do that for a web link |
| `$.sourceApp` | The app you clicked in, with `id`, `name`, and `isCertain`. `isCertain` is `false` when Viareto only guesses it. It is `undefined` when the app is not known |
| `URL`, `URLSearchParams` | The classes of the web standard |
| `crypto.randomUUID()` | A new random identifier |
| `console.log()` | Writes a line that you see in the editor and with `viareto-cli route`. `info`, `debug`, `warn`, and `error` do the same |

The language is complete: classes, regular expressions, dates, and `async` functions work. There are no timers, modules, files, programs, or network. A script remembers nothing for the next link.

## When it runs

1. Viareto takes the link out of redirect pages, follows a shortened link, and removes tracking parameters.
2. The script for every link runs.
3. The rules look at the link.
4. The script of the rule that matched runs. What it leaves opens.

## When it fails

The link goes on as it was before the script, and a message says why. This happens when the script:

- throws an error,
- leaves something that is not a link,
- runs longer than half a second,
- needs more than 64 MB of memory.

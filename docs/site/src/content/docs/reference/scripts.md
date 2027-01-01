---
title: Script objects
description: What a script gets, what it can change, and its limits.
systems: [macOS, Windows, Linux]
---

New to scripts? [Change links with a script](/guides/scripts/) shows where to write one and how to try it. This page is the list to look things up in.

A script is the body of a JavaScript function, so you can end it early with `return`. Viareto ignores the value you return and looks only at `$.url`.

| Name | Meaning |
| --- | --- |
| `$.url` | The link, as a [`URL`](https://developer.mozilla.org/docs/Web/API/URL) object. Change it, or put another `URL` or a text in its place |
| `$.url.setAnyProtocol(scheme)` | Changes the scheme to any other one, such as the one of an app. `$.url.protocol` can't do that for a web link |
| `$.sourceApp` | The app you clicked in, with `id`, `name`, and `isCertain`. `isCertain` is `false` when Viareto only guesses it. It is `undefined` when the app isn't known |
| `URL`, `URLSearchParams` | The classes of the web standard |
| `crypto.randomUUID()` | A new random identifier |
| `console.log()` | Writes a line that you see in the editor and with `viareto-cli route`. `info`, `debug`, `warn`, and `error` do the same |

You can use modern JavaScript: classes, regular expressions, dates, `async` functions. But you can't reach anything outside the link, so there are no timers, modules, files, or programs, and no network. And if you store something in a variable, it's gone at the next link.

## When it runs

1. Viareto takes the link out of redirect pages, follows a shortened link, and removes tracking parameters.
2. The script for every link runs.
3. The rules look at the link.
4. Does the rule that matched have a script? It runs now, and then the link opens.

## When it fails

The link goes on as it was before the script, and a message says why. That's the case when the script:

- throws an error,
- leaves something that isn't a link,
- runs longer than half a second,
- needs more than 64 MB of memory.

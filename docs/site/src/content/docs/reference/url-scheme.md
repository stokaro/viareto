---
title: Links that control Viareto
description: Open links in Viareto from launchers, scripts, and other apps with a viareto link.
---

Another app or a script can hand links to Viareto with a link that begins with `viareto:`. Your system starts Viareto for it.

```sh
open 'viareto:open?url=https%3A%2F%2Fexample.com%2F'            # Mac
xdg-open 'viareto:open?url=https%3A%2F%2Fexample.com%2F'        # Linux
Start-Process 'viareto:open?url=https%3A%2F%2Fexample.com%2F'   # PowerShell
```

| Command | What it does |
| --- | --- |
| `viareto:open` | Opens one link or several |
| `viareto:start` | Starts the primary browser without a link |

## What `open` takes

| Parameter | Value |
| --- | --- |
| `url` | The link, with `http`, `https`, or `file`. Repeat it for several links, at most 50 |
| `app` | The browser or app, by its name or identity. Your rules are then not asked |
| `profile` | A profile of that browser, by its name or identity |
| `private` | Opens a private window of that browser |
| `prompt` | Shows the picker. It cannot stand beside `app` |
| `background` | Leaves the browser behind the current window, where that is possible |

```text
viareto:open?url=https%3A%2F%2Fexample.com%2F&app=Firefox&private
viareto:open?url=https%3A%2F%2Fexample.com%2F&app=Google%20Chrome&profile=Work
viareto:open?url=https%3A%2F%2Fa.example%2F&url=https%3A%2F%2Fb.example%2F&prompt
```

Encode the link inside, as `encodeURIComponent` does in JavaScript. Otherwise a `&` or `#` in it ends the parameter. `viareto-cli browsers` prints the names and identities.

Without `app` and `prompt` the link goes the usual way, with your rules.

## What these links cannot do

Any web page can contain such a link, and browsers usually ask before they open it. So these links can open other links and nothing else. They change no setting, switch no mode, and start no program. `app` works only for installed browsers, for the apps of known services, and for apps that you have chosen in a rule or in the settings.

A link that is not clear opens nothing. A message in the menu says what is wrong with it.

# The `viareto:` scheme

A launcher, a script, a browser extension or a web page can hand links to Viareto with a link that begins with `viareto:`. The system starts Viareto for it when it does not run.

```sh
open 'viareto:open?url=https%3A%2F%2Fexample.com%2F'                      # macOS
xdg-open 'viareto:open?url=https%3A%2F%2Fexample.com%2F'                  # Linux
Start-Process 'viareto:open?url=https%3A%2F%2Fexample.com%2F'             # PowerShell
```

`viareto://open?…` means the same.

## Commands

| Command | What it does |
| --- | --- |
| `open` | Opens one link or several |
| `start` | Starts the primary browser without a link. While that is the picker, the first browser of the list starts |

`open` has these parameters:

| Parameter | Value |
| --- | --- |
| `url` | A link with `http`, `https` or `file`. It is there once for each link, at most 50 times |
| `app` | The browser or app to open it in, by its identity or by its name. The rules are not asked |
| `profile` | A profile of that browser, or a container of Firefox, by its identity or by its name |
| `private` | A private window of that browser. It has no profile |
| `prompt` | The picker asks. It cannot stand beside `app` |
| `background` | The browser stays behind, where it can |
| `from` | `extension`: the [browser extension](browser-extension.md) sent it. `share`: it came from the [share menu](share-menu.md) of macOS. No other value is allowed |

`private`, `prompt` and `background` are on when they are there. `=1` and `=true` mean the same, `=0` and `=false` turn them off. `viareto-cli browsers` prints the names and the identities of the browsers and their profiles. A name counts without regard to upper and lower case, and only when one browser or profile has it.

```text
viareto:open?url=https%3A%2F%2Fexample.com%2F&app=Firefox&private
viareto:open?url=https%3A%2F%2Fexample.com%2F&app=com.google.Chrome&profile=Work
viareto:open?url=https%3A%2F%2Fa.example%2F&url=https%3A%2F%2Fb.example%2F&prompt
```

The link inside has to be percent-encoded, as `encodeURIComponent` does it in JavaScript. Otherwise a `&` or a `#` in it ends the parameter. Viareto refuses such a command instead of opening half a link.

Without `app` and `prompt` a link takes [the usual way](rules.md#the-order-of-a-decision), with the rules and the key for the alternative browser. The channel of the request is `url-scheme`, or the value of `from`. Any sender can write that. It only makes the [option for the extension](browser-extension.md#asking-for-every-link-of-the-extension) and the rules for the channel `share` count. The links are unwrapped, expanded and cleaned in every case.

## What a command cannot do

Any web page can send a command. Browsers usually ask first whether to open Viareto. A command can open links and nothing else: it changes no setting, switches no [mode](modes.md), runs no program and reads no file.

- `app` is compared with a list and never handed to the system. The list has the installed browsers, the installed apps of the [services](rules.md#desktop-apps) and the apps that the user has chosen in a rule or in the settings. A path, or any other app, is unknown.
- A profile has to exist. While the list of a browser's profiles cannot be read, a command cannot name one.
- Only browsers open files. An app could run them.
- A file has to be on this computer. Windows would sign in to another one with the user's name.
- A command inside a command is refused.

A command that is not clear, or that names something unknown, opens nothing. The message in the menu says what is wrong, and a program that hands the link over with `--open-link` gets it on standard error, with exit status 1.

## Registration

On macOS the application bundle declares the scheme. On Windows and Linux it is registered together with the browser, when Viareto becomes the default browser, and removed with it.

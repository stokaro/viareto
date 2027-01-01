---
title: Command line
description: The commands of viareto-cli, their options, and their exit status.
systems: [macOS, Windows, Linux]
---

`viareto-cli` comes with Viareto and uses the same settings. Since it needs no window, it also works over a remote connection and in a script. Want to know where a link would go, without opening it? This is the quickest way:

```sh
viareto-cli route https://wiki.example.com/plan
```

## Where it is


| System | Where it is |
| --- | --- |
| Mac, edition from viareto.com | `/Applications/Viareto.app/Contents/MacOS/viareto-cli` |
| Mac, edition from the App Store | Not available in a terminal |
| Windows | `viareto-cli.exe` in `%LOCALAPPDATA%\Programs\Viareto` |
| Linux | `viareto-cli` with the packages, or beside `viareto` in the archive |

Add `--help` to any command, and it explains itself. Do you want to read the answer in a script? Add `--json`, and you get one JSON document.

## Links

| Command | What it does |
| --- | --- |
| `viareto-cli open LINK...` | Opens links the way a click does, with your rules |
| `viareto-cli route LINK...` | Shows where links would go and why. Opens nothing |
| `viareto-cli clean LINK...` | Prints links without tracking parameters |
| `viareto-cli expand LINK...` | Shows where shortened links lead |
| `viareto-cli start` | Starts the primary browser without a link |
| `viareto-cli context FILE` | Prints what a [program of a rule](/guides/automations/) got to know about a link |

`open` also takes `--app`, `--profile`, `--private`, or `--prompt` for the picker. Then it goes past your rules:

```sh
viareto-cli open --app firefox --private https://example.com/
```

## Browsers and modes

| Command | What it does |
| --- | --- |
| `viareto-cli browsers` | Lists the browsers and profiles with their names and identities |
| `viareto-cli primary` | Shows the primary browser |
| `viareto-cli primary set --app NAME` | Chooses it. `--for 30` chooses it for 30 minutes |
| `viareto-cli primary reset` | Ends a browser that was chosen for a while |
| `viareto-cli alternative` | Shows the alternative browser |
| `viareto-cli alternative set --app NAME` | Chooses it |
| `viareto-cli mode` | Shows the [mode](/guides/change-default-browser-by-time/) in force and why |
| `viareto-cli mode list` | Lists the modes |
| `viareto-cli mode set MODE` | Switches to a mode |
| `viareto-cli mode next` | Switches to the next one |
| `viareto-cli mode reset` | Follows the schedule again |
| `viareto-cli focus begin` | Chooses a browser or a mode until `focus end`, for a script |
| `viareto-cli focus end` | Brings the browser and the mode from before back |
| `viareto-cli default-browser` | Shows which app opens web links |
| `viareto-cli default-browser set` | Registers Viareto and asks the system. On a Mac, use the button in the settings |
| `viareto-cli default-browser remove` | Removes the registration. On a Mac, use the button in the settings |

## Rules and settings

| Command | What it does |
| --- | --- |
| `viareto-cli rules list` | Lists the rules in their order |
| `viareto-cli rules test LINK` | Shows which rule matches a link, and why the ones before it don't |
| `viareto-cli rules check` | Finds rules that never match or that another rule hides |
| `viareto-cli rules export` | Prints the rules. `--to FILE` writes them to a file |
| `viareto-cli rules import FILE` | Adds the rules of a file at the end |
| `viareto-cli import --from finicky` | Adds the rules of [another app](/guides/import/). `--dry-run` only shows them |
| `viareto-cli settings export` | Prints all settings and rules |
| `viareto-cli settings import FILE` | Replaces the settings with those of a file |
| `viareto-cli settings folder FOLDER` | Uses a [folder for several computers](/guides/several-computers/). `--off` ends it |
| `viareto-cli settings reset` | Deletes the settings, the rules, and the history |

`route` and `rules test` can act as if a click had been different, with `--source APP`, `--keys KEYS`, `--channel WAY`, `--window-title TITLE`, and `--mode MODE`.

## Problems and information

| Command | What it does |
| --- | --- |
| `viareto-cli doctor` | Runs the checks of the page Diagnostics. `--test-link` also sends a link through the system |
| `viareto-cli report` | Prints a report for somebody who helps you, without links, rules, and names |
| `viareto-cli policies` | Shows what an [organization](/reference/policies/) has set |
| `viareto-cli features` | Lists what Viareto does on each system |
| `viareto-cli completions SHELL` | Prints completions for bash, zsh, fish, or PowerShell |

## Exit status

| Status | Meaning |
| --- | --- |
| 0 | Done |
| 1 | Not done, or only in part. For `doctor` and `rules check`: something is wrong |
| 2 | A browser, profile, or app that you named isn't there. Nothing was opened or changed |
| 64 | The command line wasn't understood |

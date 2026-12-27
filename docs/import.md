# Rules of other link routers

Viareto reads the settings of [Finicky](https://github.com/johnste/finicky), [Browsers](https://github.com/Browsers-software/browsers) and [Browser Picker](https://github.com/mortenn/BrowserPicker). It takes over their rules and, when the user wants it, their default browser and the order of their browsers.

## How it works

- When one of them is set up on the computer, the welcome window and the page Rules of the settings have a button for it. Viareto looks only whether the file is there. It reads the file when the user presses the button.
- "Import…" on the page Rules also takes such a file from any place. The file says itself which router it belongs to.
- `viareto-cli import --from finicky` reads the file in its usual place, and `viareto-cli import FILE` any other one. `--dry-run` shows what would happen, `--primary` takes the default browser, `--list` the order of the browsers. [The contract of the CLI](development.md#command-line-contract) has the fields of `--json`.

The user sees everything before it is added: the new rules, what is different in Viareto, and what stays behind, each with a reason. New rules go to the end of the list, and no rule is replaced. The other router and its files stay as they are.

A browser is found by its identity, its name or its program, also when the file comes from another system: `/usr/bin/google-chrome-stable` in a file from Linux is the Chrome of a Mac. A profile is found by its folder or its name. A rule whose browser or profile is not here is added switched off.

A rule that passes arguments to its browser is added switched off too, because an argument can make a browser run a program. The user reads them in the editor and [allows them](rules.md#app-windows-and-launch-arguments). The exceptions are the arguments that Viareto has a setting for: a new window, an app window, a private window and a profile of a Chromium browser. Safari takes no arguments, and the report says so.

No file is run. A configuration of Finicky is a program, and Viareto reads the texts, lists, objects and regular expressions in it, constants with such values, and the calls of `finicky.matchHostnames`. A function stays behind, with its lines.

## Where the files are

| Router | System | File |
| --- | --- | --- |
| Finicky 3 and 4 | macOS | `~/.finicky.js`, `~/.finicky.ts`, `~/.config/finicky.js`, `~/.config/finicky.ts`, `~/.config/finicky/finicky.js` or `finicky.ts`, and after it `~/Library/Application Support/Finicky/rules.json` with the rules from its window |
| Browsers | macOS | `~/Library/Application Support/software.Browsers/config.json` |
| Browsers | Windows | `%LOCALAPPDATA%\software.Browsers\config\config.json` |
| Browsers | Linux | `$XDG_CONFIG_HOME/software.Browsers/config.json`, by default in `~/.config` |
| Browser Picker | Windows | `%LOCALAPPDATA%\BrowserPicker\settings.json`. A portable copy has the file beside its program |

## What is different

Viareto [compares a link](rules.md#conditions) without its scheme, the user name and a leading `www.`, and ignores case in everything but a regular expression. The other routers compare the whole link. So an imported rule does not tell `http` from `https`, nor `www.example.com` from `example.com`.

A pattern becomes the condition that matches the same links apart from that. Where Viareto has none, it becomes a regular expression, and the report says so.

| Router | Pattern | Condition |
| --- | --- | --- |
| Finicky | `example.com/*` | Host `example.com`. A link with a port matches too |
| Finicky | `example.com*` | Beginning `example.com`, so `example.community` matches too, as there |
| Finicky | `*.example.com/*` | Domain `example.com`. In Finicky the domain itself does not match |
| Finicky | `*text*` | Contains `text` |
| Finicky | A pattern without `*` | The one link. Without a scheme it never matched, and it stays behind |
| Finicky | `/expression/` | A regular expression that begins after the scheme and `www.` |
| Browsers | `example.com`, `**.example.com` | Host, domain |
| Browsers | `example.com/team/**` | Beginning `example.com/team/`. A link with a port does not match |
| Browsers | `*.example.com`, and any other pattern | A regular expression |
| Browser Picker | Hostname | Domain |
| Browser Picker | Prefix, Contains, Folder | Beginning, contains, beginning |
| Browser Picker | Regex | A regular expression without look-around and backreferences |

The patterns of Finicky and Browsers were compared with the answers of their own code on 26 December 2026: 27 patterns of Finicky and 23 of Browsers with 182 links each. Apart from the table and the paragraph above it, there were two differences. A pattern such as `*://example.com/*` of Finicky also matches a page of another site that has the address in its query. A pattern of Browsers with a `#` and no `?` never matched there, and matches here.

## What stays behind

- **Finicky.** Functions, the browser as well as the condition. `rewrite`, because it changes links; a [script](scripts.md) does that in Viareto. An argument of a browser that is code. The options.
- **Browsers.** The look of its window.
- **Browser Picker.** Keys and the look of its window. It takes the rule with the longest match, so Viareto gets the rules in this order: those for one app first, then by the length of the pattern. A regular expression has no fixed length, and the report asks to check the order. A rule for an app names the program, such as `ms-teams.exe`. An app from the Microsoft Store has another identity, and the user has to choose it again.

A rule for a container of Firefox is taken over when Viareto [can open containers](browser-extension.md#the-containers-of-firefox) there. Otherwise it is switched off, and the report names the container.

The export of Velja is not supported yet, see [Rules in a file](rules.md#rules-in-a-file).

## Adding a router

`crates/core/src/import` has one module for each router. It gets the values of the file and returns rules, notes for them, and what stays behind. `find.rs` finds browsers and profiles, `pattern.rs` turns patterns into conditions, and `literal.rs` reads JSON with comments and the literals of JavaScript. The usual places are in `crates/system/src/files.rs`.

The forms of the files come from the documentation and the source of the three projects, all under MIT, at the revisions `678bb135` (Finicky), `b9264c7f` (Browsers) and `b40dc01d` (Browser Picker). No code was taken.

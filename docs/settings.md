# Settings file

Viareto keeps the settings and the rules in one JSON file, `settings.json`. The desktop application and `viareto-cli` use the same file. The history has a file of its own, and so has what the application remembers without being asked, such as the page of the settings window that was open last and that the welcome window was there. Links that wait for an answer have one too. A file with [browsers of your own](#browsers-of-your-own) can be beside it. The settings can also be in [a folder for several computers](#several-computers). [Settings of an organization](managed-settings.md) lie over all of this and never get into these files.

## Locations

| System | Settings | History, memory and waiting links |
| --- | --- | --- |
| macOS | `~/Library/Application Support/Viareto/settings.json` | `history.json`, `memory.json` and `waiting.json` in the same folder |
| Windows | `%APPDATA%\Viareto\settings.json` | `history.json`, `memory.json` and `waiting.json` in the same folder |
| Linux | `$XDG_CONFIG_HOME/viareto/settings.json`, by default in `~/.config` | `history.json`, `memory.json` and `waiting.json` in `$XDG_STATE_HOME/viareto`, by default in `~/.local/state` |

The [sandboxed Mac build](development.md#try-the-macos-sandbox) uses the home directory of its own container. The settings and history are under `Library/Application Support/Viareto` there. The listener uses `.viareto` directly under the container home to keep the socket path short. The ordinary desktop and standalone CLI keep their existing paths. `access.json` beside the history has the permissions to read the folders of [browsers with profiles](decisions/mac-browser-profiles.md). They are worth nothing on another computer and are not part of an export. Links for a profile are in files in `Viareto Links`, in the folder for temporary files of the container, for ten minutes.

`VIARETO_DATA_DIR` names one folder for all files instead. Use it for tests and for trying a build without touching the real settings.

Beside the settings there can be `viareto.lock`, which keeps two programs from writing at once, `settings.json.tmp-…` from a write that was interrupted, and `settings.json.damaged-…`, see below. While the settings are in a folder for several computers, `shared.json` is there instead of `settings.json`, on Linux beside the history.

While the application runs, it listens for links in a folder of its own, with the files `links.sock` and `links.lock`: `run` in the folder of the settings on a Mac outside the sandbox or when a data folder is specified, `%LOCALAPPDATA%\Viareto\run` on Windows, and `$XDG_RUNTIME_DIR/viareto` on Linux, or `~/.local/state/viareto/run` without that variable. It removes them when it ends. A [test link](architecture.md#the-checks) adds a file `test-…` there until it has arrived, and links for a [container of Firefox](decisions/firefox-containers.md) are in a file `container-…` until the extension has them. On Linux it also writes the two signs for the tray to `$XDG_RUNTIME_DIR/viareto-icons`, which the system empties when the user logs out.

With `links.extension`, each installed browser gets a file that names `viareto-cli`, and Windows gets keys in the registry. [The page about the extension](browser-extension.md#the-program) has the places. The file goes when the option is turned off.

`viareto-cli settings reset` deletes all of these, the history, the memory, the waiting links and the folders. "Delete Everything" in the settings window does the same. Files that Viareto did not create stay, `browsers.json` among them, and so does their folder. The files of an application that runs stay until it ends.

`safari.json` is beside the history on a Mac whose user has asked for the profiles of Safari. It has their names, because Safari shows them only while it runs. Without the file Viareto does not touch the menu of Safari.

`crash.json` is beside the history when Viareto has made a mistake. It is a [note for a report](privacy.md#a-crash) and has no link in it.

`memory.json` has what Viareto remembers by itself: the last page of the settings, the sizes of the windows on Windows and Linux, which explanations the user has seen, and for http and https whether Viareto had the links when it looked last and which browser had them before. It is not part of an export, and a file that cannot be read counts as empty. On macOS the system keeps the place of the settings window in the preferences of the application, `com.stokaro.viareto`. A reset deletes them too, unless `VIARETO_DATA_DIR` is set.

On macOS and Linux only the user can read the files.

Removing the application or its package leaves the settings, so that a later installation has them again. On macOS these are `~/Library/Application Support/Viareto` and `~/Library/Preferences/com.stokaro.viareto.plist`, and `com.stokaro.viareto.safari`, `com.stokaro.viareto.share` and `com.stokaro.viareto.shortcuts` in `~/Library/Containers` when the extensions for Safari, for the share menu and for Shortcuts have run. macOS makes a folder with the same name in `~/Library/Application Scripts` for each. The files for the browser extension stay too. To remove everything, choose "Delete Everything" first. On Windows the installer asks about the settings when it removes Viareto.

## Format

```json
{
  "schema_version": 2,
  "language": "en",
  "primary": { "type": "browser", "browser": "org.mozilla.firefox" },
  "alternative": { "type": "prompt" },
  "alternative_key": "shift",
  "browsers": [
    { "target": { "type": "browser", "browser": "org.mozilla.firefox" }, "shown": true, "letter": "f" },
    { "target": { "type": "private", "app": "com.google.Chrome" }, "shown": true }
  ],
  "picker": { "icon_size": "large", "layout": "row", "running_only": false },
  "tray": { "icon": "primary-browser", "hidden": false },
  "apps": { "zoom": "off", "google-meet": { "type": "browser", "browser": "com.google.Chrome" } },
  "links": { "unwrap": true, "expand": true, "expand_hosts": ["go.example.com"], "clean": true, "https": false, "extension": false },
  "clipboard": { "clean": false, "mail": false, "music": false },
  "shortcuts": {
    "menu": { "modifiers": ["control", "alt"], "key": "KeyM" },
    "open_copied": null,
    "open_copied_alternative": null,
    "next_mode": null
  },
  "modes": [
    {
      "id": "mode-1",
      "name": "Work",
      "primary": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" },
      "schedule": [{ "days": ["monday", "tuesday"], "from": "09:00", "to": "17:00" }]
    }
  ],
  "history": { "keep": false },
  "default_browser": { "warn": true },
  "notices": { "links": "failures", "full_address": false },
  "rules": [
    {
      "id": "5f0c",
      "name": "Work in Chrome",
      "matchers": [
        { "type": "domain", "values": ["example.com", "example.org"] },
        { "type": "regex", "values": ["^github\\.com/stokaro/"] }
      ],
      "match": "each",
      "sources": [{ "app": "com.tinyspeck.slackmacgap", "label": "Slack" }],
      "modes": ["mode-1"],
      "except": { "matchers": [{ "type": "contains", "values": ["/private/"] }], "sources": [] },
      "target": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" },
      "new_window": true
    }
  ]
}
```

In General, **Language** sets `language` to `en` for English or `ru` for Russian. **System Default** removes the field. The first [preferred language](translation.md) that Viareto offers takes effect, with English as the fallback. An unrecognized tag stays in the file and uses the system choice until a version that knows it reads it. This field is optional in version 2. A settings export carries the choice. A shared folder leaves it on the computer where it was made.

Every field but `schema_version` can be left out. [rules.md](rules.md#conditions) explains the conditions, and `match` and `except` are under [How conditions belong together](rules.md#how-conditions-belong-together). A rule written by an earlier version can have `"channel": "airdrop"` beside `matchers`. It is read as a matcher of the type `channel` and means the same. `viareto-cli browsers` prints the identities. A destination has one of these types:

| `type` | Other fields |
| --- | --- |
| `browser` | `browser`, and `profile` for one of its profiles |
| `private` | `app`: the browser |
| `app` | `app`, and `workspace` for one workspace of an app that has several, by its identity |
| `prompt` | none |
| `nothing`, `copy` | none. Only a rule can [keep its links closed or copy them](rules.md#links-that-do-not-open) |
| `automation` | `run`, `arguments`, `confirmed` |
| `running`, `last-used`, `shortlist` | `among`, a list of destinations, and `otherwise`, a destination. [Rules](rules.md#one-of-several-browsers) has their meaning. Both can be left out, but a `shortlist` needs an entry in `among` |

A rule can have `background`, `new_window`, `app_window` and `quiet`, which are `true` or `false`. `launch` has the [launch arguments](rules.md#app-windows-and-launch-arguments) of a rule, or of an entry in `browsers`: `arguments`, a list of texts, and `confirmed`, which says that the user has allowed them.

`picker.for_extension` shows the picker for every link of the [browser extension](browser-extension.md#asking-for-every-link-of-the-extension). It is off by default.

`picker.layout` is `row`, the icons side by side, or `list`, a line for each browser. [The page about the interface](interface.md#a-row-or-a-list) has both.

`chosen` is there only on a computer that [an organization](managed-settings.md) manages. It lists the options, such as `links.clean`, for which the user has changed what the organization recommends.

`picker.last_choice` marks the browser that the user chose the last time for a site. It is off by default. While it is on, `memory.json` has the choices in `chosen`: the host and the destination, for the 300 hosts with the latest ones. They are not part of an export, and they go when the option is turned off or the history is cleared.

`picker.running_only` leaves out the browsers without a window. Where the desktop does not tell the windows, a browser counts while its program runs.

`tray.icon` is `outline`, `filled` or `primary-browser`. With `tray.hidden` there is no icon.

`apps` says where the links of a [service](rules.md#desktop-apps) open, by the service's `key` in `crates/core/src/services/table.rs`: `"app"` for its desktop app, `"off"` for no special treatment, or a destination. A service that is not listed opens in its app when that is installed.

`links.extension` lets the browser extension talk to Viareto: it can [ask about links that are clicked on a page](browser-extension.md#links-that-are-clicked-on-a-page) and [open links in the containers of Firefox](browser-extension.md#the-containers-of-firefox). It is off by default. The sites and the choice of the containers are not in this file: they are permissions of the extension, and each browser and each profile has its own.

`clipboard` says what happens to a link [when the user copies it](interface.md#the-clipboard): `clean` removes tracking parameters, `mail` turns a `mailto:` link into the address, and `music` turns the link of a song or an album into one for every service. All three are off by default.

`shortcuts` has the keys that work [in every app](interface.md#the-shortcuts). `modifiers` are `shift`, `control`, `alt` and `meta`, where `meta` is Command on macOS. `key` is a place on the keyboard by its name in the W3C's list, <https://www.w3.org/TR/uievents-code/>, such as `KeyQ` for the key right of Tab in every layout. On Wayland the desktop has the keys, and Viareto does not read this part.

`modes` has the [modes](modes.md) of the user in their order. The mode "Default" is not in the list: it has the identity `default`, and its browsers are `primary` and `alternative` at the top of the file. A mode without one of them uses that of the mode "Default". `schedule` has periods with the days on which they start and two times from `00:00` to `23:59`. A period whose `to` is not after its `from` ends on the next day. `focus_session` is `true` for the mode of a focus session on Windows. The `modes` of a rule are identities, and a rule without them applies in every mode.

Three fields belong to the moment and are there only while they count:

| Field | Meaning |
| --- | --- |
| `switched` | The `mode` that the user switched to, and `at`, when that was |
| `focus` | What a [Focus](modes.md#which-mode-is-in-force) lends: `primary`, `mode` or both |
| `for_now` | The [browser for a while](modes.md#a-browser-for-a-while): `target`, and `until`, when it ends |

The two times are in milliseconds since 1970.

`history.keep` turns the [history](#the-history) on. It is off by default.

`default_browser.warn` shows [a notice](interface.md#when-another-app-takes-the-links) when another app becomes the default browser. It is on by default.

`notices.links` says when [a notice](interface.md#where-a-link-went) tells where a link went: `never`, `failures`, `rules` or `every`. Each one includes the one before it, and `failures` is the default. With `quiet` a rule is left out, except when something fails. `notices.full_address` shows the whole address of a link in the notice and in the menu, and not only its host.

The start at login is not in this file. The system has the list of programs that it starts, and Viareto asks it each time. A sandbox on Linux hides that list, so there Viareto keeps the last answer of the desktop, as an entry in the `autostart` folder of its own configuration.

`label` can keep the name the user saw, for the message when the destination is gone.

An identity is the bundle identifier on macOS, the name under which the browser is registered on Windows, and the name of the desktop entry without `.desktop` on Linux. The identity of a profile is its folder below the browser's data, so it stays when the profile gets another name. A [container of Firefox](browser-extension.md#the-containers-of-firefox) is a `profile` too: the identity of its profile, then `#container=` and the number that Firefox gives it, such as `Profiles/ab12.default-release#container=2`.

## The history

`history.json` has the last 100 links that Viareto opened, the newest first:

```json
{
  "links": [
    {
      "id": 7,
      "opened": 1798020000000,
      "link": "https://example.com/start",
      "arrived": "https://example.com/start?utm_source=mail",
      "source": { "id": "com.apple.mail", "name": "Mail", "confidence": "certain" },
      "target": { "type": "browser", "browser": "com.apple.Safari" },
      "name": "Safari"
    }
  ]
}
```

`opened` is in milliseconds since 1970. `link` is what the browser got, and `arrived` is there when that was something else. An app that opens links of its own scheme has no `target`, only a name.

The file is written only while `history.keep` is on, and only the user can read it. Links that opened in a private window are left out. A file that is damaged is set aside like the settings, and the history starts again. A field the program does not know stays. Turning the option off keeps the links until the user removes them. `viareto-cli open` writes it too. A window with the history that is open shows those links when it opens again.

## The waiting links

`waiting.json` has the links that [wait for an answer](interface.md#several-links), in the order in which they came:

```json
{
  "links": [
    {
      "link": "https://example.com/start",
      "came": 1798020000000,
      "times": 2,
      "source": { "id": "com.apple.mail", "name": "Mail", "confidence": "certain" },
      "put_away": true
    }
  ]
}
```

`came` is the last time that the link came, in milliseconds since 1970, and `times` how often it did. `arrived` is there when the link was another one before Viareto cleaned it. `put_away` says that the user has closed the picker, so the link is only in the menu.

The file has links only while they could get lost: when more than one waits, when the user has put them away, and when Viareto ends with a question on the screen. Otherwise its list is empty. It has nothing to do with the option for the history. A link goes out of the file as soon as it opens or is discarded. The file is not part of an export, and a line that cannot be read is left out. When it cannot be written, Viareto says so, and at its end it opens the links in the primary browser instead.

## Browsers of your own

Every browser opens links. For profiles, private windows and new windows Viareto has to know the family of a browser and where it keeps its data. It has a list of browsers for that, [`crates/core/data/browsers.json`](../crates/core/data/browsers.json). `browsers.json` in the folder of the settings adds to it, for a new browser or for one that is somewhere else on your computer:

```json
{
  "schema_version": 1,
  "browsers": [
    {
      "key": "example",
      "family": "chromium",
      "macos": ["com.example.browser"],
      "windows": ["Example Browser"],
      "linux": ["example-browser", "com.example.Browser"],
      "data": {
        "macos": ["Example/Browser"],
        "windows": ["Example/Browser/User Data"],
        "linux": ["example-browser"]
      }
    }
  ]
}
```

| Field | Value |
| --- | --- |
| `key` | The name of the entry. An entry with the name of one in Viareto's list replaces it as a whole, on every system |
| `family` | `chromium` or `firefox`. `safari` and `other` have no profiles and no private window. The [profiles of Safari itself](interface.md#profiles-of-safari) come from its menu |
| `macos`, `windows`, `linux` | The identities of the browser on each system, as `viareto-cli browsers` prints them. On Windows leave out the part that an installation adds, such as `-F0DC299D809B9700` |
| `programs` | Only for Windows, and only when two browsers register under one name: the file names of the program, such as `zen.exe` |
| `second-start` | Only for Windows: the exit status with which the program ends when the browser runs already and got the link from it. Leave it out when that is 0. Without it, a link for a browser that says 1 there opens a second time in the default browser |
| `data` | The folder with `Local State` (Chromium) or `profiles.ini` (Firefox), relative to `~/Library/Application Support` on macOS, and to the folder for configuration on Linux, or to the home folder when it begins with `~/`. On Windows it is relative to `%LOCALAPPDATA%` for Chromium and to `%APPDATA%` for Firefox. The first folder that has the file counts |
| `profiles`, `private-window` | `false` when the browser does not have them |
| `private` | The switch for a private window of a Chromium browser that has its own, such as `--inprivate` |
| `profile-file` | Only for the sandboxed Mac application: `true` when a Chromium browser opens [a file that names the profile](decisions/mac-browser-profiles.md). Try it first: Edge declares such files and downloads them, and the link is lost |
| `app-window` | `true` when the switch `--app=` of a Chromium browser opens a page in a window without tabs. Try it first: a browser without the switch opens nothing |

A field that Viareto does not know is a mistake here, so that a typing error shows. With a mistake nothing in the file counts. The page Diagnostics and `viareto-cli doctor` say what the mistake is, and otherwise which entries the file adds and replaces. The application reads the file when it starts, so start it again after a change. Viareto never writes this file, and it is not part of an export.

An entry in Viareto's own list also has `verified`: for each system, how its identity and its folder were checked. That is an installation with its version and the day, or the documentation of the vendor. Without it, the entry is off on that system, and the browser only opens links. `origin` names the project that an entry was taken from. An entry of yours needs neither. `viareto-cli browsers --json` says which entry an installed browser was found by. If it works, please send it as an issue, so that the next version has it.

## Several computers

"Settings for several computers" on the page Advanced puts the settings and the rules into a folder that you choose. `viareto-cli settings folder FOLDER` does the same. A tool of yours keeps the folder in step, such as iCloud Drive, Dropbox, Syncthing or Git. Viareto itself sends nothing and asks no server.

In the [sandboxed Mac application](development.md#try-the-macos-sandbox), the folder panel gives temporary access while Viareto checks the folder and waits for a decision. Canceling leaves no new permission. Accepting the folder saves a separate permission to open it again. The permission is the optional `grant` in the local `shared.json`. It stays out of exports and the folder itself. Stopping sharing removes the active `shared.json`. After a damaged file or an interrupted write, a local `shared.json.damaged-…` or `shared.json.tmp-…` can also contain the permission. “Delete Everything” removes those copies too. If access lapses, the last local settings still work. Check that the folder is available at its original path. If it moved or was replaced, stop sharing and choose the folder again.

The folder gets one file, `viareto.json`. When it has one already, Viareto asks: its settings take the place of yours, and your rules can come behind the ones that are there. A copy of your old settings is kept as `settings.json.before-<time>`.

If the file appears or disappears between the first look and the next read, Viareto leaves the local settings alone and asks you to choose the folder again. Two computers trying to create the file in the same folder cannot overwrite each other's first copy. The second one needs your decision to use the file that arrived.

Each computer keeps a copy of what it knows in `shared.json`, and links open by that copy. They never wait for the folder. The application looks into the folder when it starts, every 15 seconds, and after each change. While the folder is away or the file cannot be read, the last good state goes on, and your changes wait. The page Advanced and the page Diagnostics say so, and after a minute the menu does too. [The decision](decisions/shared-settings.md) has the reasons.

| Where | What |
| --- | --- |
| For all computers | The options, the name and the conditions of a rule, its script, its position and whether it is on, the name and the times of a mode, the order of the rules and of the modes |
| For each system | What names a browser or an app: the primary and the alternative browser with its key, the list of browsers, the shortcuts, the choices for desktop apps, and of a rule its destination, its source apps and its launch arguments |
| On one computer only | The language, the history and whether it is kept, the mode that you have switched to, a browser for a while, the browser from before a focus, and what you have [allowed to run](automation.md#who-may-add-one) |

A rule that was made on one system goes on with its destination on another one when it means the same there: "Ask every time", "Do not open", "Copy the link", and a browser without a profile that Viareto knows on both. A rule with source apps does not, because the apps have other identities. Without a destination [the rule is passed over](rules.md#rules-from-another-system) until you choose one there. The other systems keep theirs.

When two computers change different things while they do not know of each other, both changes stay. When they change the same rule, the later change counts, and the other one is a rule of its own right below it, switched off, with "(other computer)" in its name. Of a mode or an option only the later change stays. Viareto tells you of rules and modes.

The file is JSON with one line for each value, always in the same order, so a version control system shows what has changed. You can edit it. Leave `changes` alone: there Viareto counts who has changed what. A change by hand has no count, and Viareto adds it.

```json
{
  "schema_version": 2,
  "links": {
    "clean": true
  },
  "systems": {
    "macos": {
      "primary": { "type": "browser", "browser": "com.google.Chrome" }
    }
  },
  "rules": [
    {
      "id": "rule-1",
      "name": "Work",
      "enabled": true,
      "matchers": [{ "type": "domain", "values": ["example.com"] }],
      "systems": {
        "macos": { "target": { "type": "browser", "browser": "com.google.Chrome", "profile": "Profile 1" } },
        "windows": { "target": { "type": "browser", "browser": "Google Chrome", "profile": "Default" } }
      }
    }
  ],
  "changes": {
    "links/clean": { "at": 1798361443000, "by": { "3f9a01c2": 1 } },
    "rules/rule-1": { "at": 1798361443000, "by": { "3f9a01c2": 1, "b07e55d1": 2 } }
  }
}
```

| Field | Value |
| --- | --- |
| `systems` | The parts for `macos`, `windows` and `linux`, for the settings, in a mode and in a rule. `except_sources` of a rule has the source apps of its exceptions |
| `changes` | For each entry the time of the last change in milliseconds since 1970, and how often each computer has changed it. A computer has a random number, which says nothing about it. An entry without a value was deleted; it goes after 400 days |

`viareto.json` never has the history, the links that wait or `memory.json`. Its rights are those of any new file in the folder, so whoever can read the folder can read your rules. Whoever can write into it can change them. An automation or launch arguments that arrive this way do not run before you have allowed them on this computer.

"Stop Using the Folder", or `viareto-cli settings folder --off`, puts the settings back into `settings.json` and leaves the folder as it is. "Delete Everything" leaves it too.

## Guarantees

- A write replaces the file in one step. After a crash the file has the old content or the new one.
- A change is applied to what the file holds at that moment, so the application and the CLI do not undo each other's changes. The running application reads the file again when it changed.
- Fields the program does not know stay in the file.
- When a part of the file cannot be read, the defaults stand in for that part and the rest is used. The original is kept as `settings.json.damaged-<time>`, and the user is told once. The commands that only show something report the mistake and leave the file alone.
- A file with a newer `schema_version` is read as far as possible and never written.

## Versions

Raise `SCHEMA_VERSION` in `crates/core/src/settings.rs` when a field changes its meaning or goes away, and add the step from the version before. A new field does not raise it.

| Version | Change |
| --- | --- |
| 1 | The first one |
| 2 | `primary` stays the browser of the user while a Focus lends another one. In version 1 it had the browser of the Focus, and `focus` had the one of the user as `before` |

## Moving settings

This moves all settings. To carry only the rules to another machine, use a [rules file](rules.md#rules-in-a-file).

This is for one time. For settings that stay the same on several computers, use [a folder](#several-computers).

`viareto-cli settings export` prints the file with the name of its platform, and `settings import FILE` replaces the settings with it. A file that cannot be read completely changes nothing.

Identities differ between platforms. After an import from another one, a rule whose destination does not exist here is kept, and its links open in the primary browser with a message. Browsers of the list that this computer does not have are kept too. The page Browsers names them and can remove them. The file has the modes, but not the three fields that belong to the moment.

Automations in an imported file do not run until the user allows them in the editor of the rule, because an [automation](automation.md) starts a program.

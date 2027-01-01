---
title: Settings file
description: Where Viareto keeps its settings, rules, and history, and how to add a browser of your own.
systems: [macOS, Windows, Linux]
---

For everyday use you never need these files. But they're good to know for a backup, for a script, or for a browser that Viareto doesn't know.

## Where the files are

| System | Settings and rules | History, waiting links, and memory |
| --- | --- | --- |
| Mac, edition from viareto.com | `~/Library/Application Support/Viareto/settings.json` | In the same folder |
| Mac, edition from the App Store | `~/Library/Containers/com.stokaro.viareto/Data/Library/Application Support/Viareto/settings.json` | In the same folder |
| Windows | `%APPDATA%\Viareto\settings.json` | In the same folder |
| Linux | `~/.config/viareto/settings.json` | `~/.local/state/viareto` |

On Linux, `$XDG_CONFIG_HOME` and `$XDG_STATE_HOME` change these places.

| File | What it has |
| --- | --- |
| `settings.json` | All settings, modes, and rules |
| `history.json` | The last 100 links, only while the history is on |
| `waiting.json` | Links that wait for your answer |
| `memory.json` | What Viareto remembers by itself, such as the last page of the settings |
| `browsers.json` | Browsers of your own. Viareto only reads it |

## Change the settings file

You can edit the file while Viareto runs, and it reads the file again when it changes. Made a mistake? If a part can't be read, Viareto uses the defaults for that part, keeps the original as `settings.json.damaged-…`, and tells you. Fields it doesn't know stay in the file.

The [format of every field](https://github.com/stokaro/viareto/blob/main/docs/settings.md#format) is described on GitHub.

To move your settings to another computer, don't copy the file. Use [a folder or an export](/guides/several-computers/#move-the-settings-once).

## Browsers of your own

Every browser opens links, known or not. But for profiles and private windows, Viareto has to know the family of the browser and where it keeps its data. It has [a list](/reference/browsers/) for that, and `browsers.json` beside the settings file adds to it:

```json
{
  "schema_version": 1,
  "browsers": [
    {
      "key": "example",
      "family": "chromium",
      "macos": ["com.example.browser"],
      "windows": ["Example Browser"],
      "linux": ["example-browser"],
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
| `key` | A name for the entry. An entry with the name of one in Viareto's list replaces it |
| `family` | `chromium` or `firefox`. `other` has no profiles and no private window |
| `macos`, `windows`, `linux` | The identity of the browser on each system, as `viareto-cli browsers` prints it |
| `data` | The folder with the file `Local State` (Chromium) or `profiles.ini` (Firefox). On a Mac it is relative to `~/Library/Application Support`, on Linux to `~/.config`, and on Windows to `%LOCALAPPDATA%` for Chromium and `%APPDATA%` for Firefox |
| `profiles`, `private-window` | `false` if the browser doesn't have them |
| `private` | The option for a private window, if the browser has its own, such as `--inprivate` |

After a change, start Viareto again. The page Diagnostics says which entries it has read, or what's wrong (one mistake switches off the whole file).

Does your entry work? Please [send it](/support/), so that the next version knows the browser.

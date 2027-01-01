---
title: Settings file
description: Where Viareto keeps its settings, rules, and history, and how to add a browser of your own.
---

You do not need these files for everyday use. They help with a backup, with a script, and with a browser that Viareto does not know.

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

The running app reads the file again when it changes. It writes the file in one step, so a crash leaves the old or the new one. Fields it does not know stay in the file. If a part cannot be read, Viareto uses the defaults for that part, keeps the original as `settings.json.damaged-…`, and tells you.

To move settings, use [a folder or an export](/guides/several-computers/#move-the-settings-once) and not the file itself. The [format of every field](https://github.com/stokaro/viareto/blob/main/docs/settings.md#format) is described on GitHub.

## Browsers of your own

Every browser opens links. For profiles and private windows, Viareto has to know the family of the browser and where it keeps its data. It has a list for that. `browsers.json` beside the settings file adds to the list:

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
| `profiles`, `private-window` | `false` if the browser does not have them |
| `private` | The option for a private window, if the browser has its own, such as `--inprivate` |

Start Viareto again after a change. The page Diagnostics says which entries it has read, or what is wrong. A mistake in the file switches off the whole file.

If your entry works, please [send it](/support/), so that the next version knows the browser.

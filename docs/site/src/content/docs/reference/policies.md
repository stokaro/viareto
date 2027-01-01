---
title: Policies for organizations
description: Rules and settings that an administrator sets for many computers.
systems: [macOS, Windows, Linux]
---

This page is for administrators. You can give the computers of your organization rules and settings for Viareto, for example so that the company sites always open in the managed browser.

Your users see managed rules at the top of their list and a lock at each managed setting, and they can still have rules of their own. Viareto asks no server for policies. It reads them from the place that the system has for such things, and your management tool puts them there.

## The policies

| Policy | Value | What it does |
| --- | --- | --- |
| `Organization` | Text | The name that Viareto shows beside everything you have set |
| `Rules` | List | Rules that come before those of the user |
| `Settings` | Object | Options that the user can't change |
| `Recommended` | Object | Options that count until the user changes them |
| `AllowScripts` | Yes or no | Whether scripts of the user run |
| `AllowAutomations` | Yes or no | Whether a rule of the user can start a program or a shortcut |
| `AllowLaunchArguments` | Yes or no | Whether browsers get the arguments that the user has given them |
| `AllowExpansion` | Yes or no | Whether Viareto asks shortening services where a link leads |
| `AllowHistory` | Yes or no | Whether there is a history |
| `AllowSettingsFolder` | Yes or no | Whether the user can share settings through a folder |

Each "Allow" policy is yes when it isn't set. You don't have to write a rule by hand, by the way. Rules and settings have the format of the [settings file](https://github.com/stokaro/viareto/blob/main/docs/settings.md#format). So make the rule in the editor and print it with `viareto-cli rules export`.

```json
{
  "Organization": "Example Corp",
  "Rules": [
    {
      "name": "Company sites",
      "matchers": [{ "type": "domain", "values": ["corp.example"] }],
      "target": { "type": "browser", "browser": "com.google.Chrome" }
    }
  ],
  "Settings": { "links": { "open_protected": true } }
}
```

Think of the rules as a help and not as a barrier. Users can always hold the key for the alternative browser or copy a link into another browser. If you want to keep a site out of a browser, use the policies of that browser.

## Where to put them

| System | Place |
| --- | --- |
| macOS | The preference domain `com.stokaro.viareto` in a configuration profile |
| Windows | `Software\Policies\Stokaro\Viareto`, for the computer (`HKLM`) or the user (`HKCU`). The computer comes first |
| Linux | Every `.json` file in `/etc/viareto/policies`, in the order of their names. A later file wins, and lists of rules follow each other |

`viareto-cli policies --template` prints a template or an example: `admx`, `adml`, `mobileconfig`, or `json`. On Windows, copy the two template files to `C:\Windows\PolicyDefinitions` or to the central store of your domain. The group policy editor then has the category Viareto.

Viareto reads the policies at its start, with each link, and when one of its windows opens.

## Check them

`viareto-cli policies` prints what counts on a computer. Does something not work? If a part has a mistake, such as JSON that can't be read or a rule that can never match, that whole part doesn't count. The page Diagnostics and `viareto-cli doctor` say what's wrong.

## The default browser

No system lets a program become the default browser without the user, but some let you prepare it:

| System | What you can do |
| --- | --- |
| Windows | The policy "Set a default associations configuration file" can set it at sign-in. The identifier is `ViaretoURL` for `http` and `https` |
| Linux | `/etc/xdg/mimeapps.list` can name `com.stokaro.viareto.desktop` for `x-scheme-handler/http` and `x-scheme-handler/https` |
| macOS | The user confirms it once |

The [administrator notes on GitHub](https://github.com/stokaro/viareto/blob/main/docs/managed-settings.md) have full examples and say what was tested.

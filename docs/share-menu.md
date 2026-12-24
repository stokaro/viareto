# The share menu

Some apps open links themselves, so Viareto never sees the click. Their share menu is the way around that: choose Viareto there, and the link goes through your rules or to the picker. It works with several links at once.

| System | Where it is |
| --- | --- |
| macOS | In the share menu of every app, for links and web pages, once you have turned it on |
| KDE Plasma | In the share menu of KDE's apps, for links |
| Windows | Not available. Windows shows an app in the share dialog only when a package gives it an identity, and neither the installer nor the archive does. [#179](https://github.com/stokaro/viareto/issues/179) is the work for a packaged edition |
| GNOME and other desktops | They have no share menu. Copy the link and choose "Open Copied Link" in the menu of Viareto |

## macOS

Start Viareto once. Then choose "Edit Extensions…" at the end of any share menu, or open System Settings > General > Login Items & Extensions, and turn on Viareto under "Sharing". macOS leaves the extension of a new app off.

The app that shares stays in front until the browser opens. A [rule for a source app](rules.md) works here, but macOS does not say who shares. Viareto takes the app in front, which is likely the one.

## KDE Plasma

There is nothing to turn on. The packages have the entry. Without a package it is there when Viareto is the default browser, and goes with the registration.

Dolphin has another share menu, for files. A page in a file has "Open with Viareto" in the menu of the file itself.

The browsers have the menu through KDE's add-on "Plasma Integration". It passes the text next to a link too, and Viareto drops that.

## In a rule

The channel of a shared link is `share`, and a rule can [ask for it](rules.md). The log says "from the share menu".

## How it works

Neither part decides anything. They hand the links to the application, which treats them as it treats a click.

- **macOS.** `Viareto.app/Contents/PlugIns/ViaretoShare.appex` is a program of its own in a sandbox. It gathers the links and opens a [`viareto:` command](url-scheme.md) with `from=share`. The app that shares wants a view, so the program has an empty one, and it ends the request before the view would appear.
- **KDE Plasma.** `kpackage/Purpose/com.stokaro.viareto` in a data folder has a description and a script. KDE's library Purpose runs the script, which starts `viareto --kde-share`. That program gets the links through a socket, hands them to the application as a click does it, and tells the app how it ended.

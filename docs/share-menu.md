# The share menu

Some apps open links themselves, so Viareto never sees the click. Their share menu is the way around that: choose Viareto there, and the link goes through your rules or to the picker. It works with several links at once.

| System | Where it is |
| --- | --- |
| macOS | In the share menu of every app, for links and web pages, once you have turned it on |
| KDE Plasma | In the share menu of KDE's apps, for links |
| Windows 11 | The [development MSIX](development.md#msix-for-development) declares a share target. The MSI and portable archive have no entry. The store edition and the trials from two apps are tracked in [#179](https://github.com/stokaro/viareto/issues/179). |
| GNOME and other desktops | They have no share menu. Copy the link and choose "Open Copied Link" in the menu of Viareto |

## macOS

Start Viareto once. Then choose "Edit Extensions…" at the end of any share menu, or open System Settings > General > Login Items & Extensions, and turn on Viareto under "Sharing". macOS leaves the extension of a new app off.

The [development sandbox check](development.md#try-the-macos-sandbox) uses the installed extension on a disposable Mac. It asks a separate application to share one address with Viareto closed, then two with the same instance running. It checks that a rule for shared links opens all three exactly once in a different browser from an ordinary click. The test does not enable the extension on your Mac.

The app that shares stays in front until the browser opens. A [rule for a source app](rules.md) works here, but macOS does not say who shares. Viareto takes the app in front, which is likely the one.

## KDE Plasma

There is nothing to turn on. The packages have the entry. Without a package it is there when Viareto is the default browser, and goes with the registration.

Dolphin has another share menu, for files. A page in a file has "Open with Viareto" in the menu of the file itself.

The browsers have the menu through KDE's add-on "Plasma Integration". It passes the text next to a link too, and Viareto drops that.

## Windows 11

The test package identifies itself as “Viareto (development)”. It accepts a web link or text with a complete HTTP or HTTPS address on each line. If the sender offers both a web link and text, the web link takes precedence. A title in the text cannot replace the address or cause it to open again.

Windows can offer the target for other text, too. If a line contains a command, a file or anything except a web link, Viareto rejects the whole batch and reports the problem to Windows. No link in that batch has opened yet. A rule can match the share channel without guessing the sender from the foreground window.

## In a rule

The channel of a shared link is `share`, and a rule can [ask for it](rules.md). The log marks the link as “Shared”.

## How it works

The system adapters hand the links to the application. The same rules and picker handle them as for a click.

- **macOS.** `Viareto.app/Contents/PlugIns/ViaretoShare.appex` is a program of its own in a sandbox. It gathers the links and opens a [`viareto:` command](url-scheme.md) with `from=share`. The app that shares wants a view, so the program has an empty one, and it ends the request before the view would appear.
- **KDE Plasma.** `kpackage/Purpose/com.stokaro.viareto` in a data folder has a description and a script. KDE's library Purpose runs the script, which starts `viareto --kde-share`. That program gets the links through a socket, hands them to the application as a click does it, and tells the app how it ended.
- **Windows.** The [Windows shell](../crates/platform-windows/src/native/receive.rs) reads the activation once and supplies one representation of the data. The [desktop application](../apps/viareto/src/incoming.rs) checks every line before accepting the batch. Acceptance tells Windows that Viareto has taken the links. The user can still decide where to open them. A failed acknowledgment cannot make Viareto open them twice.

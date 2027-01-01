---
title: Windows and Linux
description: What Viareto needs on Windows and Linux, and what is different there.
systems: [Windows, Linux]
---

Rules, picker, modes, and settings are the same as on the Mac, in windows that look like those of your system. The project is on [GitHub](https://github.com/stokaro/viareto).

## Windows

Viareto runs on Windows 10 and 11, on x64 and ARM64. It has the same [free mode and full version](/editions/free-mode/) as on the Mac.

Two things are good to know at the beginning. Windows itself asks you to choose the default browser, and Viareto leads you to the right page. And Outlook and Teams open their links in Edge until you [change a setting of theirs](/guides/outlook-and-teams-links/).

## Linux

Viareto is free on Linux, with all features. There's no trial and no purchase.

| | |
| --- | --- |
| Processors | x86_64 and ARM64 |
| Packages | Debian 13, Ubuntu 24.04 and 26.04, Fedora 45, openSUSE Tumbleweed |
| Other systems | An archive |
| Windows for | GNOME and other desktops, or KDE Plasma 6 |

You can install both sets of windows, and Viareto takes the right one for your desktop. (Ubuntu 24.04 has only the one for GNOME.)

You may miss a Flatpak or an AppImage. Viareto has to start the browsers of your system, and these formats don't allow that without wide permissions.

## What the systems can't do

Viareto shows only what works on your system. These are the main differences:

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Actions for the Shortcuts app, Focus filter | Yes | Focus sessions of Windows 11 can bring a mode | With commands in a script |
| Share menu | Yes | No | On KDE Plasma |
| Services menu for selected text | Yes | No | No |
| Conditions for held keys | Yes | Yes | On X11, not on Wayland |
| Condition for the window title | Edition from viareto.com | Yes | On X11 and KDE Plasma |
| Keys that work in every app | Yes | Yes | Yes. On Wayland you choose them in a dialog of the desktop |
| Icon with the menu | Menu bar | Notification area | In the panel. GNOME needs an extension for it |

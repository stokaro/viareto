---
title: Windows and Linux
description: The state of Viareto for Windows and Linux, and what is different there.
---

Viareto for Windows and for Linux is in development. There is no release yet. [GitHub](https://github.com/stokaro/viareto) has the news.

## Windows

- Windows 10 and 11, x64 and ARM64.
- Planned for the Microsoft Store, with the same [free mode](/editions/free-mode/), trial, and single purchase as on the Mac.
- Windows itself asks you to choose the default browser. Viareto leads you to the right page.

## Linux

- Free, with all features. There is no trial and no purchase.
- x86_64 and ARM64.
- Packages for Debian 13, Ubuntu 24.04 and 26.04, Fedora 45, and openSUSE Tumbleweed, and an archive for other systems.
- Two versions of the windows: one for GNOME and other desktops, and one for KDE Plasma 6. You can install both. Viareto then takes the right one. Ubuntu 24.04 has only the one for GNOME.

There is no Flatpak and no AppImage. A link router has to start the browsers of your system, which these formats do not allow without wide permissions.

## What the systems cannot do

Viareto shows only what works on your system. These are the main differences:

| | macOS | Windows | Linux |
| --- | --- | --- | --- |
| Actions for the Shortcuts app, Focus filter | Yes | Focus sessions of Windows 11 can bring a mode | With commands in a script |
| Share menu | Yes | Planned | On KDE Plasma |
| Services menu for selected text | Yes | No | No |
| Conditions for held keys | Yes | Yes | On X11, not on Wayland |
| Condition for the window title | Edition from viareto.com | Yes | On X11 and KDE Plasma |
| Keys that work in every app | Yes | Yes | Yes. On Wayland you choose them in a dialog of the desktop |
| Icon with the menu | Menu bar | Notification area | In the panel. GNOME needs an extension for it |

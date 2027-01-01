---
title: Windows and Linux
description: What Viareto needs on Windows and Linux, and what is different there.
---

Rules, picker, modes, and settings are the same as on the Mac. The windows are those of your system. The project is on [GitHub](https://github.com/stokaro/viareto).

## Windows

- Windows 10 and 11, x64 and ARM64.
- The same [free mode and full version](/editions/free-mode/) as on the Mac.
- Windows itself asks you to choose the default browser. Viareto leads you to the right page.

## Linux

- Free, with all features. There is no trial and no purchase.
- x86_64 and ARM64.
- Packages for Debian 13, Ubuntu 24.04 and 26.04, Fedora 45, and openSUSE Tumbleweed, and an archive for other systems.
- Two versions of the windows: one for GNOME and other desktops, and one for KDE Plasma 6. You can install both. Viareto then takes the right one. Ubuntu 24.04 has only the one for GNOME.

There is no Flatpak and no AppImage. A link router has to start the browsers of your system, which these formats don't allow without wide permissions.

## What the systems cannot do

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

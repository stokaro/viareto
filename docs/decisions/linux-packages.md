# Decision: deb, rpm and an archive for Linux

Status: decided on 24 December 2026 for [#42](https://github.com/stokaro/viareto/issues/42). A Flatpak or an AppImage can still come later; this page says what would have to change first.

## Decision

`cargo xtask package` makes three files for each architecture:

| File | For |
| --- | --- |
| `viareto_VERSION_ARCH.deb` | Debian 13, Ubuntu 24.04 and later |
| `viareto-VERSION-1.ARCH.rpm` | Fedora, openSUSE Tumbleweed |
| `viareto-VERSION-TARGET.tar.gz` | Every other distribution with glibc 2.39, GTK 4.14 and libadwaita 1.5 |

The archive is the portable format. It has the two programs and the licenses, and uses the libraries of the system. Viareto writes the files for the desktop itself when it becomes the default browser, and takes them away again.

There is no Flatpak and no AppImage for now.

## What a link router needs

It starts the browsers of the system with arguments for a profile or a private window. It reads the desktop entries and the profiles of every browser. It asks which program a click came from, and the process of the caller is the answer. It has an entry that other programs start, and a service that the session bus starts. A sandbox takes away each of these.

## Flatpak

These are the permissions that a Flatpak of Viareto would need:

| Permission | For |
| --- | --- |
| `--talk-name=org.freedesktop.Flatpak` | Start a browser of the system with `flatpak-spawn --host`. With it a program can run any command of the user |
| `--filesystem=host:ro` | Desktop entries, icons and the profiles of the browsers |
| `--filesystem=~/.var/app:ro` | The profiles of browsers that are a Flatpak themselves. `host` does not include them |
| `--talk-name=org.kde.StatusNotifierWatcher` | The icon in the tray |
| `--talk-name=org.kde.KWin` | The app in front on Plasma |
| `--share=network` | Where a short link leads |
| `--socket=wayland`, `--socket=fallback-x11`, `--device=dri` | Windows |

What would stop working, or work worse:

- **The app of a click.** The documentation of Flatpak says "No access to processes outside the sandbox", and Viareto finds the app through the process of the caller. Rules for an app would match nothing.
- **The browser extension**, once it talks to a program on the computer, because the browser cannot start one that is in a sandbox without a file outside of it.
- **Becoming the default.** The portals have no request for it. The user has to run `xdg-settings set default-web-browser com.stokaro.viareto.desktop`, and the settings already show this command inside a Flatpak.
- **The programs of a rule** would run through `flatpak-spawn` too.

With the first permission the sandbox protects nobody. Without it Viareto cannot do its work. Other routers have met the same: Junction, the one that ships a Flatpak, lost the browsers from Snap and Flatpak after an update ([sonnyp/Junction#197](https://github.com/sonnyp/Junction/issues/197)), and wye and LinkUnbound decided against one.

A Flatpak becomes sensible when a portal can open a link in a given app with a given profile, or when distributions that Viareto wants to reach have no other way to install programs.

This comes from the documentation and from what the code of Viareto does. No Flatpak was built. Sources: <https://docs.flatpak.org/en/latest/sandbox-permissions.html>, the research for #42.

## AppImage

An AppImage has no sandbox, and the reasons are smaller:

- It has to contain GTK and libadwaita, which then follow neither the updates nor the theme of the system.
- It runs from a mounted image. The entry for the desktop and the service for the bus have to name the file in `APPIMAGE` instead of the program, and break when the user moves the file.
- The variables that make the libraries of the image work reach the browsers that Viareto starts. wye describes a case in which Flatpak browsers then failed without an error.
- It needs FUSE on the system, or has to unpack itself at each start. An entry that many clicks start should not do that.

The archive reaches nearly the same systems without these. An AppImage becomes sensible when users ask for Viareto on a system whose GTK is too old.

No AppImage was built. Sources: <https://docs.appimage.org/packaging-guide/environment-variables.html>, <https://docs.appimage.org/user-guide/troubleshooting/fuse.html>, the research for #42.

## What the packages do and leave out

- They run no scripts of their own. The systems notice the new entry, the icon and the type of the files with rules by themselves, because the packages that do this are named as needed.
- The names of the libraries come from the tools of the distributions. One is written by hand for rpm: GTK loads `libGLESv2.so.2` when it draws and ends the program without it, and nothing on Fedora 45 asks for it.
- Viareto does not start at login after an installation. A package would do that for every user of the computer, and it is a choice of the user in the settings.
- There is no entry for `x-www-browser` in the alternatives of Debian. Programs start it to see a page, and the installation would change what they get without asking.
- A Plasma script is not packaged. Viareto hands it to KWin while it runs.
- The programs are built on Ubuntu 24.04, the oldest system with a libadwaita that is new enough.

## Checks

`cargo xtask verify-package` installs each package in new containers of Debian 13, Ubuntu 24.04 and 26.04, Fedora 45 and openSUSE Tumbleweed, and unpacks the archive on Ubuntu 24.04. It installs only what the package asks for, runs `lintian` or `rpmlint`, becomes the default browser as a user, opens links over the session bus and with `xdg-open`, removes the package and looks for what is left. It also opens links in a session of GNOME on Fedora 45 and in one of KDE Plasma on Ubuntu 26.04. The links go to two small browsers made for the check: the primary one, one by a rule, two at once, and one whose browser is not there. [The page about development](../development.md#packages-for-linux) has the commands.

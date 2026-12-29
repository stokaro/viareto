# Decision: deb, rpm and an archive for Linux

Decided on December 24, 2026 for [#42](https://github.com/stokaro/viareto/issues/42). Updated on December 28 for [the Plasma shell](https://github.com/stokaro/viareto/issues/45).

## Decision

The desktop handlers, command-line tools and licenses are common to both Linux desktops. Each toolkit has its own program. An installation needs the common package and at least one shell from the **same build**. Both shells can coexist. This keeps the application command and its desktop ID stable when a user changes desktops.

| Files for each architecture | Contents |
| --- | --- |
| `viareto_VERSION_ARCH.deb` or `viareto-VERSION-1.ARCH.rpm` | `viareto`, `viareto-cli`, the desktop entry, service, icon, share action, manual pages and completions |
| `viareto-gtk_VERSION_ARCH.deb` or `viareto-gtk-VERSION-1.ARCH.rpm` | `viareto-gtk` for GNOME and other desktops |
| `viareto-plasma_VERSION_ARCH.deb` or `viareto-plasma-VERSION-1.ARCH.rpm` | `viareto-plasma` for KDE Plasma 6 |
| `viareto-VERSION-TARGET.tar.gz` | Both public commands and the GTK shell |
| `viareto-plasma-VERSION-TARGET.tar.gz` | Both public commands and the Plasma shell |

### Installing the packages

Use the complete filenames from one build in the same command. For example, on Debian 13 or Ubuntu 26.04, run the line for the desktop you want.

```sh
sudo apt install ./viareto_VERSION_ARCH.deb ./viareto-gtk_VERSION_ARCH.deb
sudo apt install ./viareto_VERSION_ARCH.deb ./viareto-plasma_VERSION_ARCH.deb
```

Ubuntu 24.04 uses the first line. Its desktop packages predate the required Qt Quick and Kirigami versions. On Fedora 45 use the corresponding pair of RPM files. On openSUSE Tumbleweed use `zypper install` in place of `dnf install`.

```sh
sudo dnf install ./viareto-VERSION-1.ARCH.rpm ./viareto-gtk-VERSION-1.ARCH.rpm
sudo dnf install ./viareto-VERSION-1.ARCH.rpm ./viareto-plasma-VERSION-1.ARCH.rpm
```

To install both, pass all three packages together. Upgrade all installed components together. [Debian alternatives](https://www.debian.org/doc/debian-policy/ch-relationships.html) and an [RPM boolean dependency](https://rpm.org/docs/latest/manual/boolean_dependencies.html) require a matching shell. The common package also rejects an older or newer second shell. Files belonging to the two shells have distinct paths, including their licenses and build records.

### Choosing a shell

Start `viareto`. With both shells installed the [launcher](../development.md#trying-the-plasma-windows) prefers Plasma on KDE Plasma 6 and GTK elsewhere. Quit the running application and use `VIARETO_SHELL=gtk viareto` or `VIARETO_SHELL=plasma viareto` to change the preference for that start. The next login, the desktop entry and the session bus keep using the same public command. The CLI loads neither toolkit.

### Portable archives

Choose one archive, unpack it into an empty, permanent directory and keep the three programs together. Start `./viareto`. Viareto writes the files for the desktop itself when it becomes the default browser and can remove them again. A move requires registering it again. Each archive uses the libraries of the system, includes the notices and needs glibc 2.39 or later.

- GTK needs GTK 4.14 and libadwaita 1.5 or later.
- Plasma needs Qt 6.8 or later, the Qt Quick imports, Breeze, the KDE desktop style, Kirigami, Kirigami Addons, KQuickControls, KWindowSystem, LayerShellQt and the display plugins. See `DEB_PLASMA` and `RPM_PLASMA` in [the package builder](../../xtask/src/package/linux.rs) for the distribution package names. For an installation without a full desktop, use the native package manager to resolve these dependencies.

Portable installations have no built-in updater. Keep the same architecture, toolkit and installation path when replacing an archive. See the [offline upgrade and rollback trial](updates.md#trial-on-december-29-2026).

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
- The distribution tools find linked libraries. The GTK RPM adds `libGLESv2.so.2` because GTK loads it when drawing. The Plasma packages also name the imports and plugins Qt loads at runtime. Three Qt library packages have a `t64` suffix in the Ubuntu 24.04 build environment and lack it on Debian 13 and Ubuntu 26.04. Each alternative keeps the minimum version from `dpkg-shlibdeps`.
- Viareto does not start at login after an installation. A package would do that for every user of the computer, and it is a choice of the user in the settings.
- There is no entry for `x-www-browser` in the alternatives of Debian. Programs start it to see a page, and the installation would change what they get without asking.
- A Plasma script is not packaged. Viareto hands it to KWin while it runs.
- The programs are built on Ubuntu 24.04, the oldest system with a libadwaita that is new enough.

## Checks

`cargo xtask verify-package` checks the hashes of all eight files. It installs each shell on its own in new containers of Debian 13, Ubuntu 26.04, Fedora 45 and openSUSE Tumbleweed. It also checks the GTK packages on Ubuntu 24.04 and unpacks each archive on a supported Ubuntu system.

The check looks for an unwanted toolkit before installing test tools or a full desktop. It runs the programs and checks the notices, desktop files, distribution checks where available and registration. The Plasma check loads the Qt display plugin and QML. The check observes the executable started by the session bus, opens links with `gio` and `xdg-open`, removes the packages and checks what is left. Two test browsers record the primary destination, a matching rule, two simultaneous requests and a missing browser. The previous browser must receive the next link after removal.

A Fedora 45 GNOME session exercises GTK. An Ubuntu 26.04 Plasma session with both shells installed must start the Plasma executable. See [the development commands](../development.md#packages-for-linux) for the evidence and where to find the test files.

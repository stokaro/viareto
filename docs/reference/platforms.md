# Reference: platform mechanics and prior art

What each system offers a link router, and what other routers do. Checked on 17 December 2026 against the sources named in each line. A story that relies on a fact here verifies it on the real system first; correct this page when it is wrong.

## Becoming the default browser

### macOS

- `NSWorkspace.setDefaultApplication(at:toOpenURLsWithScheme:)` (macOS 12 and later) asks the user for consent. The older Launch Services call is deprecated. <https://developer.apple.com/documentation/appkit/nsworkspace/setdefaultapplication(at:toopenurlswithscheme:completion:)>
- Chromium sets http first and https only after the user agreed, because a declined dialog otherwise appears twice. The dialog can open behind the application's window. On macOS 26.4 and later, claiming the HTML type asks a second time. <https://raw.githubusercontent.com/chromium/chromium/main/chrome/browser/shell_integration_mac.mm>
- A router declares http and https in `CFBundleURLTypes`, HTML documents in `CFBundleDocumentTypes` and `NSUserActivityTypeBrowsingWeb` for Handoff. Links arrive as a `GetURL` Apple event, which carries the sender's process. <https://raw.githubusercontent.com/johnste/finicky/main/apps/finicky/assets/Info.plist>
- The event that launched the application can arrive before its setup has run; buffer links until startup completes. <https://bugzilla.mozilla.org/show_bug.cgi?id=2036237>
- A sandboxed application cannot pass launch arguments through `NSWorkspace`, so a Mac App Store edition needs another way to pass a profile to a browser. <https://developer.apple.com/documentation/appkit/nsworkspace/openconfiguration/arguments>

### Windows

- An application cannot make itself the default. The user chooses in Settings. <https://learn.microsoft.com/en-us/windows/win32/shell/default-programs>
- To be offered there, register `Capabilities` (with `ApplicationDescription`, `URLAssociations` for http and https, `FileAssociations`) and name that key under `Software\RegisteredApplications`, with a ProgID per association. Registration under the current user needs no administrator. (same page)
- `ms-settings:defaultapps?registeredAppUser=<name>` opens the application's own page in Settings on current Windows 11. Windows 11 has a "Set default" button there; Windows 10 sets each protocol separately. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/launch-default-apps-settings>
- The stored choice is protected by a hash and, since February 2024, by a driver that blocks other programs from writing it. Do not try to write it. <https://kolbi.cz/blog/2024/04/03/userchoice-protection-driver-ucpd-sys/>
- `IApplicationAssociationRegistration::QueryCurrentDefault` tells whether Viareto is the default. <https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-iapplicationassociationregistration-querycurrentdefault>
- Windows starts the registered command with the link in place of `%1` for every click. Treat the argument as data, never as switches. <https://source.firefox.dev/docs/browser/CommandLineParameters.html>
- A packaged application declares the protocols in its manifest and gets the link as an activation argument. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/handle-uri-activation>

### Linux

- A desktop entry lists `x-scheme-handler/http` and `x-scheme-handler/https` in `MimeType`. `%u` passes one link, `%U` several. <https://specifications.freedesktop.org/desktop-entry/latest/exec-variables.html>
- With `DBusActivatable=true` the desktop calls `org.freedesktop.Application.Open` on the running application, with an activation token in the platform data. <https://specifications.freedesktop.org/desktop-entry/latest/dbus.html>
- The default is the first valid entry in the `mimeapps.list` files, in the order the specification gives. <https://specifications.freedesktop.org/mime-apps/latest/file.html>
- `xdg-settings set default-web-browser` does different things per desktop; on KDE it also writes `kdeglobals`. <https://cgit.freedesktop.org/xdg/xdg-utils/plain/scripts/xdg-settings.in>
- A Flatpak application can be the default browser and start host browsers only with broad permissions, and it cannot set itself as the default from inside the sandbox. <https://github.com/sonnyp/Junction>

## The app a click came from

- macOS: the Apple event's sender, which can be missing. Terminals start a short-lived process that is gone before it can be read.
- Windows: "No caller identity is available" for a link activation. Other routers take the foreground window and its process at the moment the link arrives, which is wrong when focus moved or the sender has no window. <https://learn.microsoft.com/en-us/windows/apps/develop/launch/handle-uri-activation>, <https://github.com/mortenn/BrowserPicker>
- Linux: Wayland shows a client no other window. Routers combine the D-Bus caller's process and its parents, the systemd scope of the caller, and on KDE and GNOME a script or extension in the compositor. Links sent through the OpenURI portal hide the caller. <https://github.com/psoldunov/wye/blob/HEAD/docs/architecture.md>, <https://github.com/rgdevment/LinkUnbound>

[#6](https://github.com/stokaro/viareto/issues/6) turns this into a tested matrix.

## Browsers and profiles

- Installed browsers: Launch Services handlers of https on macOS; registered browsers in the registry on Windows; desktop entries that handle https on Linux, including the Flatpak and Snap export folders.
- Chromium family: the `Local State` file in the user data folder maps each profile folder to its name and picture. `--profile-directory=<folder>` selects a profile, `--incognito` a private window, `--new-window` a new window. <https://raw.githubusercontent.com/chromium/chromium/main/chrome/common/chrome_switches.h>, <https://chromium.googlesource.com/chromium/src/+/main/docs/user_data_dir.md>
- Firefox family: classic profiles are in `profiles.ini` and take `-P <name>`; profile groups since Firefox 138 are in a SQLite file per group and take `--profile <folder>`. `--private-window` and `--new-window` exist. <https://firefox-source-docs.mozilla.org/toolkit/profile/>, <https://source.firefox.dev/docs/browser/CommandLineParameters.html>
- Both formats are internal to the browsers. Parse them tolerantly, test against real files, and fall back to the browser without a profile.
- Safari offers no way to open a link in a given profile. <https://support.apple.com/en-au/105100>

## Links into desktop apps

Each service documents, or does not document, how a web link maps to its app's scheme. Documented: Microsoft Teams, Slack (needs identifiers that web links lack), Telegram, Spotify, Linear. Undocumented or deprecated: Zoom, Figma, Discord. Viareto's catalog records the source of every mapping and marks the undocumented ones. <https://learn.microsoft.com/en-us/microsoftteams/platform/concepts/build-and-test/deep-links>, <https://docs.slack.dev/interactivity/deep-linking/>, <https://core.telegram.org/api/links>

## Data for link cleanup

| Data | License | Use in Viareto |
| --- | --- | --- |
| Firefox query stripping list | Served without a stated license; Firefox is MPL-2.0 | A check of Viareto's own list |
| ClearURLs rules | LGPL-3.0 | Not compiled in. At most a file the user adds |
| AdGuard URL tracking filter, Neat URL | GPL | Not bundled |
| Brave query filter | MPL-2.0 | Reference only |

Viareto ships its own list under MIT, built from public documentation of each parameter. The `url` crate (MIT or Apache-2.0) parses links by the same standard that browsers use.

## Picker placement on Wayland

A Wayland client cannot place a normal window or read the pointer's position. Layer-shell allows an overlay on KWin, Sway, Hyprland, niri and COSMIC; Mutter does not implement it. A client cannot take focus by itself: it needs an activation token, and it passes one on to the browser it starts so that the browser comes forward. Global shortcuts go through a portal. <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>, <https://release.gnome.org/48/developers/>

[#7](https://github.com/stokaro/viareto/issues/7) establishes what works on each compositor.

## Other link routers

| Project | Platform | License | Stack | Worth knowing |
| --- | --- | --- | --- | --- |
| [Finicky](https://github.com/johnste/finicky) | macOS | MIT | Go, TypeScript, Objective-C | Rewrite, then match; configuration is a script file |
| [Browserosaurus](https://github.com/will-stone/browserosaurus) | macOS | GPL-3.0 | Electron | Archived in 2025. Picker only |
| Choosy, OpenIn, Bumpr | macOS | Closed | | Rules, prompts, scripts; OpenIn also routes mail and files |
| [BrowserPicker](https://github.com/mortenn/BrowserPicker) | Windows | MIT | C# | Rules by host, prefix, regex and source app; checks links locally before any network request |
| [Browser Torero](https://github.com/coezbek/browsertorero) | Windows | Apache-2.0 | C++, Win32 | Resident process, so a click only hands over the link |
| [Hurl](https://github.com/U-C-S/Hurl) | Windows | MIT | C# WinUI with a Rust launcher | A small launcher in front of a heavier interface process |
| [BrowseRouter](https://github.com/nref/BrowseRouter) | Windows | MIT | C# | No interface; a notification says which browser was chosen |
| [Junction](https://github.com/sonnyp/Junction) | Linux | GPL-3.0 | GJS, GTK 4, libadwaita | Picker only; leaves placement to the compositor |
| [wye](https://github.com/psoldunov/wye) | Linux | MIT | Rust, GTK and Qt front ends | A D-Bus service with a front end per desktop; data files for services and tracking parameters |
| [Browsers](https://github.com/Browsers-software/browsers) | All three | MIT or Apache-2.0 | Rust, Slint | The closest existing project. One crate for core and interface; drawn controls |
| [LinkUnbound](https://github.com/rgdevment/LinkUnbound) | All three | GPL-3.0 | Rust, Slint and Tauri | Core and platform crates split; source app from the systemd scope |
| [Linkquisition](https://github.com/Strobotti/linkquisition) | All three | MIT | Go, Fyne | Plugins that do not work on every system |

No existing router has native controls on all three systems together with Velja's range of functions. That is the place Viareto takes.

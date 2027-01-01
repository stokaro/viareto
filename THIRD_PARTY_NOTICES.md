# Third-party notices

Viareto's own source is under the licenses described in [NOTICE](NOTICE). This file lists what comes from others.

## Rust dependencies

[licenses/dependencies.md](licenses/dependencies.md) lists the crates that take part in a build for at least one supported target, the license that Viareto uses of each one, and the full texts. It is generated; [licenses/README.md](licenses/README.md) says how. `about.toml` has the licenses that are accepted, and `cargo xtask check` fails when the list is older than the dependencies.

`libsqlite3-sys` contains the source of SQLite, which is in the public domain. `rquickjs-sys` contains the source of QuickJS-ng, and `aws-lc-sys` the source of AWS-LC; the list has their texts under these crates.

## CXX-Qt

The [MIT text from CXX-Qt](licenses/upstream/cxx-qt-MIT.txt) has a blank for the copyright notice. Its source files carry these notices.

- Copyright 2021–2026 Klarälvdalens Datakonsult AB, a KDAB Group company <info@kdab.com>
- Copyright CXX Authors

## Files from Microsoft

The desktop program for Windows needs files of the Windows App SDK 2.7.2 beside it, which `cargo xtask windows-runtime` takes from the package [Microsoft.WindowsAppSDK.Runtime](https://www.nuget.org/packages/Microsoft.WindowsAppSDK.Runtime/2.7.2). They are not in this repository. They are not open source either: the license terms of the package allow an application to distribute them unmodified, under conditions in its section 3. The command puts these terms and Microsoft's own notices next to the files, as `windows-app-sdk-license.txt` and `windows-app-sdk-notice.txt`, and a package of Viareto has to contain both.

`crates/platform-windows/src/native/winui.rs` is generated from the metadata in the same package: the names, the numbers and the order of functions that a program needs to call WinUI.

## Sparkle

The direct download for the Mac contains the framework of [Sparkle](https://github.com/sparkle-project/Sparkle) 2.11.2, which installs new versions. It is under the [MIT license](https://github.com/sparkle-project/Sparkle/blob/2.11.2/LICENSE), and parts of it under the licenses that the same file lists. The framework is not in this repository. `cargo xtask paddle-package` takes it from the release, compares the checksum and puts the license text into the application. No other edition contains it.

## gtk4-layer-shell

The desktop program for Linux contains [gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell) 1.3.0, which [puts the picker above the other windows on Wayland](docs/decisions/layer-shell.md). `crates/platform-linux/vendor/gtk4-layer-shell` has the files that Viareto needs, without changes: the library without its part for lock screens and without the one for `LD_PRELOAD`.

| Part | License |
| --- | --- |
| The library | [MIT](licenses/gtk4-layer-shell-MIT.txt) |
| `stolen-from-libwayland.c` and `.h`, which the library took from [libwayland](https://gitlab.freedesktop.org/wayland/wayland) | [MIT](licenses/wayland-MIT.txt) |
| `wlr-layer-shell-unstable-v1.xml`, the protocol | [HPND](licenses/wlr-layer-shell-HPND.txt) |

The build also generates code from two protocols of [wayland-protocols](https://gitlab.freedesktop.org/wayland/wayland-protocols), which the system has: `xdg-shell` and `ext-session-lock-v1` ([MIT](licenses/wayland-protocols-MIT.txt)).

## Source and data from other projects

The catalog of services in `crates/core/src/services/table.rs` has the form of some app links from these projects. No code was copied. The patterns for the paths, the hosts that are left out and the tests are Viareto's own.

| Project | Revision | License | Taken from it |
| --- | --- | --- | --- |
| [ArcForge](https://github.com/stokaro/arcforge) | `069ea705dc1a0fbe908cb0dd568d2aa8250f71b4` | [MIT](LICENSE), of the same owner | The way in which `xtask/src/skills.rs` checks the skills for coding agents. Their texts are Viareto's own |
| [Yojam](https://github.com/fluffypony/yojam) | `8ec8c335052b0cc0c45381a480e335f53bafbbeb` | [BSD-3-Clause](licenses/yojam-BSD-3-Clause.txt) | Discord: the hosts and the link of the app |
| [Raycast script commands](https://github.com/raycast/script-commands) | `9f60fbb4978aab5e772a628c15201f0996b8fe02` | [MIT](licenses/raycast-script-commands-MIT.txt) | Figma: the link of the app |
| [desktop-deep-link](https://github.com/friedrith/desktop-deep-link) | `2072f9e08ea53a3eeefeb49ce35f1835c0c56026` | [MIT](licenses/desktop-deep-link-MIT.txt) | Asana and Notion: the links of the apps |
| [Open in Steam](https://github.com/Walshyy15/open-in-steam) | `436e6d5c6ee660f6dc81c228f7bc9d48d630028c` | [MIT](licenses/open-in-steam-MIT.txt) | Steam: the link to a page of the store |
| [Browsers](https://github.com/Browsers-software/browsers) | `b9264c7f9fbd293a71b2d760d3e7d6dbff7f56b8` | [MIT](licenses/browsers-MIT.txt) (or Apache-2.0) | WorkFlowy: the host and the scheme. Slack: the file with the workspaces and the names of its fields (`crates/system/src/workspaces.rs`), and the links for messages and threads. Viareto reads fewer fields, checks the workspace ID against the key, tolerates malformed entries, and puts a point into the time of a message. Entries of the list of browsers, `crates/core/data/browsers.json`, those with `"origin": "Browsers"`: the identities on macOS and the folders with the profiles, from `resources/repository/application-repository.toml`. Viareto has them in its own format, with the names on Windows and Linux added, some values corrected, and off on each system where nobody has checked them |

Record any other adapted source or data set here with its pinned source, the changes and the license text in `licenses/`, before the code that uses it is merged. A catalog of tracking parameters, redirect services or app links taken from another project is such a data set.

## The Public Suffix List

`crates/core/data/public_suffix_list.dat` is the part "ICANN domains" of the [Public Suffix List](https://publicsuffix.org), version `2026-12-23_14-22-00_UTC`, commit `fb7b2f6c14cfb03225337305b59adbc9a0fadc1e`. The comments and the part "private domains" were left out. The file is under the [Mozilla Public License 2.0](licenses/MPL-2.0.txt), and every program of Viareto contains it. The license covers this file only. Its source is this file in the [repository](https://github.com/stokaro/viareto), and the whole list is at <https://publicsuffix.org/list/public_suffix_list.dat>.

## The reference application

Viareto reproduces the functions of [Velja](https://sindresorhus.com/velja) by Sindre Sorhus. It contains no code, text, icons or data from Velja. [docs/reference/velja.md](docs/reference/velja.md) describes the observed behavior in Viareto's own words.

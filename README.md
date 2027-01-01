# Viareto

A link router for the desktop, written in Rust. Viareto registers as the system default browser, receives every link you click outside a browser, and opens it where it belongs: a browser, a browser profile, a private window, or the desktop app of the service. Rules decide, or a picker asks.

It runs on macOS, Windows and Linux, and on each of them it uses the system's own controls. The functional target is [Velja](https://sindresorhus.com/velja) for macOS: everything Velja does, on every platform that can do it.

**Status: before the first release.** Viareto can be the default browser and sends each link where the rules say. It runs as an application with a menu in the menu bar, the notification area or the tray, the picker, and windows for the settings, the rules and the history. There is no release yet. Each run of CI makes [packages for Linux](docs/development.md#packages-for-linux), a [disk image for macOS](docs/development.md#package-for-macos) and an [installer for Windows](docs/development.md#packages-for-windows), without a signature. The [implementation epic](https://github.com/stokaro/viareto/issues/1) has the plan.

## What it will do

- Open each link in a default browser, an alternative browser while a modifier key is held, or a picker with every installed browser.
- Treat browser profiles and private windows as destinations of their own.
- Route by rules: by domain, hostname, link prefix, text in the link or a regular expression, and by the app the click came from.
- Open links to web apps (meetings, chats, design and music services) in their desktop apps.
- Clean links before they open: unwrap redirect and "safe link" wrappers, expand short links, remove tracking parameters, upgrade to HTTPS.
- Rewrite links with a script, globally or per rule.
- Keep a history of recent links and a live log that shows why a link went where it went.
- Work from the keyboard, the tray or menu bar, the clipboard, browser extensions, a URL scheme and a command-line program.

Links, rules and history stay on your computer. Read the [Privacy Policy](https://viareto.com/privacy) or see [how the app handles data](docs/privacy.md).

[docs/site](docs/site/README.md) has the documentation for users, which docs.viareto.com will serve. [docs/parity.md](docs/parity.md) lists every feature with its state on each platform. [docs/reference/velja.md](docs/reference/velja.md) records the reference behavior.

## Run and build

Install Rust with rustup; the repository pins **1.100.1**.

```sh
cargo run --locked -p viareto-cli -- features
cargo run --locked -p viareto-cli -- doctor --json
cargo xtask check
```

`cargo xtask check` runs formatting, the dependency and license boundaries, the checks of the parity page and the license list, Clippy, tests and builds. See [development.md](docs/development.md).

## Workspace

| Path | Responsibility |
| --- | --- |
| `crates/core` | The link pipeline, rules, catalogs, settings and the feature ledger. No toolkit, no system calls |
| `crates/system` | System calls without a window: browsers, profiles, launching, default-browser registration, source app, clipboard |
| `crates/ui-model` | Every window and menu as data, for each platform's native controls |
| `crates/platform-macos` | The AppKit shell, and the extensions for the [share menu](docs/share-menu.md) and for [Shortcuts](docs/shortcuts.md) |
| `crates/platform-windows` | The Windows shell |
| `crates/platform-linux` | The GTK and libadwaita shell |
| `crates/platform-kde` | The Qt Quick and Kirigami shell for KDE Plasma |
| `apps/viareto-launcher` | The Linux command that chooses an installed shell |
| `apps/viareto` | The desktop program |
| `apps/viareto-cli` | The command-line program, without a display server |
| `extensions/browser` | The [extension](docs/browser-extension.md) that sends a page or a link from a browser |
| `xtask` | Checks, builds and tests |

The core and the CLI cannot depend on a toolkit, and a shell cannot depend on the core. `cargo xtask layers` checks the resolved dependency graph. See [architecture.md](docs/architecture.md) and [CONTRIBUTING.md](CONTRIBUTING.md).

## Platforms

| Platform | Architectures | Native interface |
| --- | --- | --- |
| macOS | Apple silicon and Intel | AppKit |
| Windows 10 and 11 | x86_64 and ARM64 | WinUI 3 |
| Linux | x86_64 and ARM64 | [GTK 4 and libadwaita or Qt 6 and Kirigami for KDE Plasma](docs/decisions/linux-packages.md) |

CI builds and tests each of the six targets on a native runner. It also makes the DEB and RPM packages and portable archives for Linux, a disk image for macOS, and an installer and an archive for Windows. The [Mac App Store package](docs/development.md#package-for-the-mac-app-store) and the [direct download with Paddle](release/paddle/README.md) have separate one-time purchases. Both have a free mode and an optional 14-day trial. Linux is free and the [Microsoft Store edition](docs/decisions/editions.md) is still in development.

## License

Viareto's source has two licenses, by folder:

- The code that only the Windows and macOS applications use, in `crates/platform-macos` and `crates/platform-windows`, is source-available under the [PolyForm Strict License 1.0.0](licenses/PolyForm-Strict-1.0.0.txt). You may read it, and build and use the applications with it for personal and other noncommercial purposes. Changing it, sharing copies, reusing it and any commercial use need written permission from Stokaro.
- Everything else, which includes the core, the command-line program, the system services, the interface model and both Linux shells, is open source under the [MIT License](LICENSE).

The Windows and macOS applications contain code under both licenses. The command-line program and the Linux application contain Viareto code under MIT only. This summary helps you read the licenses; their texts are what applies. The [licensing decision](docs/decisions/licensing.md) has the reasons and the rules for new code.

Viareto is an independent project and is not affiliated with Velja or its author. It contains no code, text, icons or data from Velja.

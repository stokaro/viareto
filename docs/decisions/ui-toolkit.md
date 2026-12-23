# Decision: a native shell per platform over one description

Status: proposed with the repository, 17 December 2026; prototypes for macOS and Linux on 22 December. The prototype in [#2](https://github.com/stokaro/viareto/issues/2) confirms or changes the toolkit of each shell before the shells are built. Versions and facts below were checked on that date; the sources are at the end.

## Requirement

Viareto must look and behave native on each system and desktop: AppKit on macOS, Fluent on Windows 11, libadwaita on GNOME, Breeze on KDE Plasma. It is written in Rust. Its interface is small: a tray menu, a picker that appears for a link, a settings window with lists and a rule editor, two more lists and a welcome window.

## Decision

One Rust core, one toolkit-free description of every surface (`viareto-ui-model`), and one shell per platform that draws the description with that platform's own controls.

| Platform | Shell | State of the toolkit binding |
| --- | --- | --- |
| macOS | AppKit through `objc2` 0.6 and `objc2-app-kit` 0.3 | Generated bindings for all of AppKit. ArcForge already draws its settings forms, sheets, menus and alerts this way |
| Windows | WinUI 3 through `windows-reactor` 0.101 for the settings window; a Win32 topmost popup through `windows` for the picker | Real WinUI 3 controls from Rust, no XAML and no .NET. A preview: first commit in May 2026, API may change. To be proven in #2 |
| Linux | GTK 4 and libadwaita through `gtk4` 0.11 and `libadwaita` 0.9; `ksni` for the status notifier item; `ashpd` for portals | Mature. `gtk4-layer-shell` places the picker on compositors that have layer-shell |
| KDE Plasma, later | Qt 6 and Kirigami through `cxx-qt` 0.10 | QML is its first-class target. A fourth shell, planned in [#45](https://github.com/stokaro/viareto/issues/45) |

The application holds all state. It sends a shell a description (pages, rows, controls, tables, menu items, the picker's entries) and gets events back. A shell has no logic and no dependency on the core, so the shells cannot drift apart in behavior and a new one is a renderer.

Two parts of macOS cannot be written in Rust: Shortcuts actions and Focus filters need the App Intents framework, which is Swift only. They get a small Swift extension that talks to the running application ([#36](https://github.com/stokaro/viareto/issues/36)). Nothing else uses Swift.

## Why not one toolkit

| Option | Why it loses |
| --- | --- |
| Slint | Its Fluent, Cupertino and Material styles are drawn imitations, and there is no libadwaita style. Its windows go through winit: no layer-shell, and always-on-top does not work on Wayland. The license is GPLv3, a paid license, or a royalty-free license with an attribution duty. An MIT/Apache picker on Slint exists already (Browsers) |
| egui and eframe, as in ArcForge | ArcForge needs a drawn content area for the archive table and previews. Viareto has no such area, and egui does not look native |
| Tauri, Dioxus | Controls are HTML in a webview. A webview is a poor base for a picker that must appear at once |
| iced, GPUI, Xilem, Floem, Makepad | Drawn controls, native on no system (iced with libcosmic is native on COSMIC only) |
| wxWidgets bindings, libui | Real controls, but Win32 common controls on Windows and GTK 3 on Linux: neither Fluent nor libadwaita |
| Qt everywhere | Native on Plasma only. Qt Quick styles imitate macOS and Windows |
| Flutter with a Rust core | Drawn controls, and a second language for the whole interface |

## Why not the platform language everywhere

Swift and SwiftUI on macOS, C# and WinUI on Windows, over a generated interface such as UniFFI, is what Ghostty, Mozilla's components and Bitwarden do. It gives the best tooling per platform, above all SwiftUI. It also gives three languages, three build systems and an FFI surface to a team that wants one language, and the owner asked for Rust. The description-and-events boundary keeps this door open: a SwiftUI shell could replace the AppKit one behind the same model. #2 records the cost of the settings window in `objc2` so that the choice rests on a measurement.

## Prototype results

State on 22 December 2026. The prototypes in [research](../../research/README.md) draw the same samples of `viareto-ui-model` on macOS and Linux. The Windows part of #2 has not started, because it needs a Windows desktop. The decision stays proposed until then.

| | macOS, AppKit through `objc2` | Linux, GTK 4 and libadwaita |
| --- | --- | --- |
| Surfaces drawn | Picker, settings, rule list, rule editor, script editor, welcome | The same |
| Pictures | [light and dark](../../screenshots/prototype), drawn by the views without a window on the screen | [light and dark](../../screenshots/prototype), captured from an X11 display |
| Picker with six entries, in a window that is kept | 22 to 24 ms, slowest 32 ms | 6 to 7 ms, slowest 10 ms |
| What the time covers | New content, layout, drawing and the hand-over to the window server, beside the visible displays | New content until the frame clock reports the paint, with software rendering |
| Size of the release binary | 0.6 MB | 0.7 MB, without the libraries of the system |
| Lines of code, without comments | 1131, of which 169 for the list | 716 |
| Versions | macOS 27.3 on an M3 Pro, `objc2` 0.6, `objc2-app-kit` 0.3 | Debian 13, GTK 4.18, libadwaita 1.7, `gtk4` 0.11, `libadwaita` 0.9 |

Tried on Linux with a real pointer and keyboard under Openbox: a digit, a letter, the arrow keys, Return and Escape in the picker; reordering of rules by drag and by keyboard; a switch. Every event passed `Screen::check`. The accessibility tree has the names of the entries and buttons, and the entry of a profile is read with its browser.

Not checked yet:

- Windows: every part.
- macOS: the keyboard, dragging, VoiceOver, an Intel Mac, and the time until the picture is on the display.
- Linux: Orca, and hardware rendering. The accessibility tree of the settings listed the rules more than once, which needs a look. The shell itself has since run on GNOME 48 and Plasma 6.3 on Wayland, without a monitor.

What the prototypes changed or showed:

- One description fits both platforms. The settings are a window with a toolbar of panes and right-aligned labels on macOS, and preference pages with boxed lists on Linux, without a hint in the model.
- macOS has no ready-made field to record a shortcut, and libadwaita only shows one. Both shells have to build it.
- libadwaita has no list inside a group of rows, so a list becomes a group of its own.

## Risks, and what answers them

| Risk | Answer |
| --- | --- |
| `windows-reactor` is a seven-month-old preview with a pinned Windows App Runtime | #2 builds the picker and one settings page with it and measures cold start and package size. Fallback: the settings window in Win32 controls with dark mode and Mica, as ArcForge does today |
| A full settings window with tables in `objc2` is slow to write | ArcForge's form renderer shows it is practical. #2 measures the rule editor, the hardest surface |
| Three shells must keep the same features | The shells only render. The feature ledger and `cargo xtask layers` keep the logic out of them |
| A window cannot place itself or stay on top on GNOME Wayland | [#7](https://github.com/stokaro/viareto/issues/7) establishes what each compositor allows. Expected: at the pointer through layer-shell on KDE and wlroots, centered by the compositor on GNOME |
| GTK does not look like Breeze on Plasma | The tray menu, file dialogs and a layer-shell picker carry no GTK chrome there. Only the settings window looks foreign until #45 |
| The picker must appear without a visible delay | Independent of the toolkit: the application stays resident with the picker window created and hidden, and the program the system starts for a link only forwards it |

## Building blocks

These are candidates, pinned when a story adopts them: `ksni` (tray on Linux), `ashpd` and `zbus` (portals: global shortcuts, background, settings), `interprocess` (the pipe or socket between launcher and application), `objc2-service-management` (login item), `gtk4-layer-shell`. `tray-icon`, `muda` and `global-hotkey` are not needed where a shell owns the native API, and `global-hotkey` supports only X11 on Linux.

## Sources

- windows-reactor: <https://github.com/microsoft/windows-rs/tree/master/crates/libs/reactor>, <https://docs.rs/windows-reactor>
- Win32 themes and Mica: <https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-windows-themes>
- objc2: <https://github.com/madsmtm/objc2>, <https://docs.rs/objc2-app-kit>
- cxx-qt: <https://github.com/KDAB/cxx-qt>
- Slint styles, license and windowing: <https://docs.slint.dev/latest/docs/slint/reference/std-widgets/style/>, <https://slint.dev/pricing>, <https://slint.dev/blog/making-slint-desktop-ready>
- egui on native look: <https://github.com/emilk/egui>
- layer-shell support by compositor: <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>
- Global shortcuts portal in GNOME 48: <https://release.gnome.org/48/developers/>
- Browsers, a Rust picker on Slint: <https://github.com/Browsers-software/browsers>
- Shared core with native front ends: <https://github.com/ghostty-org/ghostty>, <https://github.com/mozilla/application-services>
- ArcForge's native boundary: <https://github.com/stokaro/arcforge/blob/main/docs/architecture.md#native-presentation-boundary>

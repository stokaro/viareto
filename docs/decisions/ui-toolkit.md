# Decision: a native shell per platform over one description

Status: decided on 24 December 2026, when the owner confirmed WinUI 3 for Windows. That was the only platform with a real choice, between WinUI 3 and Win32 controls; on macOS and Linux the toolkit of the system was the starting point. Proposed on 17 December, with prototypes for macOS and Linux on 22 December and for Windows on 23 December ([#2](https://github.com/stokaro/viareto/issues/2)). Versions and facts below were checked in that week; the sources are at the end.

## Requirement

Viareto must look and behave native on each system and desktop: AppKit on macOS, Fluent on Windows 11, libadwaita on GNOME, Breeze on KDE Plasma. It is written in Rust. Its interface is small: a tray menu, a picker that appears for a link, a settings window with lists and a rule editor, two more lists and a welcome window.

## Decision

One Rust core, one toolkit-free description of every surface (`viareto-ui-model`), and one shell per platform that draws the description with that platform's own controls.

| Platform | Shell | State of the toolkit binding |
| --- | --- | --- |
| macOS | AppKit through `objc2` 0.6 and `objc2-app-kit` 0.3 | Generated bindings for all of AppKit. ArcForge already draws its settings forms, sheets, menus and alerts this way |
| Windows | WinUI 3 for every window, through [bindings that this repository generates](#winui-3-from-rust) with `windows-bindgen` 0.101; Win32 through `windows` for the tray icon and the dialogs of the system | Real WinUI 3 controls from Rust, no XAML files and no .NET. The runtime lies beside the program |
| Linux | GTK 4 and libadwaita through `gtk4` 0.11 and `libadwaita` 0.9; `ksni` for the status notifier item; `ashpd` for portals | Mature. `gtk4-layer-shell` [places the picker](layer-shell.md) on compositors that have layer-shell |
| KDE Plasma | Qt 6 and Kirigami through `cxx-qt` 0.10 | QML is its first-class target. A [separate build](../development.md#trying-the-plasma-windows) runs the application. The Linux launcher can select it on Plasma |

The application holds all state. It sends a shell a description (pages, rows, controls, tables, menu items, the picker's entries) and gets events back. A shell has no logic and no dependency on the core, so the shells cannot drift apart in behavior and a new one is a renderer.

Two parts of macOS cannot be written in Rust: Shortcuts actions and Focus filters need the App Intents framework, which is Swift only. [Swift code](../shortcuts.md) sends their commands to the running application ([#36](https://github.com/stokaro/viareto/issues/36)). The standard build puts that code in an extension. The sandboxed development build links it into the desktop program so it can reach the same private socket without an exception ([#382](https://github.com/stokaro/viareto/issues/382)).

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

Swift and SwiftUI on macOS, C# and WinUI on Windows, over a generated interface such as UniFFI, is what Ghostty, Mozilla's components and Bitwarden do. It gives the best tooling per platform, above all SwiftUI. It also gives three languages, three build systems and an FFI surface to a team that wants one language, and the owner asked for Rust. The description-and-events boundary keeps this door open: a SwiftUI shell could replace the AppKit one behind the same model. The list of rules shows the price: 169 lines with `objc2` in the prototype, and 74 lines for the same list in SwiftUI, written only for this comparison and checked by the compiler, not run. The interface between Swift and Rust would come on top. The list of the application has grown to about 590 lines since, with fields in its lines and a menu for each.

## Prototype results

State on 23 December 2026. The prototypes in [research](../../research/README.md) draw the same samples of `viareto-ui-model` on macOS and Linux. The one for Windows had made-up content and became the start of `crates/platform-windows`, so there is no copy of it in research. It ran on the machines of GitHub Actions, which have a desktop and no graphics card.

| | macOS, AppKit through `objc2` | Linux, GTK 4 and libadwaita | Windows, WinUI 3 |
| --- | --- | --- | --- |
| Surfaces drawn | Picker, settings, rule list, rule editor, script editor, welcome | The same | Picker, and a settings page with a choice, a switch, code, a list to reorder and a menu |
| Pictures | [light and dark](../../screenshots/prototype), drawn by the views without a window on the screen | [light and dark](../../screenshots/prototype), captured from an X11 display | [light and dark](../../screenshots/prototype), captured from the screen |
| Picker with six entries, in a window that is kept | 22 to 24 ms, slowest 32 ms | 6 to 7 ms, slowest 10 ms | 79 ms; the first one after the start 94 to 101 ms, slowest 110 ms |
| What the time covers | New content, layout, drawing and the hand-over to the window server, beside the visible displays | New content until the frame clock reports the paint, with software rendering | New content until its color is on the screen, with software rendering. One frame of the screen is 16 ms of it |
| Size of the release binary | 0.6 MB | 0.7 MB, without the libraries of the system | 0.6 MB, and 57 MB of WinUI beside it (64 MB on ARM64). Compressed, 21 MB |
| Lines of code, without comments | 1131, of which 169 for the list | 716 | 330, for less content |
| Versions | macOS 27.3 on an M3 Pro, `objc2` 0.6, `objc2-app-kit` 0.3 | Debian 13, GTK 4.18, libadwaita 1.7, `gtk4` 0.11, `libadwaita` 0.9 | Windows Server 2022 and 2025 on x64, Windows 11 on ARM64; Windows App SDK 2.6.4 |

Tried on Linux with a real pointer and keyboard under Openbox: a digit, a letter, the arrow keys, Return and Escape in the picker; reordering of rules by drag and by keyboard; a switch. Every event passed `Screen::check`. The accessibility tree has the names of the entries and buttons, and the entry of a profile is read with its browser.

On Windows the settings window was on the screen 130 to 270 ms after the start of the program, and 220 to 520 ms after the first start on a fresh machine. The process took 85 to 110 MB of memory. The picker had the keyboard as soon as it was visible.

### The application since then

The shells have replaced the prototypes, and the application was measured and tried with them on 23 and 24 December 2026.

| | From the click to the visible picker |
| --- | --- |
| macOS 27.3 on an M3 Pro, the shell alone | 32 to 42 ms for the first one, then 27 ms |
| macOS 15.8.3, virtual, Apple silicon | 244 ms, then 82 to 95 ms |
| macOS 26.7.3, virtual, Apple silicon | 503 ms, then 138 to 251 ms |
| macOS 15.8.3, virtual, Intel i7-8700B | 180 ms, then 136 to 267 ms, of which macOS takes 71 to 192 ms to hand over the link |
| Windows Server 2025, x64 | 74 to 98 ms, then 30 to 63 ms |
| Windows 11, ARM64 | 109 to 217 ms, then 45 to 91 ms |
| Debian 13 with X11 | 21 to 40 ms |

None of these machines but the first has a graphics card. The goal of 100 ms holds for Windows and Linux after the first picker, and for the real Mac. The virtual Macs miss it with the first picker, and two of the three with the later ones. Nobody has measured the whole way of a link on a real Mac.

VoiceOver on macOS 15 and 26, NVDA on Windows Server 2025 and Orca on GNOME read the picker, the menu and every window. [accessibility.md](../accessibility.md) has what they say.

On Plasma the GTK shell gives windows, header bars, lists and switches the appearance of GNOME. The Plasma build uses Breeze for those controls. Both shells use the same interface model, tray protocol and link handling. A [launcher](../architecture.md) without a toolkit chooses between executables so a desktop can install either build on its own. This also keeps the public command the same when a user changes desktops.

Not checked: Windows 10, Narrator, Windows and Linux on a computer with a graphics card, and the picture on the display of a real Mac. #43 and the test before a release have to cover them. Two parts of the plan were dropped, because the decision does not need them any more: a settings page in Win32 controls for comparison, and the size of a package that uses an installed runtime.

What the prototypes changed or showed:

- One description fits both platforms. The settings are a window with a toolbar of panes and right-aligned labels on macOS, and preference pages with boxed lists on Linux, without a hint in the model.
- macOS has no ready-made field to record a shortcut, and libadwaita only shows one. Both shells have to build it.
- libadwaita has no list inside a group of rows, so a list becomes a group of its own.

## WinUI 3 from Rust

The proposal was `windows-reactor`, a crate from the repository of `windows-rs` that has a model of its own for a window. The prototype showed what it leaves out and Viareto needs: icons and check marks in a menu, a text field with a fixed-width font, a window without a border, and closing that the application can refuse. It gives no way to the control behind its model, so these cannot be added from outside.

So Viareto uses the classes of WinUI themselves. `windows-bindgen` generates them from Microsoft's metadata, as it does for `windows-reactor`. All of WinUI would be 12 MB of source, so `tools/windows-bindings` reads the shell first and takes only the classes and members it names. The result is committed, and nobody needs the tool to build Viareto.

The Windows App SDK can be installed on the computer or lie beside the program. Viareto takes the second way: nothing has to be installed, and an update for another application changes nothing. `cargo xtask windows-runtime` downloads one pinned version, compares its checksum, and keeps 34 of its files. Speech, pictures, search, widgets and the texts in other languages stay out. The manifest inside the program tells Windows which file has which class.

What follows from it:

- The files are Microsoft's and not open source. Its terms allow an application to bring them along, unmodified; [THIRD_PARTY_NOTICES.md](../../THIRD_PARTY_NOTICES.md) names them.
- A package for Windows has 21 MB more than the program itself.
- A new version of the Windows App SDK is a change of the version and the checksum in `xtask/src/runtime.rs`, and a new run of the tool.

A shell in Win32 controls needs none of these files. It would look like ArcForge does: dark mode through undocumented themes, no Fluent menus, no cards, and every list drawn by hand. It stays the way back if the runtime makes trouble on real computers.

## Risks, and what answers them

| Risk | Answer |
| --- | --- |
| WinUI is made for C# and C++, and few use it from Rust | The bindings are generated, so they are as complete as the metadata. The shell runs on a real desktop in CI for each change. The way back is a shell in Win32 controls |
| A full settings window with tables in `objc2` is slow to write | ArcForge's form renderer shows it is practical. #2 measures the rule editor, the hardest surface |
| Three shells must keep the same features | The shells only render. The feature ledger and `cargo xtask layers` keep the logic out of them |
| A window cannot place itself or stay on top on GNOME Wayland | [#7](https://github.com/stokaro/viareto/issues/7) establishes what each compositor allows. Expected: at the pointer through layer-shell on KDE and wlroots, centered by the compositor on GNOME |
| GTK does not look like Breeze on Plasma | Prefer the Kirigami build on Plasma 6. Keep GTK available for other desktops and installations with a single shell |
| The picker must appear without a visible delay | Independent of the toolkit: the application stays resident with the picker window created and hidden, and the program the system starts for a link only forwards it |

## Building blocks

These are candidates, pinned when a story adopts them: `ksni` (tray on Linux), `ashpd` and `zbus` (portals: global shortcuts, background, settings), `interprocess` (the pipe or socket between launcher and application), `objc2-service-management` (login item), `gtk4-layer-shell` ([adopted](layer-shell.md)). `tray-icon`, `muda` and `global-hotkey` are not needed where a shell owns the native API, and `global-hotkey` supports only X11 on Linux.

## Sources

- windows-reactor and windows-bindgen: <https://github.com/microsoft/windows-rs/tree/master/crates/libs/reactor>, <https://docs.rs/windows-reactor>, <https://docs.rs/windows-bindgen>
- An application that brings the Windows App SDK along: <https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/self-contained-deploy/deploy-self-contained-apps>
- Classes of WinRT named in the manifest: <https://blogs.windows.com/windowsdeveloper/2019/04/30/enhancing-non-packaged-desktop-apps-using-windows-runtime-components/>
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

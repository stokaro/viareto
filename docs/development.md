# Development

The documentation for users has [its own folder and commands](site/README.md).

## Toolchain and prerequisites

Install [rustup](https://rustup.rs). The repository pins Rust **1.100.1** in `rust-toolchain.toml`; rustup selects it, with Clippy and rustfmt.

The CLI and the desktop program need a C compiler on every platform, for SQLite and the engine for scripts, and on Linux for the TLS library. The core needs none. The macOS shell needs the macOS SDK, and `cargo xtask bundle` needs Xcode itself: its command line tools lack `appintentsmetadataprocessor`, which describes the actions for Shortcuts. Xcode 16.4, 26.6 and 27.2 work. The Windows shell needs the files of WinUI beside the program:

```sh
cargo xtask windows-runtime       # once, and again when its version changes
```

The command downloads 170 MB from nuget.org, compares the checksum and leaves 60 MB in `target/windows-runtime`. The next build puts them beside the program. Without them everything compiles, and the windows do not start.

The default Linux shell needs GTK 4.14 and libadwaita 1.5 or later with their development files, and `pkg-config`. On Debian and Ubuntu these are the packages `libgtk-4-dev`, `libadwaita-1-dev` and `pkg-config`. Ubuntu 24.04 is the oldest system that has them. The CLI does without. The shell also compiles [gtk4-layer-shell](decisions/layer-shell.md), with `wayland-scanner` and `wayland-protocols`, which come with `libgtk-4-dev`. On Fedora they are the packages `wayland-devel` and `wayland-protocols-devel`.

To build the Plasma application, check every feature of the workspace or take pictures on Linux, install `qt6-base-dev`, `qt6-declarative-dev`, `qt6-declarative-dev-tools` and `lld` on Ubuntu. CXX-Qt uses LLD to link the Qt resources. Building the GTK application or the CLI alone takes no Qt.

## Shared build interface

`cargo xtask` runs the same commands locally and in CI.

```sh
cargo xtask check                 # formatting, layers, generated pages, licenses, Clippy, tests, build
cargo xtask check --target aarch64-pc-windows-msvc
cargo xtask layers                # dependency and license boundaries only
cargo xtask parity                # docs/parity.md matches the feature ledger
cargo xtask parity-sync           # regenerate docs/parity.md
cargo xtask policies              # release/policies and the table match the list of policies
cargo xtask policies-sync         # regenerate them, see docs/managed-settings.md
cargo xtask skills                # the skills for coding agents are complete, and their links lead somewhere
cargo xtask skills-sync           # write their entry points in .claude/skills
cargo xtask texts                 # the texts of the interface fit the code, and what a language is missing
cargo xtask notices               # licenses/dependencies.md matches the dependencies
cargo xtask notices-sync          # regenerate it, see licenses/README.md
cargo xtask build --release
cargo xtask test
cargo xtask ci-matrix             # the CI matrix, from release/targets.json
cargo xtask bundle                # target/bundle/Viareto.app, for development on macOS
cargo xtask sandbox               # target/sandbox/Viareto.app, to try the macOS App Sandbox
cargo xtask package               # the packages for users of this system
cargo xtask store-package         # the package for the Mac App Store
cargo xtask paddle-package        # direct Mac download, requires public configuration
cargo xtask update-feed           # the signed update feed for it, uploads nothing
cargo xtask msix                  # build and check a development MSIX on Windows
cargo xtask verify-package        # look into them, install, use and remove them
cargo xtask gui-capture           # pictures of every window, see screenshots/README.md
cargo xtask winget                # the files for winget, from both installers
cargo xtask extension             # the packages of the browser extension
cargo xtask windows-runtime       # the files of WinUI, with --target from another system
```

`check` is the gate before a code PR. Every Cargo command it starts uses `--locked`. `check`, `build` and `test` take `--target` and `--release`; a target other than the host needs its Rust target and linker, and its tests need a machine that can run them.

`layers` reads `cargo metadata`. It fails when a workspace crate is not registered in `xtask/src/layers.rs`, when a crate depends on a workspace crate outside its layer, when a headless crate reaches a toolkit through any dependency, or when a crate's license does not match the [licensing decision](decisions/licensing.md).

## Run the programs

```sh
cargo run --locked -p viareto-cli -- features
cargo run --locked -p viareto-cli -- features --json
cargo run --locked -p viareto-cli -- doctor --json
cargo run --locked -p viareto-cli -- browsers
cargo run --locked -p viareto-cli -- route https://example.com/
cargo run --locked -p viareto-system --example open -- APP https://example.com/
cargo bench -p viareto-core
cargo run --locked -p viareto
```

`viareto LINK...` opens links where the rules say. Without a link it runs as an application, or shows the settings of the one that runs. `viareto --resident` starts the application without a window on Windows and Linux. On macOS this switch runs only a link receiver. For Shortcuts and Focus on a Mac, start the desktop application without arguments. Where it can show no window, the receiver opens the links that later starts hand to it, until you end it. `viareto --dbus-service` is for the session bus of a Linux desktop, see [the session bus](architecture.md#the-session-bus-on-linux). The example `open` opens links in one installed browser through the launcher, for the manual check of a platform. Set `VIARETO_DATA_DIR` to a folder to keep a trial away from your own settings.

### Trying the macOS application

macOS gives links only to a bundle that declares them:

```sh
cargo xtask bundle
open -a target/bundle/Viareto.app --env VIARETO_DATA_DIR=/tmp/viareto-trial https://example.com/
```

The first command signs the bundle for this machine only. The second one starts it with settings of its own and sends it a link, without a change of the default browser. Without `--env` it uses your real settings. A bundle that ran is known to the system and appears among the browsers in System Settings; `lsregister -u` with its path takes it out.

The ordinary development bundle and the disk image target macOS 12.0 for the app, CLI, Safari extension and Share extension. The separate Shortcuts extension requires 13.0. The Mac App Store development sandbox targets macOS 13.0 throughout, including its embedded actions. Both `bundle` and `sandbox` check the minimum in each executable with `xcrun vtool -show-build` before signing. They set [the deployment target](https://doc.rust-lang.org/rustc/platform-support/apple-darwin.html) for the nested build only. The three Rust programs [track that environment variable](https://doc.rust-lang.org/cargo/reference/build-scripts.html#rerun-if-env-changed) so a cached binary with a different minimum gets relinked.

After `cargo xtask bundle`, run `bash xtask/src/check-apple-strings.sh target/bundle/Viareto.app` on macOS 13 or newer with Xcode 16 or newer. A test program reads the Services and Shortcuts tables through Foundation in English, Russian and a language that falls back to English. It also asks all ten actions and the Focus filter for their titles and descriptions, then checks the localized results without running any action. This command sets the language only for the test process. A [socket test](../xtask/src/check-handover.swift) also sends replies to the Shortcuts client over an anonymous socket pair. It verifies the complete request and confirmation for valid, refused, malformed and incomplete replies. It never contacts a running copy of Viareto.

The Captures job also registers a temporary copy on its disposable Mac. It switches the runner's preferred language for the Services agent, refreshes the services and opens the system menu with a link selected in a text view. It asks System Events to switch the runner between light and dark mode. It checks both commands, the background and the contrast of the labels. It reopens the menu until two images agree so AppKit can finish loading the icons. On exit it restores the original appearance and language list and removes the registered copies. The test only captures a window of its own process.

The launch and CLI tests that [register a temporary application](../shared/macos/registered.rs) need a path that Launch Services lists. Keep either Cargo's build directory or a writable checkout outside the system temporary directory. If Cargo's scratch directory is temporary, the tests use a fresh directory under the checkout's `target` and remove it afterward. If both locations are temporary, choose a build directory outside them. The CLI opening test still needs a disposable screen.

`cargo test -p viareto-platform-macos --all-features` draws the menu, the picker and the settings with AppKit and sends them events, with nothing on the screen. `--test shell -- pictures FOLDER` writes pictures of the picker and of the icons in the menu, `--test shell -- time` measures AppKit startup through the first menu, preparation of a six-entry picker, its first display and 30 displays in total. It uses sample data and excludes system browser discovery and input latency.

`cargo test -p viareto --all-features --test windows` runs the application with these windows and a system in memory. `--test windows -- pictures "$PWD/screenshots"` photographs the welcome window and every page of the settings. For that moment the real window is behind the picture of the desktop, where nobody sees it, and it does not take the keyboard. It is not the active window, so the accent color is missing. With `VIARETO_TEST_CONTRAST` set, the pictures show what somebody gets who has asked the system for more contrast.

The [Mac script pictures](../screenshots/script-editor) use the real editor and script engine. Before saving either appearance, the camera reads the result and console from AppKit and checks that both are in view. The mirror example has to produce `https://mirror.example/start` and `moved /start`. Adding `missing()` has to report a reference error on line six and keep that console line. An earlier answer or a timeout fails the capture. A [previous run](https://github.com/stokaro/viareto/issues/412) accepted a timeout as a successful picture. Each example runs once with the usual 500 ms limit. The window test also injects a timeout after the console line to check that the camera rejects it.

`cargo test --release -p viareto-script --test speed -- --ignored --nocapture` measures how much time a short script adds to the way of a link.

On macOS, `cargo test --locked -p viareto-platform-macos --features probe --test shell -- time-order` measures 20 updates of 32 browser rows and the corresponding destination menu offscreen. The measurement covers the native update on the main thread. It excludes settings storage and the wait between moves. Compare the same build profile and machine load.

`cargo test --locked -p viareto-platform-macos --features probe --test shell -- motion` briefly shows a sample picker with one entry. It reports the distance to the nearest edges in points. A negative value means the pointer is inside that edge. The test samples opacity and mouse handling through both fades. It leaves the keyboard alone and sends no input. The offscreen test `a_late_tick_finishes_the_picker_fade` holds the main loop past each deadline and checks the final state when it resumes.

With `VIARETO_TEST_SCREEN` set, `--test shell` presses real keys, dismisses the menu with clicks on and off the status item, moves the pointer into and out of both kinds of picker and drags a browser one row up and back down. CI uses a dedicated Mac for these checks. Leave it unset on any computer someone is using.

`cargo test -p viareto --features probe --test windows -- menu` briefly opens the native menu with sample data. It simulates the callback for a click in another app without an app switch and waits for AppKit to close the menu. It sends no mouse or keyboard input. Add a file path after `menu` to photograph the menu on a dedicated 1024 by 768 point display before closing it.

### Trying free mode in tests

Run the [desktop scenarios](../apps/viareto/src/app/tests/edition.rs) with the in-memory system. They select either a Mac or a Windows desktop and include an unrestricted Linux control. The other filters cover an open editor, a pending import and a rule managed by an organization.

```sh
cargo test --locked -p viareto --bin viareto --features probe -- app::tests::edition:: app::tests::rules::a_refund app::tests::rules::an_import_that app::tests::managed::free_mode
cargo test --locked --manifest-path research/store-access/Cargo.toml
```

The [14-day trial cases](../apps/viareto/src/app/tests/edition/period.rs) use a simulated clock. They start in General and cover the offer, cancellation, a delayed answer, the end time, a sleeping computer, a pending picker and a purchase at the deadline. The screenshots use January 2, 2027 at 10:00 UTC as the start and the local Xcode fixture's sample price. The deadline is January 16 at the same time. Neither value sets a public price or a date in the application.

The [offer](../apps/viareto/src/app/tests/edition/buying.rs) has cases for each answer of the store. The [purchase experiment](../research/store-access/README.md) and the desktop use the same choice policy and trial dates. Only tests can supply a simulated change of access. There is no command-line option, environment variable or settings field for that change. The [native pictures](../screenshots/README.md) use the application's real frames and the test browser list. No step above contacts either store.

`bash xtask/src/check-store.sh` tries [the adapter for StoreKit](../crates/platform-macos/store/Store.swift) with the local store of Xcode, without an account and without money. Do not run a part of it by hand: macOS sends the first purchase of a new program to the App Store, where a window asks for an account, and the script prepares the local store in a run of its own to prevent that. `cargo xtask store-app` makes the edition for the store in `target/store`, for `xtask/src/check-store-app.sh`. That one presses the buttons in the settings and sends links, and only a disposable Mac runs it.

### The endings of sites

`crates/core/data/public_suffix_list.dat` is the part of the registries from the [Public Suffix List](https://publicsuffix.org), without its comments. Renew it from time to time, and before a release:

```sh
curl -o target/public_suffix_list.dat https://publicsuffix.org/list/public_suffix_list.dat
cargo xtask suffixes-sync
cargo test -p viareto-core
```

The file names the version and the commit of the list. Write both into [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) as well. The task itself makes no request.

### The extension in real browsers

`extensions/browser/tests/ways/run.mjs` loads the extension into Chromium or Firefox, clicks on links in every way there is, and compares where each one opened. [The page about the extension](browser-extension.md#working-on-it) has the commands. It needs Linux and a display, and uses a folder of its own for the settings and the profile. CI runs it with both browsers. A folder in `PICTURES` gets pictures of the page with the sites.

### Trying the Linux windows

`cargo test -p viareto-platform-linux --all-features` draws the samples with GTK and uses them. The windows are on the screen meanwhile and take the keyboard, so it does so only with `VIARETO_TEST_SCREEN` set. A virtual screen keeps them away from yours:

```sh
VIARETO_TEST_SCREEN=1 xvfb-run -a -s "-screen 0 1400x1000x24 -noreset" sh -c "openbox & sleep 1; cargo test -p viareto-platform-linux --all-features"
```

The same variable makes `cargo test -p viareto --test click` start the application itself and send it links. `-noreset` keeps the virtual screen when its last window closes. The window manager is there because every desktop has one: without it GTK 4.14 closes a menu that changes its size. One of these tests starts a `sway` without a screen for the [picker on Wayland](decisions/layer-shell.md), and does nothing where Sway is not installed. CI has it.

The test starts itself again under `dbus-run-session`, so that the tray of your desktop is not part of it. `--test shell -- pictures FOLDER linux-gnome` writes a picture of every page and dialog; the last word only goes into the names. With `VIARETO_TEST_CAMERA` a program of yours takes the pictures: it gets the name of the file and has to photograph the screen. `--test shell -- try settings rules` shows one window until you close it and prints what you do there.

### Trying the Plasma windows

Build the desktop program with Qt and Kirigami alone on Linux with

```sh
cargo build --locked -p viareto --no-default-features --features plasma
```

The default development build uses GTK. [The packages](#packages-for-linux) build both shells separately. If both features are enabled, as in the workspace check, the application uses GTK. A build with only `plasma` needs no GTK. To try both shells together, copy each build before the next build replaces it. Use a fresh directory on Linux.

```sh
dir=$(mktemp -d)
cargo build --locked -p viareto --no-default-features --features plasma
cp target/debug/viareto "$dir/viareto-plasma"
cargo build --locked -p viareto -p viareto-launcher -p viareto-cli
cp target/debug/viareto "$dir/viareto-gtk"
cp target/debug/viareto-launcher "$dir/viareto"
cp target/debug/viareto-cli "$dir/"
cargo test --locked -p viareto-launcher
```

Run `"$dir/viareto"` for automatic selection. The launcher looks for a whole `KDE` or `Plasma` entry in the colon-separated `XDG_CURRENT_DESKTOP` list. A session reporting `KDE_SESSION_VERSION=5` prefers GTK. With no desktop list, only `KDE_SESSION_VERSION=6` selects Plasma. Other sessions prefer GTK. The two values of `VIARETO_SHELL`, `gtk` and `plasma`, override this choice. Names are case insensitive. An unknown value uses automatic selection.

Quit the running instance before trying a different shell. For example, run `VIARETO_SHELL=gtk "$dir/viareto"`. If the preferred executable is missing or cannot start, the launcher tries the other one. Neither a shell's exit status nor an error after startup causes another attempt. The launcher ignores symbolic links for both shell names. The files need to be regular executables with their runtime dependencies installed.

Use a private session for the window tests. The program takes the Viareto name on its session bus and the tests send and withdraw a notification.

The test starts the [Kirigami shell](../crates/platform-kde) on a display reserved for tests. It needs Plasma 6 with a running panel, a session bus, Breeze, LayerShellQt for the picker, the KDE desktop style for Qt Quick, Kirigami 6, the KWindowSystem QML module, the avatar component from Kirigami Addons, Qt Quick Controls and Qt Test. [The picture script](../xtask/src/package/capture.sh) lists the packages for Ubuntu 26.04.

```sh
VIARETO_TEST_SCREEN=1 VIARETO_TEST_PLASMA=1 cargo test --locked -p viareto-platform-kde --all-features
```

The test sends two links with a token and a call to activate the application. It checks the sender and waits for the name to become available when the shell releases it. The application tests in `cargo test --locked -p viareto --no-default-features --features plasma --test click` use a fake browser. Set `VIARETO_TEST_SCREEN=1` on a disposable Plasma desktop to include the tests that start the live application. The Sway test starts another compositor without a screen. It checks the layer and then removes and restores its only output. The Plasma capture runs all the click tests with the matching desktop binary.

The Plasma picture session also sets `VIARETO_TEST_KDE_POINTER=1`. Its private Sway gives the nested KWin a pointer. The test checks the placement of both kinds of question, presses the position of the original link again and then chooses another entry. It also asks for a picker before Qt reports that it is ready. The dedicated click test uses `VIARETO_TEST_PACKED=1` inside the container to find the program built alongside it.

For each appearance the [picture script](../xtask/src/package/capture.sh) also starts a private Xvfb with Openbox on the same session bus. Only the Qt test runs there, with `QT_QPA_PLATFORM=xcb`, `XDG_SESSION_TYPE=x11`, no `WAYLAND_DISPLAY` and `VIARETO_TEST_KDE_X11` set to the new display name. XTest sends actual keyboard and pointer events to that server. Never set the variable to a personal display. The test claims a shortcut as another program, exercises a second shortcut inside and outside the menu, records it in Settings and checks the panel modifiers. It opens both kinds of picker and tries two different buttons at the same spot. It also opens the menu near opposite corners of the display. XTest clicks a submenu entry through the window mask. The same checks run again with `QT_SCALE_FACTOR=1.5`. See [the installed application](reference/platforms.md#using-the-installed-plasma-application) for a manual pass through the public command, the real panel and two test browsers.

The test reads its own StatusNotifierItem from the panel, inspects the menu and chooses a command with an activation token. It reopens the shortcut menu during the closing animation and checks Escape at both levels. It tries a message and the menu in Settings after it hides the icon. The capture checks for QML binding errors while the translated windows open and close, including the mirrored drawer.

The test restores separate sizes for Settings and Welcome. It checks which window has the keyboard before and after a redraw, resizes Settings and reopens it after maximizing. In a disposable session, `WAYLAND_DEBUG=client` shows the single activation request with the example token. The token grants no rights. With Qt Quick 6.8 or later a client of AT-SPI can listen for `object:announcement` while the test runs with `QT_LINUX_ACCESSIBILITY_ALWAYS_ON=1`. The test announces “Settings updated” once.

The test chooses a browser with the mouse, arrow keys and shortcuts. It tries the profile menu, types ahead of a search reply, edits an address, checks waiting links and closes the QR popover. It checks that a quiet picker ignores a digit and that a menu choice gets only one answer.

The test clicks a switch in General, redraws it from a new frame, changes the language with the keyboard and visits every page. It tries search, time entry, a shortcut, a range selection, a drag, a menu, both editors, an alert, sheets and the choices for waiting links. In History it resizes a column, copies a selection and uses a row menu while the window updates. In the log it checks the newest line, scrolls back and lets older rows expire. It checks every answer against the screen.

The [picture script](../xtask/src/package/capture.sh) also sets `VIARETO_TEST_KDE_DIALOGS=1` in its disposable home on Plasma. That test needs the in-process KDE chooser, a Documents folder and the sample desktop entry that the script writes. It accepts a name without writing the file, cancels the folder chooser and finds the sample application. It cannot drive a chooser that a portal opens in another process. The default browser and the settings of the machine stay as they were. Without a test desktop, the tests of the model still run. `cargo xtask gui-capture` runs the window test in both appearances on Plasma.

### Trying the Windows windows

`cargo test -p viareto-platform-windows --all-features` runs WinUI on your screen, so it does so only with `VIARETO_TEST_SCREEN` set. The machines of GitHub Actions have a desktop where nobody works, and CI runs the test there. The test reads the windows as a screen reader does, through UI Automation, and types and clicks with the keyboard and the pointer of the system. A case that another program disturbs, because its window takes the keyboard, runs once more, also when that window is gone again by the time the case fails. A window that keeps the keyboard fails the cases that type. CI closes the first setup of Windows for that reason, which a new machine of GitHub can still show. On the disposable Windows runner the [picture job](../.github/workflows/captures.yml) also checks for the System Properties message about a temporary paging file. It presses OK only on that message with a single button. The job leaves virtual memory settings alone.

```powershell
$env:VIARETO_TEST_SCREEN = "1"
cargo test -p viareto-platform-windows --all-features --test shell
cargo test -p viareto-platform-windows --all-features --test shell -- try settings browsers
cargo test -p viareto-platform-windows --all-features --test shell -- pictures C:\pictures light
```

The second command shows one page of a window until you close it, and prints what you do in it. The third one writes a picture of every page and every dialog; the last word only goes into the names, because the colors are those that the user chose for Windows. `cargo xtask gui-capture` takes the same pictures and lets Axe.Windows look for mistakes, see [screenshots/README.md](../screenshots/README.md).

The Windows picture test waits up to five seconds for content inside each window. It checks the bitmap before saving it and ignores the border, caption and extra space for popovers. For Settings search, UI Automation can report both suggestions while the screen still shows the navigation list. The test checks the two titles in the automation tree and looks for text across both title rectangles in the same frame. It never types the query again. In the store preview of Browsers, the three visible choices have checked switches in the saved order. The test verifies their state in the form and in UI Automation, then compares each track with its surroundings to see that the fill has appeared. It accepts different accent colors. A delayed or failed capture reports the number of observations, elapsed time, window size and last result.

`cargo test -p viareto --test application` starts the program itself with settings of its own, sends it clicks and looks at what reaches the browser. The browser is a copy of the test, registered temporarily under a unique name in the test account. The fixture checks that the name is unused and removes only its own registration. It uses a temporary roaming data folder. It needs `VIARETO_TEST_SCREEN` too.

For the resident test, eight forwarding processes start together and another five start in quick succession. Only that test turns on history in the temporary settings. Each browser writes all of its arguments under one lock. The test compares the exact URLs expected, the application's history and the browser log. It checks again after shutdown for late duplicates. The order can differ. The failure report shows only synthetic paths and the number of pending links. A history entry records what the application considered a successful launch. Only the test browser can say what reached it.

`cargo clippy -p viareto-platform-windows --target aarch64-pc-windows-msvc` checks the shell on any system that has the Rust target.

When the shell uses a new class or a new member of WinUI, the bindings have to be written again. This works on any system:

```sh
cargo xtask windows-runtime --target aarch64-pc-windows-msvc
cd tools/windows-bindings
cargo run --release
```

A class that `types.txt` does not have is not found by the compiler. Add it there first.

### Trying a Linux desktop without a monitor

The rules about focus, tokens and the tray belong to the desktop, and a virtual X screen has none of them. These desktops run in a container without a graphics card, each with a D-Bus session of its own:

- **GNOME.** `gnome-shell --headless --virtual-monitor 1400x1000 --unsafe-mode` with `LIBGL_ALWAYS_SOFTWARE=1`. It wants a login service on the system bus; `python3 -m dbusmock --system --template logind` on a private bus is enough. With `--unsafe-mode` the method `org.gnome.Shell.Eval` runs JavaScript in the shell, which can press keys and click through a virtual device, and `org.gnome.Shell.Screenshot` takes pictures. Leave XWayland on: the clipboard needs it there.
- **Plasma.** `kwin_wayland` and `plasmashell` in a window of a Sway that runs with `WLR_BACKENDS=headless`. `grim` takes pictures of Sway. KWin needs `KWIN_COMPOSE=Q`, and version 6.8 can no longer draw this way: its window never appears, although links open. Ubuntu 26.04 has 6.6. GTK programs get the icons and the fonts of KDE only with `kde-config-gtk-style` and `xdg-desktop-portal-gtk`.
- **Sway, niri, labwc, COSMIC.** Sway and labwc run alone with `WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman`, niri and `cosmic-comp` in a window of such a Sway. `wtype` types and `grim` takes pictures. `WLR_HEADLESS_OUTPUTS=2` gives labwc two outputs, and `wlr-randr` switches them off and on. `WAYLAND_DEBUG=1` prints every request of Viareto.
- **X11.** `openbox` and `xfce4-panel` in Xvfb, with `xdotool` for the keys and the pointer.

`xtask/src/package/session.sh` starts the first two, or Xvfb, runs a command in them and takes pictures. `desktop.sh` beside it installs what they need in a container. `verify-package` and `gui-capture` use both.

Set `VIARETO_DATA_DIR`, or use a home folder made for the trial.

### Trying the clipboard

The tests of the clipboard that everybody uses overwrite what you copied, so they run only with `VIARETO_TEST_CLIPBOARD` set, as in CI. On Windows they use PowerShell as the other program. On Linux they need `xclip` under X11 and `wl-clipboard` under Wayland.

## Packages for Linux

`cargo xtask package` makes the files that [the decision about packages](decisions/linux-packages.md) names, in `target/package/TARGET`, each with its SHA-256 beside it. Install the build dependencies for both GTK and Qt listed above, `dpkg-dev`, `rpm`, `binutils` and `git` for the commit. The builder copies each configuration before Cargo replaces the executable. It emits the common, GTK and Plasma packages in both formats and a portable archive for each shell. The Debian and the RPM package depend on the version of glibc on the machine that makes them, so packages for users come from Ubuntu 24.04.

A version such as `0.1.0-dev` becomes `0.1.0~dev+20261224123518.9a17c04`, with the time and the commit. Package managers put it before `0.1.0` and after an earlier commit. A release has the plain version.

The files that a package brings and those that Viareto writes itself without one are the same, in `crates/system/linux`. The rest is in `release/linux`.

`cargo xtask verify-package` needs `docker` and runs on any system. It uses the settings of `docker`, such as `DOCKER_CONTEXT`, and copies the files, so the containers can be on another machine. Its result is `viareto-TARGET.evidence.json` beside the packages, with all eight hashes and the files and results for each of the 13 test installations. When a check fails, `kept` beside the packages has a picture of the desktop at that moment, what Viareto and the desktop said, and the links that arrived. CI keeps that folder as an artifact, on every system. CI runs both commands for each pull request and keeps the files for 14 days.

## Try the macOS sandbox

Use a test account or a disposable Mac. The two builds share the development bundle identifier. Keep only one registered copy when trying links. Do not select either one as the default on a working desktop.

```sh
cargo xtask sandbox
```

Both `cargo xtask test` and `cargo xtask check` exercise the system crate twice on macOS. The desktop tests use all features to check the sandbox limits. The terminal CLI suite runs with the ordinary system crate in a separate Cargo invocation, so it can also check profiles and arguments through Launch Services. Selecting both together with `--workspace --all-features` gives the CLI the restrictions of the sandboxed helper.

The sandbox tests need a code identity to save permissions. On Intel targets [the system crate](../crates/system/build.rs) asks the linker for an ad hoc signature on its test and example executables when `mac-app-sandbox` is enabled. Apple silicon gets it by default. This needs no certificate or signing key. Neither the application nor the CLI inherits this linker option.

This builds for the current Mac. `--target` and `--release` work as for `bundle`. Cargo keeps the intermediate programs in `target/sandbox-build` and the result in `target/sandbox/Viareto.app`. The Swift inputs go to `target/sandbox/hosted` first, so Cargo can create and mark its own cache directory. With a fresh build, `cargo clean --target-dir target/sandbox-build` clears the nested Cargo output while keeping the inputs and app. The build leaves older, unmarked cache directories alone. The command does not install or launch the application. It needs no signing account. It checks the ad hoc signatures and compares the entitlements read back from every signed program with the property lists in [apps/viareto/macos](../apps/viareto/macos). A mismatch fails the command.

Both the desktop application and its command-line helper use `viareto-system/mac-app-sandbox`. This feature controls which operations the programs offer. The desktop also enables `viareto-platform-macos/mac-app-sandbox` to balance the access supplied by AppKit. The entitlements on the signed bundle enable confinement. Just running the executable from the Cargo build folder does not test the sandbox. The embedded helper inherits the application's sandbox and is for the application to start. For a terminal, build the standalone CLI as usual.

The standard development bundle, the [disk image](#package-for-macos) and the [manual signing check](../.github/workflows/release.yml) use the standard build. The sandboxed build is a development check for [#40](https://github.com/stokaro/viareto/issues/40). It has no store signature, provisioning profile or purchase flow. The [package for the store](#package-for-the-mac-app-store) has the same application for both architectures.

- Web links still go through the rules. Browsers can open ordinary links, including in the background where supported. This build passes no arguments itself. It opens profiles of [Chrome, Chromium, Brave and Vivaldi](decisions/mac-browser-profiles.md) with a file. Other profiles, private and new windows, app windows and extra arguments need [the script](decisions/mac-browser-profiles.md#the-script) from the page Browsers. A saved rule with a missing profile, or with one of another browser, reports the problem and uses the browser without the profile. A Chromium web app that needs a browser switch fails before sending the link, so the router can use its fallback.
- This build does not use another application's menus or read its window titles. It does not look through Slack's files for workspaces. It cannot run shortcuts as destinations. An [existing rule](../screenshots/sandbox) keeps the action and shows the reason. The Safari and share extensions are included.
- For [Shortcuts and Focus](shortcuts.md#how-it-works), the desktop program hosts the actions. The build checks that only this executable links App Intents, that it loads the framework at launch and that all ten actions, the Focus filter and both entity types declare macOS 13. After signing, the [sandbox check](../xtask/src/verify-sandbox.sh) also verifies the three bundle identifiers in the signatures and property lists, the three declared minimums and all four Mach-O deployment targets. After the build, `bash xtask/src/check-apple-strings.sh --hosted target/sandbox/Viareto.app` checks the Services and action labels. Use macOS 13 or later and Xcode 16 or later.
- The [CI link test](../xtask/src/check-sandbox.sh) runs only on a disposable GitHub-hosted Mac. It installs a temporary copy and starts only that copy. The sandboxed program uses settings in its own container and routes two links to a test browser. The test checks browser registration for HTTP and HTTPS and [shares](../xtask/src/check-sandbox-share.swift) a link while Viareto is closed and two more while it runs. The test compares history with two browser logs so that an ordinary open cannot satisfy the share rule. None of these steps selects a default browser.
- [The action test](../xtask/src/check-sandbox-actions.swift) runs the Swift actions in a disposable sandbox with copies of the resident and the helper. It exercises all ten actions and the Focus filter. It checks startup, browser choices, launching the test browsers, cleaning links, reading a supplied context file, changing both browser settings, applying and ending a Focus override and delivering a link once. It uses no saved shortcuts and leaves the system Focus alone. The actions still need testing in Shortcuts and System Settings with the store identity.
- For folder permissions, it signs a temporary copy of the helper as a separate sandboxed test application and uses a directory inside that test container across several invocations. After moving the directory and replacing it, the test checks that new changes stay local and both directories remain untouched. The embedded helper keeps its original signature and inheritance.
- The [profile test](../xtask/src/check-browser-profiles.sh) needs an unused GitHub-hosted Mac with Chrome and Firefox. It makes two profiles with different languages in each and sends links through the installed sandboxed application. Its [driver](../xtask/src/check-browser-profiles.swift) presses "Allow Google Chrome…" in the settings and confirms the panel of the system. A local page notes the language of each request. Every link has to arrive once and in its profile: while the browser is closed, before and after the permission, and after a restart of Viareto. For Firefox it lets Viareto save its script, and then changes the script, which must not run any more.
- The [external folder trial](../xtask/src/check-folder-panel.sh) needs an unused GitHub-hosted Mac. It signs the [window test](../apps/viareto/tests/windows/folder.rs) as a separate application with the sandbox entitlements. It processes events until the AppKit delegate reports that launch is complete. In Advanced it opens the real system panel with a temporary starting directory. AppKit must report the visible panel and the expected folder before the [driver](../xtask/src/check-folder-panel.swift) can press the enabled “Use This Folder” button. It searches only the windows of the expected foreground process and bundle, including the sheet that owns the focused control. It never asks for accessibility permission. The driver requests one press. A modal action [can complete without an acknowledgment](https://developer.apple.com/documentation/applicationservices/1462091-axuielementperformaction). With or without that acknowledgment, only the application's own callback can confirm the choice. The program checks the path returned by the panel and saves a bookmark with the normal settings code. It must lose access when that selection ends, without quitting first. The next launch has to reopen the bookmark for each exchange. The test checks a denied read after each one.
- Three fresh launches of that same test application change a setting through the bookmark, disconnect, then check the remaining local settings. The test compares the external file across those steps, checks that the grant stays local and verifies that a sibling folder remains unreadable. The ordinary window tests still run without pressing keys in a file panel.
- Before distribution, try a folder outside the container in a signed store build. Choose it in Advanced, quit and relaunch, change a setting and check the file. Move the folder and create an empty one at the previous path. Check for an access problem, unchanged local routing and no writes to the replacement. Stop sharing, select the intended folder and verify that synchronization resumes. Also check extension delivery, login and defaults on the supported systems. The ordinary package checks do not qualify that build.

## Package for macOS

`cargo xtask package` makes `target/package/universal-apple-darwin/Viareto-VERSION-unsigned.dmg` with its SHA-256. The application in it runs on Apple silicon and Intel from macOS 12 on. It needs both Rust targets:

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo xtask package
cargo xtask verify-package
```

CI does the same for each pull request and keeps the image for 14 days. No developer signed it, so macOS refuses to open it after a download. To run it all the same, drag it to Applications, open it once, and choose **Open Anyway** in System Settings, Privacy & Security.

`verify-package` looks into the image: the architectures, the oldest macOS, what the application declares, the extensions for Safari, the share menu and Shortcuts, the licenses and the signature. With `VIARETO_TEST_SCREEN` set it also puts the application into `/Applications`, opens links with it in two browsers made for the check, puts the new build over an older one and removes it. Do not set it on a computer that somebody uses. The result is `viareto-universal-apple-darwin.evidence.json` beside the image.

These variables sign the image. The end of the name says what is missing: `-unsigned`, or `-not-notarized` when only the first one is set.

| Variable | Value |
| --- | --- |
| `VIARETO_SIGN_IDENTITY` | The name of a Developer ID Application certificate in the keychain |
| `VIARETO_NOTARY_KEY` | The file with a key for the App Store Connect API |
| `VIARETO_NOTARY_KEY_ID`, `VIARETO_NOTARY_ISSUER` | The identity of that key and of its issuer |

The [signing check](../.github/workflows/release.yml) starts only on a [manual dispatch](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow). A maintainer can choose **Actions → Verify macOS signing → Run workflow** and select a trusted revision. A push, including a version tag, cannot start this job. When a maintainer dispatches it for a tag, the existing check still requires the tag to match `vVERSION`.

The temporary runner builds, signs, notarizes and checks the image. Only the JSON verification report is retained as `viareto-universal-apple-darwin-verification` for 14 days. [Repository readers can download artifacts](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/download-workflow-artifacts), so the signed image stays on the runner. Only the [separate Paddle package](../release/paddle/README.md) makes a disk image with purchase controls. The job uses these secrets from the environment `release`:

| Secret | Value |
| --- | --- |
| `APPLE_CERTIFICATE_BASE64` | The Developer ID Application certificate with its private key, a `.p12` file in Base64 |
| `APPLE_CERTIFICATE_PASSWORD` | The password of that file |
| `APPLE_SIGNING_IDENTITY` | The name of the certificate |
| `APPLE_API_KEY` | The text of the `.p8` file with the key |
| `APPLE_API_KEY_ID`, `APPLE_API_ISSUER_ID` | The identity of the key and of its issuer |

An unsigned CI run cannot establish notarization or Gatekeeper acceptance. Record those results in [#40](https://github.com/stokaro/viareto/issues/40) only after a successful manual check.

The icon is `apps/viareto/macos/Viareto.svg`. After a change, make `Viareto.icns` again with `rsvg-convert` and `iconutil`:

```sh
mkdir Viareto.iconset
for size in 16 32 128 256 512; do
  rsvg-convert -w $size -h $size apps/viareto/macos/Viareto.svg -o Viareto.iconset/icon_${size}x${size}.png
  rsvg-convert -w $((size * 2)) -h $((size * 2)) apps/viareto/macos/Viareto.svg -o Viareto.iconset/icon_${size}x${size}@2x.png
done
iconutil -c icns Viareto.iconset -o apps/viareto/macos/Viareto.icns
```

## Direct download with Paddle

The [release guide](../release/paddle/README.md) covers the offline trial, test codes, sandbox purchases and live Developer ID image. On macOS, `bash release/paddle/check-macos.sh` builds both slices and checks the trial across restarts, offline activation, and rejection of keys from a different issuer, app or environment. It uses public test vectors. It also signs an update feed for the image with a temporary key. Keep license issuance, private signing keys and delivery infrastructure outside the app repository.

On a disposable GitHub-hosted Mac the same command runs the [update test](../release/paddle/check-updates.sh). It installs an older build, makes it the default browser and lets it find this one on a local server. A feed with another signature, a changed feed and a damaged image must leave the old version working. The new one may take its place only after the picker is closed. Then the default browser, the settings and links have to work as before. The server notes every request with its headers.

## Package for the Mac App Store

`cargo xtask store-package` builds the [sandboxed application](#try-the-macos-sandbox) with the [free mode and the purchase](interface.md#free-mode) for Apple silicon and Intel and puts it into an installer package, `target/package/mac-app-store/Viareto-VERSION-BUILD-unsigned.pkg` with its SHA-256. It needs Xcode and both Rust targets. It uploads nothing and registers nothing. CI makes the unsigned package for each pull request.

[The check](../xtask/src/verify-store.sh) unpacks the finished package. It looks at the architectures, the identifiers, the entitlements, the oldest macOS, the version and build of the application and its extensions, the icon, the licenses, the rights of the files, whether both parts have the purchase, and the fields about the SDK and Xcode. Xcode writes those fields itself, and [App Store Connect takes a build without them for one of a beta version](https://developer.apple.com/forums/thread/725737). It refuses a file with the attribute `com.apple.quarantine`, because App Store Connect does too. The program of each extension has the name of its folder, such as `ViaretoShare` in `ViaretoShare.appex`. App Store Connect refused the first package because of that, with the error 90362.

| Variable | Value |
| --- | --- |
| `VIARETO_STORE_IDENTITY` | The name of the certificate "Apple Distribution" in the keychain |
| `VIARETO_STORE_INSTALLER` | The name of the certificate "3rd Party Mac Developer Installer". `security find-identity -v` lists both |
| `VIARETO_STORE_PROFILES` | A folder with `com.stokaro.viareto.provisionprofile` and the same for `.safari` and `.share` |
| `VIARETO_BUILD_NUMBER` | One to three numbers with points between them. Without it, the number of commits. Two uploads of one version need different ones |

The end of the name says what is missing for an upload: `-unsigned` without the certificates, `-without-profiles` without the profiles. [A Mac application without restricted entitlements needs no profile](https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles), but TestFlight takes no build without one. With the profiles the application and both extensions get their identifiers in the signature. A signed package needs a clean working copy, so that `BUILD-INFO.json` names its commit.

A package with profiles is for users, so the version in `Cargo.toml` must have no suffix such as `-dev`. After an upload raise it, for example to `1.1.0-dev`. App Store Connect takes several builds of one version, with different numbers of the build.

Keep a signed package to yourself. A build with the signature of the store does not start from the Finder. Try it with TestFlight.

### Before the first upload

Only the owner of the developer account can do this, and the first two steps cannot be taken back completely:

1. Choose the account that sells Viareto. Its certificates sign the package, and the store shows its name.
2. In the developer portal, register `com.stokaro.viareto`, `com.stokaro.viareto.safari` and `com.stokaro.viareto.share` for macOS. In App Store Connect, make the record of the application with the name and the first identifier.
3. Make a distribution profile for the Mac App Store for each of the three and download them into one folder under the names above.
4. Make the two In-App Purchases of the application. Both are non-consumable, and the identifiers have to be exactly these, because the application asks for them: `com.stokaro.viareto.full` with the price, and `com.stokaro.viareto.trial` for free. [Apple wants the name "14-day Trial"](https://developer.apple.com/app-store/review/guidelines/#in-app-purchase) for the second one. An identifier cannot be used again after a deletion. Selling needs the Paid Apps Agreement with the bank and tax data.
5. Run `cargo xtask store-package` with the four variables and upload the package with Transporter.
6. Answer the question about encryption. Viareto makes HTTPS requests with the TLS of macOS and has no encryption of its own. [Apple says that this is typically exempt](https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations). `ITSAppUsesNonExemptEncryption` is not in the property list, because this is a statement of the seller.
7. Install the build from TestFlight, go through the open points of [#40](https://github.com/stokaro/viareto/issues/40), start the trial and buy the full version. TestFlight takes no money for it.

[release/mac-app-store](../release/mac-app-store/README.md) has the texts, the pictures and the answers for the forms, in English and Russian. `cargo xtask listing` checks them against the limits of Apple, and `cargo xtask listing-pictures` takes the pictures again. The submission also needs the price and the terms from [#3](https://github.com/stokaro/viareto/issues/3).

### Browser access after a Mac build change

If the switches for Firefox or Chrome turn off when Viareto restarts, first check that only the intended copy runs. A personal build signed the same way on every update can keep a stable identity. An older development build can leave macOS with a requirement tied to that binary.

On macOS 27.3, the relevant Console message from `tccd` says the existing code requirement for `com.stokaro.viareto` and `SystemPolicyAppDataDetailed` failed to match. For that specific problem, quit Viareto and reset just its decisions for other apps’ protected data. You will need to grant any wanted permissions in that category again.

```sh
tccutil reset SystemPolicyAppDataDetailed com.stokaro.viareto
```

Open the installed Viareto. In Browsers, choose **Files & Folders…**, click ⓘ beside Viareto and allow only the browsers you use. Click **Done**. Return to Browsers and check that the profiles appear. Reopen Viareto and confirm that the switches stay on. The reset grants no access by itself.

## Packages for Windows

`cargo xtask package` makes the installer and the archive that [the decision about packages](decisions/windows-packages.md) names, in `target/package/TARGET`, each with its SHA-256 beside it. It needs a .NET runtime for WiX, version 6 or later, and brings WiX and the files of WinUI itself.

An MSI has no place for `-dev`, so every build before the release has the version `0.1.0` there, and a later one replaces the earlier one. The commit is in `About\BUILD-INFO.json`.

`cargo xtask verify-package` installs an older build, opens links through Viareto in two browsers made for the check, puts the new build over the running application, and removes it, once with the settings and once without them. It changes your account and ends your Viareto, so it runs only with `VIARETO_TEST_SCREEN` set, on a machine that nobody uses. CI does both for each pull request, on x64 and ARM64.

Useful properties of the installer:

```powershell
msiexec /i viareto.msi /qn                      # without windows
msiexec /x viareto.msi /qn                      # remove Viareto, keep the settings
msiexec /x viareto.msi /qn DELETESETTINGS=1     # remove both
msiexec /i viareto.msi /l*v install.txt         # with a log
```

`cargo xtask winget` fills the description in `release/windows/winget` with the version and the hashes of both installers. Put the packages of the other architecture from CI into their folder first. The links in it work once a release has these files. `winget validate` accepts them. Nothing was sent to winget yet.

The icon `apps/viareto/windows/Viareto.ico` comes from `crates/system/linux/com.stokaro.viareto.svg`, in the sizes 16, 20, 24, 32, 40, 48, 64 and 256.

### MSIX for development

Run this on Windows with the [Windows SDK](https://learn.microsoft.com/en-us/windows/msix/package/create-app-package-with-makeappx-tool) installed. Both the x64 and ARM64 CI jobs use their native target. A developer can also specify `--target x86_64-pc-windows-msvc` or `--target aarch64-pc-windows-msvc` with that Rust target and its linker.

```powershell
cargo xtask msix
```

The command looks for `MakeAppx.exe` under `WindowsSdkVerBinPath` or in the newest version of the Windows Kits 10 bin folder with a compatible tool. It builds the release programs and stages them with WinUI, notices and build information. It reads the machine type of every executable and library and compares it with the target. It uses the 256-pixel PNG already in the application icon.

MakeAppx validates and packs the layout, then unpacks it. The command checks each input file against the result before moving the package to `target/msix/TARGET/Viareto-Development-ARCH.msix`, where `ARCH` is `x64` or `arm64`. It keeps the work directory on failure. Only the files under `target/package` go to the package artifacts in CI.

The [manifest](../release/windows/AppxManifest.xml) uses a separate [test identity](decisions/windows-packages.md#msix-for-development). Building runs no installer and changes no registration.

The Windows 11 ARM64 job runs [the share test](../xtask/src/check-msix.ps1) after checking the MSI and archive. It installs the [unsigned development package](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package) on the disposable runner, checks the registered formats and uses the Windows share dialog. The test sender offers a single web link and then two links as text. Only a rule for the share channel leads to the local test browser. The job checks the three addresses and their order, then removes the package. The script refuses to run on a developer's machine.

For the manual trial in [#179](https://github.com/stokaro/viareto/issues/179), use a separate Windows 11 test account on a disposable machine. Build for its architecture. Check that the account has no existing Viareto installation or settings. Install only the development MSIX with `Add-AppxPackage -Path <path-to-the-msix> -AllowUnsigned` in an elevated PowerShell session. Confirm the name and version with `Get-AppxPackage -Name Viareto.Development`.

1. With Viareto closed, share a page from a browser. Choose “Viareto (development)” and check that the picker shows the right address. Open it once.
2. Keep Viareto running. In Settings, add a rule for the share channel and choose a different browser. Share from another app. Try text with two addresses on separate lines. Each address should reach that browser once, in order. Check the [channel in the log](share-menu.md#windows-11) and compare with opening the same addresses normally.
3. Share text with a valid address followed by a file path. Check for an error and no browser launches. Record the Windows build, package identity, both sender versions and the results.
4. Quit Viareto and remove that package with `Get-AppxPackage -Name Viareto.Development | Remove-AppxPackage`. Confirm that the entry is gone. Check the MSI and portable archive separately. Neither should add the share target.

Repeat the trial with the final store identity before marking the feature available in the ledger.

## Command-line contract

- Every command has `--json`. The document is one JSON object with `schema_version`. Adding a field keeps the version; removing a field or changing its meaning raises it. The exports are JSON files with a version of their own.
- Results go to standard output, diagnostics to standard error.
- The CLI uses no toolkit and no display server. `cargo xtask layers` enforces it.
- Every command explains itself with `--help`. The help, the parser and the completions for shells use one table in `apps/viareto-cli/src/main.rs`.
- A command that only shows something changes no file.
- A command that changes the settings tells the running application, which uses and shows them at once.
- The picker is a window of the application. A command that needs it says so when the application does not run.

| Exit status | Meaning |
| --- | --- |
| 0 | The command did what it says |
| 1 | It could not, or only in part. The output has the part that was done |
| 2 | A browser, a profile or an app that was named is not there. Nothing was opened or changed |
| 64 | The program does not understand the command line |

| Command | Prints | `--json` |
| --- | --- | --- |
| `open LINK...` | Where each link opened | `opened` with `link` as it was given, `opened` as the browser got it, `target` and `name`; `closed`, the links that a rule [kept from opening](rules.md#links-that-do-not-open), each with `link` and `deed`, which is `dropped` or `copied`; `asked`, the links that wait in the picker; `not_opened`, those that should have opened; `messages` |
| `start` | What was started | `started`, the identity of the browser or app, and `name` |
| `route LINK...` | Where each link would go, what changed it and why | `decisions`, one per link in the order given, and `events` |
| `clean LINK...` | The cleaned links, one per line | `links` with `link`, `cleaned` and `removed` |
| `expand LINK...` | Where shortened links lead, one per line | `links` with `link`, `expanded`, `steps` and `error` |
| `browsers` | Name and identity of the installed browsers and their profiles | `choices`, the list of the settings in its order, with `name`, `target` and `shown`; `browsers` with `id`, `name`, `family`, `capabilities`, `path`, `is_browser`, `entry` and `profiles`, each with `id`, `name` and an optional `picture`. A container of Firefox is in the list behind its profile, and has `container` with its `number`, `name`, `color` and `icon`. `profiles_unknown` is there when the list could not be read: `not-permitted` or `unreadable`, and for the [menu of Safari](interface.md#profiles-of-safari) `menu-unused`, `menu-not-permitted` or `menu-not-seen`. macOS gives that permission to the terminal, so the answer can differ from that of the application. `entry` is `null` for a browser that Viareto does not know. Otherwise it has the `key` of the entry, `from` (`viareto`, or `user` for the [file of the user](settings.md#browsers-of-your-own)), and `verified`, which is `false` when nobody has checked the entry on this system and it is off |
| `primary`, `alternative`, and both with `set` | The browser, after the change. `--running` and `--last-used` choose [one of several](rules.md#one-of-several-browsers); the application has the rows for their lists | `target` as in the settings, `name`, and `problem` when it cannot be used. `alternative` has the `key` too. During a focus `primary` has `focus` with the browser from `before`, and with `--for` it has `until`, in milliseconds since 1970. With [modes](modes.md) both have `mode`, as `mode` prints it |
| `primary reset` | The primary browser, after a browser for a while has ended | As `primary` |
| `focus begin`, `focus end` | The primary browser, after the change. `begin` takes the options of `primary set` but `--for`, and `--mode`. `end` brings the browser and the mode from before back | As `primary` |
| `mode`, and `mode set MODE`, `mode next`, `mode reset` | The [mode](modes.md) in force, after the change. `reset` follows the schedule again | `mode` with `id`, `name`, `because` (`nothing`, `chosen`, `schedule` or `focus`), and `until` in milliseconds since 1970, or `null` |
| `mode list` | The modes in their order | `modes`, each with `id`, `name`, `in_force`, `primary`, `alternative` and `schedule` |
| `default-browser` | The app that opens web links | `is_viareto`, `http` and `https` say whether Viareto has the links, `holders` has the identity of the app for each of the two, `current` the one for https, and `name` its name. While it is Viareto, `before` has the identity of the default browser from before |
| `default-browser set` | What is left to do. On macOS it fails, because the system asks only in the name of the application | `next`: `done`, `consent`, `settings` or `command`, and the `command` |
| `default-browser remove` | That it was done. On Linux the browser from before is the default one again, or the primary browser when that is gone. On Windows the user chooses another one at the next link. On macOS it fails and names the button in the settings of Viareto | `registered`, and `before` with the identity of the browser from before for `http` and `https` |
| `rules list` | The rules in their order | `rules` as in the settings |
| `rules test LINK` | The rule that matches, and why each one before it does not. `--source`, `--keys`, `--channel`, `--window-title` and `--mode` say what is known about the click | `matched`, `tested`, `rules` |
| `rules check` | The rules that are switched on and [do not do what they should](rules.md#rules-that-do-not-do-what-they-should). The exit status is 1 when no link can match a rule | `checked`, the number of rules, and `findings`, each with `rule`, `number`, `name`, `check` and `text`. `matcher` has the `index` and the `value`, and `in_exceptions` when it is one of the exceptions, `other` the rule that comes first, and `fix` an `id`: `use-text` with `text`, or `move-above` with `rule`. `destinations_unknown` is there when the browsers could not be listed |
| `rules export` | A [rules file](rules.md#rules-in-a-file) | The same. With `--to`, `file` |
| `rules import FILE` | How many rules were added | `added`, `there_already`, `refused` with `name` and `why`, `added_modes` with the names, `automations_to_confirm`, the rules that wait until the user has allowed an automation or launch arguments, `of_another_version`, `platform` |
| `import [FILE...]` | What came from [another link router](import.md). `--from` names it: `finicky`, `browsers` or `browser-picker`. With `--dry-run` nothing changes | `from`, `platform`, `dry_run`, `added`, `there_already`, `rules`, each with the `rule` as in the settings and `notes`; `refused` with `name` and `why`; `remarks` about the whole file; `primary` with `target`, `name` and `taken`, or `null`; `list`, the browsers in the order of the other router |
| `settings export` | A [settings file](settings.md#moving-settings) | The same. With `--to`, `file` |
| `settings import FILE` | What came with the file | `rules`, `automations_to_confirm` as above, with the browsers that have launch arguments, `platform` |
| `settings folder [FOLDER]` | The [folder for several computers](settings.md#several-computers), after the change. A folder with settings needs `--take` or `--add`. If the file arrives or disappears before setup, the command fails without joining the folder. Run it again to make a fresh choice. `--off` ends it | `folder` or `null`, `problem` when it cannot be used, and `kept`, the copy of the settings from before |
| `settings reset` | What was deleted | `deleted` |
| `policies` | What [an organization](managed-settings.md) has set. `--template` prints a file for administrators | `organization`, `rules`, `settings` and `recommended` with the options by their paths, `forbidden` with the names of the policies that say no, `unknown` with what this version does not know. Each is `null` when nobody manages the computer, and `rules` is empty |
| `context FILE` | What an [automation](automation.md) got to know about a link. `-` reads it from the standard input | The fields of the file |
| `completions SHELL` | A script for bash, zsh, fish or PowerShell | `shell` and `script` |
| `features` | See below | `features` and `beyond` |
| `report` | A [report about the computer](privacy.md#the-report) for an issue. `--to` writes it to a file | `product`, `version`, `system`, `default_browser` (`viareto`, `another-app` or `unknown`), `starts_at_login`, `browsers` with `key`, `id` and the number of `profiles`, `other_browsers`, `options` by their paths, `counts`, `checks` and the last `crash` |
| `doctor [--test-link]` | See below | `platform`, the totals in `features`, and `checks` |

`open` sends links the way of a click, on the channel `command-line`, and writes the history. `--app`, `--profile`, `--private` and `--prompt` take the place of the rules, like the parameters of the [`viareto:` scheme](url-scheme.md). A link that opens in another place than the one that was named is a failure, although it is open. A link that a rule keeps closed is a success. When a rule wants the picker and the application does not run, the link opens in the primary browser with a message.

`features` prints the [feature ledger](parity.md). Its JSON has the records of the reference in `features`, each with the behavior of the `reference`, and what Viareto does [beyond it](parity.md#beyond-the-reference) in `beyond`, with a `behavior`.

`doctor` looks at what a link needs on its way, with the same [checks](architecture.md#the-checks) as the page Diagnostics of the settings. The problems come first, each with what to do about it, then the other checks and how many features of the reference are built, planned and not available on the platform. It changes nothing and opens nothing. The exit status is 1 when a check failed. `--test-link` also sends a link through the system and waits until it comes back.

Each entry of `checks` has these fields:

| Field | Value |
| --- | --- |
| `id` | The name of the check, which stays the same between versions |
| `name` | Its name for people |
| `result` | `passed`, `failed`, `not-applicable` or `unknown` |
| `text` | What was found. It can have the names of browsers and paths |
| `fix` | `null`, or `id`, `advice` and the `command` that does it, which is `null` when there is none |

## The feature ledger

`crates/core/src/catalog.rs` has one record per behavior of the reference application: what it does, how each platform provides it, and the issue that owns the work. What Viareto does and the reference does not has records of the same kind in the list `BEYOND`, which does not count for parity. `docs/parity.md` is generated from the records, and `cargo xtask check` fails when the page is stale.

Change a record in the same PR that changes the behavior:

- `Planned` becomes `Implemented` on a platform when the feature works there and the PR has the evidence.
- `Unavailable` needs a reason. Name the missing platform facility or the [edition](decisions/editions.md) that would be needed. For example, a free Linux version has no paid edition to try.
- A new behavior found in the reference application gets a record, an owning issue and an entry in [reference/velja.md](reference/velja.md).

## Primary target matrix

| Platform | Targets | CI runner |
| --- | --- | --- |
| Linux | `x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu` | `ubuntu-24.04`, `ubuntu-24.04-arm` |
| Windows | `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc` | `windows-2025`, `windows-11-arm` |
| macOS | `x86_64-apple-darwin`, `aarch64-apple-darwin` | `macos-15` (the Intel target is built on Apple silicon and tested under Rosetta 2) |

`release/targets.json` is the source of this matrix. CI runs `cargo xtask check --target` on a native runner for each target. A green job is the evidence for one commit; a target triple alone proves nothing.

## Verification

Unit and integration tests cover the core and the CLI. They cannot prove behavior that belongs to the operating system: being listed as a browser, receiving a link, the picker's focus, the tray icon, the source app of a click. A story that touches those names the manual or scripted check on the real system in its acceptance criteria, and the PR records the system, its version and the result.

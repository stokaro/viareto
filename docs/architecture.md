# Architecture

## Current scope

The core has the whole link pipeline. The system crate finds browsers, starts them, reads the held keys and the state of the session, stores the files and asks a shortener for its target, on all three platforms. The CLI shows decisions, and on Linux and Windows it can register the desktop program as a browser. The desktop program runs as an application: it receives links, has a menu in the menu bar, the notification area or the tray, asks with the picker, and has a settings window with an editor for the rules. This page describes the design the [implementation epic](https://github.com/stokaro/viareto/issues/1) builds.

## What Viareto is

Viareto registers as the system default browser. The operating system then hands it every link a user clicks outside a browser. For each link Viareto decides where it goes: a browser, a profile of a browser, a private window, a desktop app, or a picker that asks. The decision comes from the user's rules, from built-in rules for common web apps, and from the keys held during the click.

The functional target is Velja for macOS. The [reference inventory](reference/velja.md) records its behavior and the [feature ledger](parity.md) tracks each behavior on each platform.

## Workspace

| Location | Package | License | Responsibility |
| --- | --- | --- | --- |
| `crates/core` | `viareto-core` | MIT | The link pipeline, rules, catalogs, settings, history, the event log and the feature ledger. No toolkit, no system calls |
| `crates/system` | `viareto-system` | MIT | System calls that need no window: installed browsers and profiles, starting a browser, default-browser registration, the source app of a click, the clipboard, settings storage |
| `crates/script` | `viareto-script` | MIT | Runs the users' scripts: the engine and what a script sees. No files, no network |
| `crates/ui-model` | `viareto-ui-model` | MIT | Every window and menu as data, and what the user did as events. No dependencies |
| `crates/platform-macos` | `viareto-platform-macos` | PolyForm Strict | The AppKit shell: menu bar item, picker panel, settings window, alerts, and the entry of links from Launch Services. It also has the program of the extension for the share menu, the code in Swift of the one for [Shortcuts](shortcuts.md), and in `store` [the adapter for the App Store](decisions/store-purchases.md#what-is-built) |
| `crates/platform-windows` | `viareto-platform-windows` | PolyForm Strict | The Windows shell: notification area icon, picker window, settings window, task dialogs |
| `crates/platform-linux` | `viareto-platform-linux` | MIT | The GTK 4 and libadwaita shell: status notifier item, picker, settings window, dialogs, D-Bus and portals. `vendor` has [gtk4-layer-shell](decisions/layer-shell.md) |
| `crates/platform-kde` | `viareto-platform-kde` | MIT | Qt Quick and Kirigami for Plasma. The Plasma package uses this shell alone |
| `apps/viareto` | `viareto` | MIT | The desktop program: starts the platform's shell and connects it to the core |
| `apps/viareto-launcher` | `viareto-launcher` | MIT | The public command on Linux. Starts an installed shell without loading a toolkit |
| `apps/viareto-cli` | `viareto-cli` | MIT | The command-line program over the same core, without a display server |
| `xtask` | `xtask` | MIT | Checks, builds and tests |

`extensions/browser` is no crate. It is the [browser extension](browser-extension.md), under MIT, and talks to the application with `viareto:` links and through a program that the browser starts. The application bundle for macOS has the same files as an extension for Safari.

```mermaid
flowchart TD
    A["apps/viareto"] --> S["Platform shell"]
    A --> C["viareto-core"]
    A --> Y["viareto-system"]
    A --> J["viareto-script"]
    S --> M["viareto-ui-model"]
    A --> M
    D["apps/viareto-launcher"] --> C
    D --> Y
    L["apps/viareto-cli"] --> C
    L --> Y
    L --> J
    Y --> C
    J --> C
    X["xtask layers"] -.-> A
    X -.-> L
    X -.-> D
```

[research](../research/README.md) has prototypes outside the workspace. `tools/windows-bindings` is outside as well: it [writes the bindings to WinUI](decisions/ui-toolkit.md#winui-3-from-rust), and only somebody who changes the Windows shell needs it.

`cargo xtask layers` enforces the arrows. The core depends on no workspace crate. A shell depends on `viareto-ui-model` only. Neither the CLI nor the Linux launcher reaches a toolkit through any dependency.

## One click, start to end

```mermaid
sequenceDiagram
    participant OS as Operating system
    participant E as Entry (shell or launcher)
    participant P as Core pipeline
    participant R as Rules
    participant T as Target (system crate)
    OS->>E: link, with what the system says about its origin
    E->>P: request: link, source app, held keys, channel
    P->>P: unwrap known redirect wrappers
    P->>P: expand a shortened link (network, optional)
    P->>P: remove tracking parameters
    P->>P: global transformation script
    P->>R: match rules, in order
    R-->>P: target and options, or none
    P->>P: rule's transformation script
    P->>P: upgrade to HTTPS, if no rule matched
    P->>T: open in browser, profile, private window or app
    T-->>P: started, or failed
    P->>T: on failure: default browser
```

The stages and their order are the reference application's. A stage reports an event to the log when it changed the link or failed, so a user can see why a link went where it went. Two rules hold for the whole pipeline:

- **A link always opens.** A failing stage is skipped with an event, and a failing target falls back to the default browser. A slow stage has a deadline. The one exception is a rule in which the user chose ["Do not open" or "Copy the link"](rules.md#links-that-do-not-open). Nothing else can have these destinations: from the primary browser, a mode or a command they count as a destination that cannot be used.
- **A link opens once.** A request has an identity from entry to target, and Viareto never routes a link to itself.

A request carries what the system knows about the click: the app it came from, the modifier keys held, and the channel (a click, a hand-over from another device, a share, the clipboard command, the extension, the URL scheme, the CLI). Rules can test all of them, and the title of the window of the source app. The title is no part of the request: the core asks for it when a rule needs it. [url-scheme.md](url-scheme.md) describes the links with which other programs give commands.

## Entry on each platform

How a link arrives differs by system, and the design follows it.

- **macOS.** Viareto runs as a menu bar application. Launch Services sends each link to the running application as an Apple event, with the sender's process. A link from AirDrop comes the same way, and its sender is the sharing service of the system. A page from Handoff is a user activity, and a service of the Services menu is a call with a pasteboard. The extension for the [share menu](share-menu.md) is a program of its own and sends a `viareto:` command. All of them reach the same process, and macOS starts it when it does not run.
- **Windows.** Windows starts the registered program with the link on its command line for every click. The development MSIX also receives [share activations](share-menu.md#windows-11) through Windows Runtime. The shell reads the shared data before starting WinUI. The application validates the web links and passes one batch to the normal click path with the share channel.
- **Linux.** GNOME calls Viareto over the session bus, and the bus starts it when it does not run. Everything else starts the command of the desktop entry with the link. The list of apps starts the same entry without a link, which counts as a start by the user. The [share menu](share-menu.md) of KDE Plasma starts the program with `--kde-share`. KDE ends that program together with the app that shares, so it never becomes the application. It starts one and hands the links over.

On Windows and Linux the started program forwards the link to the application that runs already, and exits. Without one it becomes the application itself and stays, because a rule may want to ask, and that takes a window. Where it can show no window, it does the work and exits: on Linux without a display, on Windows without a desktop that somebody sees or without the files of WinUI beside the program. It looks for them before it takes the link.

On every platform `viareto-cli` uses the same channel: for links that need the picker, and to say that it changed the settings. A start by the user is a message too, and the running application opens the settings for it. A resident program without windows refuses links for the picker and starts by the user, and they stay with the sender.

In the standard Mac build the extension for [Shortcuts and Focus](shortcuts.md) uses the channel too. It may not read the settings or start a browser with a profile, so it sends a command of `viareto-cli`. The application runs the command and answers with the output.

A browser starts `viareto-cli` when the [extension](browser-extension.md#links-that-are-clicked-on-a-page) holds a link. The question goes through the channel as well, and the way back stays open until the page has its answer. In the core a page that waits is a `Held`. It travels with the decision, and when the last copy goes, the page keeps what it has. So no way of a link can forget the answer.

The program that the system starts gets `--open-link` and the link; nothing after that switch is read as an option. It hands the click to the resident application with the held keys and the activation token. A link must not open twice and must not get lost, so the hand-over has three steps, and only the last one moves the click:

```mermaid
sequenceDiagram
    participant S as Started program
    participant R as Resident application
    S->>R: the click
    R->>S: ready
    S->>R: yours
    Note over R: opens the links
```

A program that gets no answer within half a second opens the links itself and says so on standard error. The resident application forgets a click that it was never given. When it ends, it refuses new clicks first, so that they stay with their senders, and then waits a tenth of a second for those that it has accepted and opens them. A lock on a file decides who is the resident application, because a socket file stays behind after a crash.

The channel is a Unix domain socket on every platform. Windows has had them since Windows 10 version 1803, and a socket in a folder of the user needs no check of who made it, while any user can create a named pipe with a name that is known. The folder is `XDG_RUNTIME_DIR/viareto` on Linux, `%LOCALAPPDATA%\Viareto\run` on Windows and `run` below the settings on macOS.

The application with the menu is the resident one. The entry for the start at login has `viareto --resident`, which opens no window. Where no window can be shown, this command stays without an interface: a link for the picker opens in the primary browser, with a message on standard error.

### The session bus on Linux

The running application has the name `com.stokaro.viareto` on the session bus and offers `org.freedesktop.Application`. A call has the link and the activation token, so no program starts for a click. An action is refused, because the desktop entry has none.

```mermaid
flowchart LR
    D[desktop] -->|call| B{does somebody<br/>have the name?}
    B -->|yes| A[application]
    B -->|no, the bus starts<br/>viareto --dbus-service| C{is there a display and<br/>no other application?}
    C -->|yes| A
    C -->|no| S[stands in]
    S -->|hand-over| A
    S -->|nobody takes it| O[opens the link itself]
```

A desktop does not use the command of an entry with `DBusActivatable=true`, not even when the call fails. So the entry says it only when the bus has confirmed that it knows the service and the display. GNOME and KDE Plasma always tell the bus where the display is. Elsewhere Viareto lets the bus start a small program that writes down what the bus knows, and compares it with the display of the session.

The user can log in to another desktop later, whose bus knows less. A program that the bus started without a display looks for the sockets of the user's compositors and X servers. If there is exactly one display, the program starts again in the same process with the variables for it, because the browser needs them too. With several it does not guess.

A program that the bus started always takes the name: where it cannot become the application, it stands in for it, passes the links on like a program that was started with a link, and ends after ten seconds without a call.

The application has a connection of its own for this. The application object of GTK offers an interface with the same name on the shared connection, and would refuse every link.

Qt can stop a process before it knows whether the desktop can draw a window. The Plasma build first starts a child with a single internal argument, without a link or activation token. It tries the display, the QML and an idle call on the GLib context. The child takes no bus name or resident lock. If the check fails or takes over eight seconds, the parent can still open the link without windows or answer the bus as a stand-in. Losing the bus after taking the name starts a normal shutdown, so the application can finish pending clicks.

### The right to come to the front

A Linux desktop keeps a window behind the others when nobody asked for it. A program that the user just clicked in gets a token and can pass it on, and the window or the browser that gets it comes to the front.

```mermaid
flowchart LR
    P[program with the link] -->|token| V[Viareto]
    M[menu in the panel] -->|token| V
    V -->|token| W[window of Viareto]
    V -->|token| B[browser]
    W -->|click or key<br/>makes a new one| V
```

A signal of the shell can carry a token, and so can a message of a click. The application gives it to the first thing that comes to the front because of that signal: a frame that opens a window, or a job that starts a program. An answer of a job brings the token of its question back. The application does not look into a token. A desktop makes one only for a program whose entry says `StartupNotify=true`. On macOS the system does this by itself, and there are none.

### The sandboxed Mac application

The [development variant](development.md#try-the-macos-sandbox) builds the application and its helper in one Cargo invocation. The system crate selects the sandbox restrictions at compile time. The catalog removes browser options requiring launch arguments. A profile of Chrome, Chromium or Brave stays, because [a file can name it](decisions/mac-browser-profiles.md). Everything else that needs arguments goes through [a script of the user](decisions/mac-browser-profiles.md#the-script), and is missing without it. The launcher checks again before delivery, because a saved destination can predate the current capabilities. The catalog opens the browser folders that the user has chosen and keeps them open until the program ends, because a window reads the pictures of the profiles later. The automation port distinguishes an edition that cannot run shortcuts from a temporary failure to list them. Only the former removes the choice for new rules.

The sandboxed program can still receive commands from Shortcuts or Focus. It hosts the [App Intents](shortcuts.md#how-it-works) in the desktop executable. The Swift code uses the private socket of the container and waits for the resident to start. The command crosses the same boundary as in the standard build. Only the resident starts the helper, and only the helper runs the requested CLI operation. Neither process needs a sandbox exception or a shared app group.

The desktop carries a [selected path](../crates/ui-model/src/dialog.rs) with the event and the worker request. It can hold an opaque resource for the lifetime of that choice. On a sandboxed Mac the [file panel](../crates/platform-macos/src/native/files.rs) retains the URL AppKit supplied. The last copy releases its temporary access. This includes a rejected event, a failed operation or a decision against using the folder. The core receives a borrowed path. The system crate handles any separate bookmark for future access. The UI model imports no toolkit.

### The running application

```mermaid
flowchart LR
    S[shell<br/>main thread] -->|signals| A[application<br/>its own thread]
    A -->|frames| S
    A -->|jobs| J[one thread per job]
    J -->|one answer each| A
    R[hand-over] -->|clicks| A
    A -->|options| C[copied links<br/>while an option is on]
```

`apps/viareto/src/app` holds the state: the settings, the open surfaces and the questions that wait for the user. It takes one message after the other and returns what has to happen. It never waits. Routing a link, starting a browser and listing the browsers are jobs with a thread of their own, so a slow short link holds up neither the menu nor the next link. The tests run the same code with a system in memory and without threads.

What the user copies has a thread as well, while an [option](interface.md#the-clipboard) needs it. Windows and Linux tell it about each change, so it sleeps until then. macOS has no message for this, and there the thread asks every 0.4 seconds, without reading the content.

A third thread waits for a change of the default browser. The application then looks who has the links, two seconds after the last change, because a system changes http and https one after the other. `viareto_core::role` compares that with what `memory.json` has from the last time, and so a change while Viareto did not run is found at the start. When the user gives the links away with Viareto itself or with `viareto-cli`, the memory says so first, and it is no loss.

Another thread hears which window comes to the front, for the [browser that was used last](rules.md#one-of-several-browsers). It is in `viareto-system` and sleeps between the messages. On macOS these messages go to a program with a toolkit, so the shell passes them on. The owners of the last 64 windows are in memory and nowhere else. Under KWin a script of Viareto sends the messages. It is loaded again when KWin starts again, and goes away when Viareto ends.

On Wayland the desktop [assigns the shortcuts](interface.md#the-shortcuts). A thread waits for its messages, and each question to it has a thread too, because the user may take minutes for the dialog.

The application counts the jobs, and it ends only when each has answered. When the user quits, the links that wait for an answer are [written down](settings.md#the-waiting-links), and the picker asks about them at the next start. Only when that fails do they open in the primary browser.

The resident application owns the tray icon, the picker and the settings window. Forwarding, single-instance behavior and what happens when the resident application is not running are part of the entry contract, not of a shell.

## Ports

The core asks the operating system through traits it defines, and `viareto-system` implements them per platform:

| Port | Purpose |
| --- | --- |
| Browser catalog | Installed browsers, their channels, their profiles with names and pictures, and what each supports (profiles, private window, new window, background). Any other app by its identity or by the file the user chose, and whether it was made from a web page. The apps that take links with a scheme of their own. The permission page for browser profiles or Slack workspaces, opened only at the user's request |
| Launcher | Start a target with links and options; report a failure and how many links were open before it |
| Automations | Report a permanent restriction of the edition, run a shortcut or a program as a rule's destination, stop it at its deadline and list the shortcuts |
| Default-browser registration | Which app gets http links and which one https links, how to become it, and how to give both back to the browsers from before |
| Changes of the default browser | Wait until the system may have another default browser. Windows reports a change of its registry and Linux one of the lists of default apps; macOS has no message for this, and Viareto asks every five seconds there |
| Login item | Whether the system starts Viareto at login, how to change it, and whether the user switched it off in the system's own list |
| Source app | The app a link came from, when the system can tell |
| Window titles | The title of the window of the source app, whether the system tells it, and the question for the permission |
| Keys | The modifier keys held at the click |
| Session | Whether the screen is locked, which apps have a window, which apps were in front, the last one first, and whether a focus session of Windows is on |
| Clipboard | Read and replace the text on the clipboard |
| Copies | See what the user copies and change it, with its other formats kept |
| Desktop keys | Ask a desktop that assigns the keys itself for shortcuts that work in every app, and hear of each press. Only Wayland needs it; elsewhere the shell takes the keys from the system |
| Network | Follow a redirect of a shortened link, with a deadline |
| Script engine | Run a transformation script with a deadline. `viareto-script` implements it on every platform; [scripts.md](scripts.md) says what a script gets |
| Surroundings | Whether the running application takes links, and whether the desktop lets it place the picker at the pointer |
| Trials | Announce a test link, notice its arrival in another process and wait for that |
| Clock | The time for deadlines |
| Numbers | The regional grouping of a whole number in a desktop message. An unavailable format leaves the digits together. |
| Calendar | The time of day and the name of a day, written the way of the user, for the history and the log. |
| Zone | How far the clocks of the user are ahead of UTC at a given second, for the schedules of the [modes](modes.md). The core has no data about time zones |
| Files | Read and write a file that the user chose in a panel, with a limit for its size |
| Store | Read and write settings, rules, history, with a versioned schema. [settings.md](settings.md) has the format. It also reads what [an organization](managed-settings.md) has set, from the place that the system has for policies |
| Folders, FolderAccess | Read, create or replace the file in the folder for [several computers](settings.md#several-computers). Creation must leave an existing file alone. Keep a local grant where required. Reopen it for a read or exchange and release it afterwards. Only a worker thread and the CLI use this port, because a folder can be slow |

[rules.md](rules.md) has the order of a decision, the matchers and the fallback, and [modes.md](modes.md) says which mode and which browsers are in force.

A port returns "not available on this system" as a value, not as an error, and the ledger says the same. The CLI uses the ports directly; the desktop application uses them through the core.

## The checks

`viareto_core::checks` looks at everything that a link needs on its way, for the page Diagnostics of the settings and for `viareto-cli doctor`. It uses the ports and nothing else, so it asks the system the same questions as a click. A port with a new way to fail needs a check: the test `every_port_has_a_check_or_a_reason` reads the names of the ports and wants each of them in the table `PORTS`, with its checks or with the reason why there is none. Notifications have no check, because only the application can ask for them: the row of the setting that needs them says when the system shows none.

A finding has one of four verdicts: passed, failed, not applicable on this platform, and unknown when the system gave no answer. Only a failed one counts as a problem. The checks change nothing and open nothing. One of them connects to the running application the way a click does and stops before the step that hands the link over.

One check is there only when the user has a [file with browsers](settings.md#browsers-of-your-own), and says what it changes. Another one is there only while the settings are in [a folder for several computers](settings.md#several-computers), and says whether it could be used the last time. A third one is there only on a computer that [an organization](managed-settings.md) manages.

The test link is `https://viareto.invalid/test/` with a random number. [RFC 6761](https://www.rfc-editor.org/rfc/rfc6761#section-6.4) keeps `.invalid` for names that never exist, so the link leads nowhere if a browser gets it all the same. The sender puts a file with the number into the folder of the hand-over, opens the link through the system and waits up to ten seconds. A link that takes longer still opens nowhere, because the file stays until the next test or the end of the application. The process that receives a click takes a link with an announced number out of it before the rules, writes the source app into the file and opens nothing. A link of this kind that nobody announced is an ordinary link.

## Native presentation boundary

In the [Linux packages](decisions/linux-packages.md) a [launcher](../apps/viareto-launcher) occupies the public path `viareto`. It asks [the system layer](../crates/system/src/linux/shell.rs) to choose between two programs in the same directory. It does this before reading settings, taking the session bus name or handling any links. The launcher replaces itself in the calling process. Only a failure to start the first program allows an attempt with the second. Once a program starts, it owns all the arguments, including any links. The launcher never sees its exit status.

The two programs use the public path for desktop registration, session bus activation, starting at login, browser integration and the share action. This lets the next login choose again. A restart to use a display and the Qt display check stay with the running build. A development build can still run by itself.

The [Plasma shell](../crates/platform-kde) runs the same desktop application as GTK. A [build feature](development.md#trying-the-plasma-windows) selects it. CXX-Qt links the QML in the executable. Rust sends the visible part of a frame as data. The window sends back a control key and the number it received with the frame. The shell looks up the original serial by that number. Closing a window or showing a new frame invalidates its number. The application still checks each event with `Screen::check`.

Each Linux shell compiles the [session bus](../shared/linux/bus.rs), [notices](../shared/linux/notices.rs), [dates and times](../shared/linux/calendar.rs), [X11 shortcuts](../shared/linux/shortcuts.rs), [panel adapter](../shared/linux/panel.rs) and [symbolic icons](../shared/linux/signs.rs) as private modules. GIO delivers calls to the GLib main context on the GUI thread. The adapter sends a StatusNotifierItem to the desktop over D-Bus. The toolkit supplies icon pixels on its own thread. The adapter posts menu commands and activation tokens back to the main loop. Each shell supplies its own menu for a shortcut or a missing panel. The shortcut listener opens its own X connection only when the toolkit is running on X11. A recording field suspends the listener until the user releases the keys or leaves the field. Neither shell links the other toolkit.

The application can receive a link before the QML controller exists. The Qt shell queues commands until it has the GUI thread, posts them in order before announcing startup and ignores callbacks after shutdown. The shell and the system port use the same [Wayland protocol check](../shared/linux/layers.rs). The shell loads [LayerShellQt](decisions/layer-shell.md#the-plasma-build) for just the picker and pointer covers.

For the picker the shell keeps the description until the next frame. It asks the UI model where the next key moves the focus and which entry Return marks. If the user has typed ahead of the application, the window holds the choice until the current frame describes that text. A Qt image provider turns the QR squares from the model into a local image.

For History and the log, a Qt item model supplies the table and the column headers. A selection change leaves the cells in place. The model appends rows if the previous rows are still there in the same order. A table menu keeps its original ticket unless the new frame still selects the same record with the same cells and commands.

The Plasma shell keeps a copy of the form for settings search until the next frame. It looks up installed applications and their icons through GIO. This uses the desktop entries for the current session without linking GTK. The QML engine can load local files and its own resources. It cannot ask a server for a picture. Both Linux shells use the [same table of physical keys](../crates/ui-model/src/linux_keys.rs). The model knows the numbers and names, and the toolkits handle key events.

Viareto has no interface of its own design. Its surfaces are a menu, a picker, a settings window, two editors, two lists, a window for the waiting links and a welcome window, and every one is drawn with the platform's controls. [The UI decision](decisions/ui-toolkit.md) has the comparison that led here.

The application describes a surface as data from `viareto-ui-model`: pages, rows, labeled controls, tables, menu items, the picker's entries. A shell draws it with AppKit, Windows controls, GTK and libadwaita, or Qt and Kirigami, and reports what the user did as an event. The application applies the event and answers with a new description. A window keeps no application state of its own. The same application answers all four shells. [interface.md](interface.md) has the contract.

What the platform draws, Viareto does not: menus, alerts, file panels, tables, switches, text fields, the settings window's navigation, the tray or menu bar item. The picker is the one surface without a ready-made control; each shell composes it from native parts (a panel with image buttons on macOS, and so on) and records the composition.

## Unsafe code

The workspace forbids unsafe code. The three shells and `viareto-system` call Objective-C, Win32 and C libraries. Each keeps those calls in one private module per platform with a written safety contract, permits unsafe code only there, and denies it in the rest of the crate.

## Privacy

Links, rules and history stay on the machine. Rules and settings leave it only when the user puts them into [a folder](settings.md#several-computers) that a tool of the user keeps in step with other computers, and Viareto itself sends them nowhere then either. Viareto makes one kind of network request on its own: following the redirect of a shortened link, which the user can turn off. It has no telemetry and [no crash service](decisions/crash-reports.md): a crash leaves a note on the computer. [The page about privacy](privacy.md) says it for users. A script the user writes runs in an embedded engine without network or file access.

Viareto reads the clipboard when the user opens the copied link, and after each copy while an option for copied links is on. It keeps nothing of what it reads there. The option for music links makes links to song.link, a site of another company, and sends that site nothing; whoever opens such a link visits it.

## Decisions

| Topic | Record |
| --- | --- |
| Licenses by component | [decisions/licensing.md](decisions/licensing.md) |
| Native UI per platform | [decisions/ui-toolkit.md](decisions/ui-toolkit.md) |
| Engine for the users' scripts | [decisions/script-engine.md](decisions/script-engine.md) |
| The picker on Wayland | [decisions/layer-shell.md](decisions/layer-shell.md) |
| Links that are clicked inside a browser | [decisions/in-browser-links.md](decisions/in-browser-links.md) |
| Links into the containers of Firefox | [decisions/firefox-containers.md](decisions/firefox-containers.md) |
| Mail links and other files | [decisions/scope-beyond-web-links.md](decisions/scope-beyond-web-links.md) |
| Safari's profiles and private windows | [decisions/safari-profiles.md](decisions/safari-profiles.md) |
| Browser profiles in the sandboxed Mac application | [decisions/mac-browser-profiles.md](decisions/mac-browser-profiles.md) |
| The texts of the interface | [decisions/translation.md](decisions/translation.md) |
| Settings for several computers | [decisions/shared-settings.md](decisions/shared-settings.md) |
| Crash reports | [decisions/crash-reports.md](decisions/crash-reports.md) |
| Packages for Linux | [decisions/linux-packages.md](decisions/linux-packages.md) |
| Packages for Windows | [decisions/windows-packages.md](decisions/windows-packages.md) |

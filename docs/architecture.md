# Architecture

## Current scope

The workspace has its crates, their boundaries, the feature ledger and the checks that keep them. The core has the whole link pipeline except the script engine and the built-in app rules. Nothing connects it to a system yet, so no link is routed. This page describes the design the [implementation epic](https://github.com/stokaro/viareto/issues/1) builds, and marks what exists.

## What Viareto is

Viareto registers as the system default browser. The operating system then hands it every link a user clicks outside a browser. For each link Viareto decides where it goes: a browser, a profile of a browser, a private window, a desktop app, or a picker that asks. The decision comes from the user's rules, from built-in rules for common web apps, and from the keys held during the click.

The functional target is Velja for macOS. The [reference inventory](reference/velja.md) records its behavior and the [feature ledger](parity.md) tracks each behavior on each platform.

## Workspace

| Location | Package | License | Responsibility |
| --- | --- | --- | --- |
| `crates/core` | `viareto-core` | MIT | The link pipeline, rules, catalogs, settings, history, the event log and the feature ledger. No toolkit, no system calls |
| `crates/system` | `viareto-system` | MIT | System calls that need no window: installed browsers and profiles, starting a browser, default-browser registration, the source app of a click, the clipboard, settings storage |
| `crates/ui-model` | `viareto-ui-model` | MIT | Every window and menu as data, and what the user did as events. No dependencies |
| `crates/platform-macos` | `viareto-platform-macos` | PolyForm Strict | The AppKit shell: menu bar item, picker panel, settings window, alerts, and the entry of links from Launch Services |
| `crates/platform-windows` | `viareto-platform-windows` | PolyForm Strict | The Windows shell: notification area icon, picker window, settings window, task dialogs |
| `crates/platform-linux` | `viareto-platform-linux` | MIT | The GTK 4 and libadwaita shell: status notifier item, picker, settings window, dialogs, D-Bus and portals |
| `apps/viareto` | `viareto` | MIT | The desktop program: starts the platform's shell and connects it to the core |
| `apps/viareto-cli` | `viareto-cli` | MIT | The command-line program over the same core, without a display server |
| `xtask` | `xtask` | MIT | Checks, builds and tests |

```mermaid
flowchart TD
    A["apps/viareto"] --> S["Platform shell"]
    A --> C["viareto-core"]
    A --> Y["viareto-system"]
    S --> M["viareto-ui-model"]
    A --> M
    L["apps/viareto-cli"] --> C
    L --> Y
    Y --> C
    X["xtask layers"] -.-> A
    X -.-> L
```

`cargo xtask layers` enforces the arrows. The core depends on no workspace crate. A shell depends on `viareto-ui-model` only. The CLI reaches no toolkit through any dependency. Today each crate holds its boundary and a few lines; the stories in the epic fill them.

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

- **A link always opens.** A failing stage is skipped with an event, and a failing target falls back to the default browser. A slow stage has a deadline.
- **A link opens once.** A request has an identity from entry to target, and Viareto never routes a link to itself.

A request carries what the system knows about the click: the app it came from, the modifier keys held, and the channel (a click, a hand-over from another device, a share, the clipboard command, the extension, the URL scheme, the CLI). Rules can test the link, the source app and the channel.

## Entry on each platform

How a link arrives differs by system, and the design follows it.

- **macOS.** Viareto runs as a menu bar application. Launch Services sends each link to the running application as an Apple event, with the sender's process. Handoff, the Services menu and the extensions arrive in the same process.
- **Windows.** Windows starts the registered program with the link on its command line for every click. That program must be small and fast: it forwards the link to the resident application over a named pipe and exits, or starts the application when it is not running.
- **Linux.** The desktop entry starts Viareto with the link, or activates it over D-Bus. A second start forwards to the resident application the same way.

The resident application owns the tray icon, the picker and the settings window. Forwarding, single-instance behavior and what happens when the resident application is not running are part of the entry contract, not of a shell.

## Ports

The core asks the operating system through traits it defines, and `viareto-system` implements them per platform:

| Port | Purpose |
| --- | --- |
| Browser catalog | Installed browsers, their channels, their profiles with names and pictures, and what each supports (profiles, private window, new window, background) |
| Launcher | Start a target with links and options; report a failure and how many links were open before it |
| Automations | Run a shortcut, a command or a script of the user as a rule's destination |
| Default-browser registration | Whether Viareto is the default, how to become it, and the system's own default before Viareto |
| Source app | The app a link came from, when the system can tell |
| Keys | The modifier keys held at the click |
| Session | Whether the screen is locked, which apps are running |
| Clipboard | Read and replace a copied link; observe changes |
| Network | Follow a redirect of a shortened link, with a deadline |
| Script engine | Run a transformation script with a deadline |
| Clock | The time for deadlines and the log |
| Store | Read and write settings, rules, history, with a versioned schema. [settings.md](settings.md) has the format |

[rules.md](rules.md) has the order of a decision, the matchers and the fallback.

A port returns "not available on this system" as a value, not as an error, and the ledger says the same. The CLI uses the ports directly; the desktop application uses them through the core.

## Native presentation boundary

Viareto has no interface of its own design. Its surfaces are a menu, a picker, a settings window, two editors, two lists and a welcome window, and every one is drawn with the platform's controls. [The UI decision](decisions/ui-toolkit.md) has the comparison that led here.

The application describes a surface as data from `viareto-ui-model`: pages, rows, labeled controls, tables, menu items, the picker's entries. A shell draws it with AppKit, Windows controls, or GTK and libadwaita, and reports what the user did as an event. The application applies the event and answers with a new description. A window keeps no state of its own, so the three shells cannot drift apart in behavior, and a fourth shell (Qt for KDE Plasma) costs a renderer, not a second application.

What the platform draws, Viareto does not: menus, alerts, file panels, tables, switches, text fields, the settings window's navigation, the tray or menu bar item. The picker is the one surface without a ready-made control; each shell composes it from native parts (a panel with image buttons on macOS, and so on) and records the composition.

## Unsafe code

The workspace forbids unsafe code. The three shells and `viareto-system` will call Objective-C, Win32 and C libraries. Each keeps those calls in one private module per platform with a written safety contract, permits unsafe code only there, and denies it in the rest of the crate.

## Privacy

Links, rules and history stay on the machine. Viareto makes one kind of network request on its own: following the redirect of a shortened link, which the user can turn off. It has no telemetry. Crash reporting, if it is ever added, is off until the user turns it on. A script the user writes runs in an embedded engine without network or file access.

## Decisions

| Topic | Record |
| --- | --- |
| Licenses by component | [decisions/licensing.md](decisions/licensing.md) |
| Native UI per platform | [decisions/ui-toolkit.md](decisions/ui-toolkit.md) |

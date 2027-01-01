# Working on Viareto

Viareto is a link router for the desktop. It registers as the system default browser, receives every clicked link, and opens it in the browser, browser profile or desktop app that the user's rules choose, or asks with a picker. It runs on macOS, Windows and Linux. The functional target is the macOS application Velja; the [reference inventory](docs/reference/velja.md) records what it does, the [feature ledger](docs/parity.md) says what Viareto has on each platform, and the [implementation epic](https://github.com/stokaro/viareto/issues/1) plans the work.

The repository currently has the link pipeline, the rules, the settings, the system ports for browsers, launching and storage, the CLI, the boundary checks and CI. The desktop program is an application that receives links and has the menu bar item or the tray icon, the picker, the settings with the editors for rules and scripts, the history, the log and the welcome window.

## Boundaries

- Keep the link pipeline, rules, catalogs, settings, history and the feature ledger in `crates/core`. The core has no toolkit, makes no system call and reaches the operating system only through ports.
- Keep system calls that need no window in `crates/system`: installed browsers and profiles, starting a browser, default-browser registration, the source app of a click, the clipboard, settings storage. Each platform has a private module there.
- Keep the engine for the users' scripts in `crates/script`. A script reaches nothing but the link it changes, and it is always stopped at its deadline.
- Keep `apps/viareto` and `apps/viareto-cli` thin. The CLI must work without a display server or a toolkit, and it uses the same core operations as the desktop application.
- Describe every window and menu in `crates/ui-model`, without a toolkit. A shell draws the description with the platform's controls and reports what the user did as an event. A window keeps no state of its own.
- Keep the AppKit shell in `crates/platform-macos`, the Windows shell in `crates/platform-windows` and the GTK and libadwaita shell in `crates/platform-linux`. A shell depends on `viareto-ui-model` only: not on the core, not on another shell. The desktop entry point translates between them.
- **Never draw a control the platform provides.** Menus, the tray or menu bar item, alerts, file panels, tables, text fields, switches and the settings window come from the OS toolkit. Use the system font at the platform's sizes, the platform's spacing and its light and dark appearance. Where a platform has no control for something, build the closest native composition, and record the exception in the docs and the PR. Follow each platform's interface guidelines; on Linux, follow the desktop the user runs.
- Confine unsafe code to one private, documented module per platform crate. The workspace forbids it everywhere else; do not weaken that.
- Keep capabilities truthful. "Planned", "built" and "not available on this platform" are different states in the ledger, in the CLI and in the interface. Do not show a control for something the platform cannot do.
- A link the user clicked must always open somewhere. If a rule, a script, a profile or a browser fails, fall back to the default browser and report the failure. Never drop a link, and never open it twice. There is one exception: a rule with the destination "Do not open" or "Copy the link", which the user has written, and a notice names it.
- Never send a link, a rule or history to a server. The only network request Viareto makes on its own is the expansion of a shortened link, and the user can turn it off.
- Use the pinned toolchain and `Cargo.lock`. Register every workspace crate in `xtask/src/layers.rs`; correct a dependency that points the wrong way instead of relaxing its rule.
- Respect the [license split](docs/decisions/licensing.md): `crates/platform-macos` and `crates/platform-windows` are under PolyForm Strict, everything else under MIT. Code that Linux or the CLI also needs goes into an MIT crate.
- Viareto reproduces what Velja does, not how it looks or how it is written. Describe reference behavior in your own words. Do not copy its text, icons, catalogs or code.

## Skills for a task

Read the one that fits when its task comes up, and not all of them before. They say how to work here; they give no permission and add no step of approval.

| Task | Skill |
| --- | --- |
| Design or change something that somebody sees, and its pictures | [viareto-design](.agents/skills/viareto-design/SKILL.md) |
| Add a port, a system call, unsafe code, a job or a dependency | [viareto-rust](.agents/skills/viareto-rust/SKILL.md) |
| Touch links, commands, scripts, consent or what comes from a file | [viareto-link-safety](.agents/skills/viareto-link-safety/SKILL.md) |
| Change behavior or fix a bug: the test for it | [viareto-tests](.agents/skills/viareto-tests/SKILL.md) |
| Find out how a system or a browser really behaves | [viareto-trials](.agents/skills/viareto-trials/SKILL.md) |
| Review a finished change | [viareto-review](.agents/skills/viareto-review/SKILL.md) |
| Verify a change and describe it in a pull request | [viareto-verify](.agents/skills/viareto-verify/SKILL.md) |

After a change of a skill run `cargo xtask skills-sync`, which writes the entry points for Claude Code in `.claude/skills`.

## Update the affected contract

| Change | Contract to inspect and update |
| --- | --- |
| A feature is built, dropped or found impossible on a platform | The record in `crates/core/src/catalog.rs`, then `cargo xtask parity-sync` |
| Reference behavior is observed or corrected | [docs/reference/velja.md](docs/reference/velja.md), with the evidence |
| A fact about an operating system or a browser is verified or corrected | [docs/reference/platforms.md](docs/reference/platforms.md), with the source |
| Crate boundaries, ports or the license of a crate | [docs/architecture.md](docs/architecture.md) and `xtask/src/layers.rs` |
| A dependency is added, updated or removed | `cargo xtask notices-sync`, see [licenses/README.md](licenses/README.md) |
| A choice between toolkits, engines, formats or distribution channels | A decision in `docs/decisions/` |
| A text of the interface | The files in `crates/core/messages`, see [docs/translation.md](docs/translation.md) |
| A surface, a control or an event | [docs/interface.md](docs/interface.md), the samples in `crates/ui-model` and the map in `apps/viareto/tests/interface.rs` |
| What a user does or sees, a label that the documentation names, a command, or what an edition can do | The pages for users in [docs/site](docs/site/README.md) |
| The rules, their matching or the order of a decision | [docs/rules.md](docs/rules.md) |
| The modes, their schedule or the order in which they count | [docs/modes.md](docs/modes.md) |
| The import from another link router | [docs/import.md](docs/import.md) |
| A command of the `viareto:` scheme | [docs/url-scheme.md](docs/url-scheme.md) |
| The browser extension, its permissions or the text for a store | [docs/browser-extension.md](docs/browser-extension.md) |
| What the Mac App Store edition can do, what is free, or a label that App Review looks for | [release/mac-app-store](release/mac-app-store/README.md), then `cargo xtask listing` |
| What a script gets, and its limits | [docs/scripts.md](docs/scripts.md) and the cases in `crates/script/tests` |
| What an automation gets, and when it has failed | [docs/automation.md](docs/automation.md); raise `SCHEMA_VERSION` in `crates/core/src/automation.rs` when a field changes its meaning |
| The settings file, its fields or its locations | [docs/settings.md](docs/settings.md); raise `SCHEMA_VERSION` when a field changes its meaning |
| A policy for organizations | `POLICIES` in `crates/core/src/managed`, then `cargo xtask policies-sync`; [docs/managed-settings.md](docs/managed-settings.md) |
| The CLI's commands or JSON | The contract in [docs/development.md](docs/development.md#command-line-contract) and `schema_version` |

## Verification and pull requests

Use targeted tests during iteration. Add regression tests for changed routing behavior, rule matching, link processing and settings migration. Before a code PR, run `cargo xtask check` on the final state. See [development commands](docs/development.md).

Record the verified snapshot, the exact commands, the results and the platform. Report failed and skipped gates honestly. Compilation does not prove native desktop behavior: default-browser registration, the picker, the tray and source-app detection need a run on the real system, and the PR says on which.

For visible interface changes, commit real application screenshots under `screenshots/<topic>/` for macOS, Windows and Linux (GNOME and KDE Plasma). [Their page](screenshots/README.md) has the names and the command that takes them. Record a blocked capture as unverified, not as a pass.

PRs explain the problem, the resulting behavior, the verification and the limits. Include a small Mermaid diagram when a flow changes. Update epic checkboxes only for completed work.

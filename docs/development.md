# Development

## Toolchain and prerequisites

Install [rustup](https://rustup.rs). The repository pins Rust **1.100.1** in `rust-toolchain.toml`; rustup selects it, with Clippy and rustfmt.

The CLI and the desktop program need a C compiler on every platform, for SQLite and the engine for scripts, and on Linux for the TLS library. The core needs none. Each shell names its native prerequisites here when it starts to use them: the macOS SDK for AppKit, the Windows SDK for the Windows shell, and the GTK 4 and libadwaita development packages on Linux.

## Shared build interface

`cargo xtask` runs the same commands locally and in CI.

```sh
cargo xtask check                 # formatting, layers, parity page, Clippy, tests, build
cargo xtask check --target aarch64-pc-windows-msvc
cargo xtask layers                # dependency and license boundaries only
cargo xtask parity                # docs/parity.md matches the feature ledger
cargo xtask parity-sync           # regenerate docs/parity.md
cargo xtask build --release
cargo xtask test
cargo xtask ci-matrix             # the CI matrix, from release/targets.json
cargo xtask bundle                # target/bundle/Viareto.app, for development on macOS
```

`check` is the gate before a code PR. Every Cargo command it starts uses `--locked`. `check`, `build` and `test` take `--target` and `--release`; a target other than the host needs its Rust target and linker, and its tests need a machine that can run them.

`layers` reads `cargo metadata`. It fails when a workspace crate is not registered in `xtask/src/layers.rs`, when a crate depends on a workspace crate outside its layer, when a headless crate reaches a toolkit through any dependency, or when a crate's license does not match the [licensing decision](decisions/licensing.md).

## Run the programs

```sh
cargo run --locked -p viareto-cli -- features
cargo run --locked -p viareto-cli -- features --json
cargo run --locked -p viareto-cli -- doctor --json
cargo run --locked -p viareto-cli -- browsers
cargo run --locked -p viareto-cli -- route --dry-run https://example.com/
cargo run --locked -p viareto-system --example open -- APP https://example.com/
cargo bench -p viareto-core
cargo run --locked -p viareto
```

`viareto LINK...` opens links where the rules say. Without a link it runs as an application on macOS; on Windows and Linux it reports that it has no windows yet and exits with status 2. `viareto --resident` stays and opens the links that later starts hand to it, until you end it. The example `open` opens links in one installed browser through the launcher, for the manual check of a platform. Set `VIARETO_DATA_DIR` to a folder to keep a trial away from your own settings.

### Trying the macOS application

macOS gives links only to a bundle that declares them:

```sh
cargo xtask bundle
open -a target/bundle/Viareto.app --env VIARETO_DATA_DIR=/tmp/viareto-trial https://example.com/
```

The first command signs the bundle for this machine only. The second one starts it with settings of its own and sends it a link, without a change of the default browser. Without `--env` it uses your real settings. A bundle that ran is known to the system and appears among the browsers in System Settings; `lsregister -u` with its path takes it out.

`cargo test -p viareto-platform-macos --all-features` draws the menu, the picker and the settings with AppKit and sends them events, with nothing on the screen. `--test shell -- pictures FOLDER` writes pictures of the picker, `--test shell -- time` measures it.

`cargo test -p viareto --all-features --test windows` runs the application with these windows and a system in memory. `--test windows -- pictures "$PWD/screenshots"` photographs the welcome window and every page of the settings. For that moment the real window is behind the picture of the desktop, where nobody sees it, and it does not take the keyboard. It is not the active window, so the accent color is missing.

Some things need a real screen and a real keyboard: the menu opens in front of everything, and a shortcut for all apps takes its keys from every program. With `VIARETO_TEST_SCREEN` set, `--test shell` presses such keys and opens the menu. CI does that on its macOS machines. Do not set it on a computer that somebody uses. `cargo test -p viareto --all-features --test windows -- menu FILE` photographs the menu in the corner of a screen of 1024 by 768 points, as CI has it.

## Command-line contract

- Every `--json` document is one JSON object with `schema_version`. Adding a field keeps the version; removing a field or changing its meaning raises it.
- Exit status 0 means the command did what it says. 1 means that it could not. 64 is a command line the program does not understand. A command, or a part of one, that exists and is not built yet exits with 2 and says so on standard error.
- Results go to standard output, diagnostics to standard error.
- The CLI uses no toolkit and no display server. `cargo xtask layers` enforces it.

- Every command explains itself with `--help`. The help and the parser use one table in `apps/viareto-cli/src/main.rs`.
- A command that only shows something changes no file.

| Command | Prints | `--json` |
| --- | --- | --- |
| `route --dry-run LINK...` | Where each link goes, what changed it and why | `decisions`, one per link in the order given, and `events` |
| `rules test LINK` | The rule that matches, and why each one before it does not | `matched`, `tested`, `rules` |
| `clean LINK...` | The cleaned links, one per line | `links` with `link`, `cleaned` and `removed` |
| `browsers` | Name and identity of the installed browsers and their profiles | `browsers` with `id`, `name`, `family`, `capabilities`, `path`, `is_browser` and `profiles`, each with `id`, `name` and an optional `picture`. `profiles_unknown` is there when the list could not be read: `not-permitted` or `unreadable` |
| `default-browser` | The app that opens web links | `is_viareto`, `http`, `https`, `current` with its identity, and `name` |
| `default-browser set`, `remove` | What is left to do | none |
| `settings export`, `import`, `reset` | See [settings.md](settings.md#moving-settings) | The export is a JSON document itself |
| `features`, `doctor` | See below | `features`; the platform and the totals |

`features` prints the [feature ledger](parity.md). `doctor` reports the platform of the build and how many features are built, planned and not available on it.

## The feature ledger

`crates/core/src/catalog.rs` has one record per behavior of the reference application: what it does, how each platform provides it, and the issue that owns the work. `docs/parity.md` is generated from the records, and `cargo xtask check` fails when the page is stale.

Change a record in the same PR that changes the behavior:

- `Planned` becomes `Implemented` on a platform when the feature works there and the PR has the evidence.
- `Unavailable` needs the reason: the platform facility that does not exist. "Hard" is not a reason.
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

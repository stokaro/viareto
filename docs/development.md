# Development

## Toolchain and prerequisites

Install [rustup](https://rustup.rs). The repository pins Rust **1.100.1** in `rust-toolchain.toml`; rustup selects it, with Clippy and rustfmt.

The skeleton needs nothing else. Each shell names its native prerequisites here when it starts to use them: the macOS SDK for AppKit, the Windows SDK for the Windows shell, and the GTK 4 and libadwaita development packages on Linux.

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
```

`check` is the gate before a code PR. Every Cargo command it starts uses `--locked`. `check`, `build` and `test` take `--target` and `--release`; a target other than the host needs its Rust target and linker, and its tests need a machine that can run them.

`layers` reads `cargo metadata`. It fails when a workspace crate is not registered in `xtask/src/layers.rs`, when a crate depends on a workspace crate outside its layer, when a headless crate reaches a toolkit through any dependency, or when a crate's license does not match the [licensing decision](decisions/licensing.md).

## Run the programs

```sh
cargo run --locked -p viareto-cli -- features
cargo run --locked -p viareto-cli -- features --json
cargo run --locked -p viareto-cli -- doctor --json
cargo run --locked -p viareto
```

The desktop program reports that it cannot route links yet and exits with status 2.

## Command-line contract

- Every `--json` document is one JSON object with `schema_version`. Adding a field keeps the version; removing a field or changing its meaning raises it.
- Exit status 0 means the command did what it says. 64 is a command line the program does not understand. A command that exists and is not built yet exits with 2 and says so on standard error.
- Results go to standard output, diagnostics to standard error.
- The CLI uses no toolkit and no display server. `cargo xtask layers` enforces it.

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

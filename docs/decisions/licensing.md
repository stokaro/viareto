# Decision: licenses by component

Status: proposed with the repository, 17 December 2026. It applies the owner's [ArcForge decision](https://github.com/stokaro/arcforge/blob/main/docs/decisions/licensing.md) of 11 December 2026 to Viareto and stands until the owner changes it in [#3](https://github.com/stokaro/viareto/issues/3).

## Decision

| Component | License |
| --- | --- |
| `crates/platform-macos`, `crates/platform-windows` | [PolyForm Strict 1.0.0](../../licenses/PolyForm-Strict-1.0.0.txt) |
| Everything else: `crates/core`, `crates/system`, `crates/script`, `crates/ui-model`, `crates/platform-linux`, `crates/platform-kde`, `shared/linux`, `apps/viareto`, `apps/viareto-launcher`, `apps/viareto-cli`, `extensions/browser`, `xtask` and the scripts | [MIT](../../LICENSE) |

The core, the command-line program and the Linux application are open source without limits. The native shells of the Windows and macOS applications can be read, built and used for noncommercial purposes. Others may not change, share or sell them.

Only the code that nothing but Windows and macOS uses is under PolyForm Strict. The link pipeline, the rules, the catalogs, the system services and the description of every window are shared with Linux and stay under MIT, so a Linux distribution can build and package Viareto. Someone can also build a shell of their own for Windows or macOS on the MIT parts.

## Why this split

The owner wants a product that can be sold and whose source stays public. The paid editions will be the Windows and macOS applications; that is where the stores, the signing and the buyers are. A permissive license on the whole tree would let anyone publish the same application under another name the day a release appears. A restrictive license on the whole tree would keep Linux distributions and contributors away from the part that needs the most eyes: the routing core and its catalogs.

Starting stricter is the reversible choice. Code published under MIT stays under MIT for everyone who received it; code published under PolyForm Strict can be relicensed more permissively later.

## What it means for the packages

- The Windows and macOS packages contain code under both licenses, and both texts ship in them: `LICENSE` and `licenses/PolyForm-Strict-1.0.0.txt`. `NOTICE` says which folders are under which.
- `viareto-cli` and the Linux packages contain Viareto code under MIT only.
- PolyForm Strict allows no commercial use and no sharing of copies. A paid edition needs terms of its own for its buyers. The terms for buyers remain open in [#3](https://github.com/stokaro/viareto/issues/3).

The [store editions and the free Linux distribution](editions.md) have a price model. The licenses of the source folders, buyer terms and contribution rights are separate decisions in [#3](https://github.com/stokaro/viareto/issues/3).

## Rules for new code

- Code that Linux or the command-line program also uses goes into an MIT crate. Put only what belongs to the Windows or the macOS window into the two shells.
- Nothing under MIT depends on the two shells, except the desktop program `apps/viareto`, which starts the platform's shell. Nothing under MIT compiles one of their files either, with `#[path]` or an `include` macro.
- Calls to Windows and macOS that the core or the command-line program needs (installed browsers, starting a browser, default-browser registration, the source app, the clipboard) go into `crates/system`.
- Extensions and helper bundles that only macOS or Windows uses (a Share extension, a Shortcuts extension, a Windows share target) get their own crate or folder under PolyForm Strict when they are added.
- Adapted third-party source keeps its own license and notices in every folder.
- `cargo xtask layers` checks the license of each crate, the license file of the two shells and these dependencies.

The manifests say `LicenseRef-PolyForm-Strict-1.0.0`, because the SPDX list has no identifier for this license.

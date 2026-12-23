# Licenses

This folder belongs into every package of Viareto.

| File | What it is |
| --- | --- |
| `PolyForm-Strict-1.0.0.txt` | The license of `crates/platform-macos` and `crates/platform-windows` |
| `dependencies.md` | The Rust dependencies, the license that Viareto uses of each one, and the full texts. Generated |
| `dependencies.lock.json` | The hashes of what the list was made from, and of the list. Generated |
| `upstream.json`, `upstream/` | The texts for crates that carry none, with their source |
| The other text files | Source and data from other projects, see [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) |

## After a change of the dependencies

`cargo xtask check` fails with "licenses/dependencies.md is older than" when `Cargo.lock`, a manifest, `about.toml` or `release/targets.json` has changed. Write the list again:

```sh
cargo install cargo-about --version 0.9.3 --locked --features cli
cargo fetch --locked
cargo xtask notices-sync
```

Only this needs cargo-about. A build uses the committed list. cargo-about works from the crates that Cargo has downloaded and makes no requests.

Read the difference before you commit it. The command stops in two cases:

- **"failed to satisfy license requirements"**: `about.toml` does not accept the license. Accept a license for everything only when it asks for nothing but its text in the package. For anything else, look for another crate first, and otherwise accept it for this crate with the reason. Do not accept a license that forbids selling the applications or asks for their source.
- **"these crates carry no license text"**: take the file from the project at the commit that the crate was made from, which is in `.cargo_vcs_info.json` in the crate, and add it to `upstream/` and `upstream.json`. An entry is for one version, because the next one may have another text. If the project has no text, say so in the file, and do not make up a copyright notice.

## What the list contains

All crates for the six targets with every feature, also those that only a build script or a test uses. That is more than what a package contains. The texts are the files in the crate whose names say that they are licenses, copyrights or notices, in all its folders, so the licenses of bundled C code are there too. A crate under a choice of licenses usually carries all of them. Equal texts are there once.

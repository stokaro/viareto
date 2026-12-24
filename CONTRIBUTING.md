# Contributing

The [implementation epic](https://github.com/stokaro/viareto/issues/1) defines Viareto's planned behavior. The repository currently has the link pipeline, the rules, the settings, the search for browsers and their start, the CLI, the boundary checks and CI. The desktop program is an application that receives links and has the menu bar item or the tray icon, the picker, the settings, the history, the log and the welcome window on every platform. The [feature ledger](docs/parity.md) has what is still missing.

## Start here

1. Read [AGENTS.md](AGENTS.md), [architecture.md](docs/architecture.md) and [development.md](docs/development.md).
2. Pick a story from the epic. Its acceptance criteria name the feature records it completes.
3. Implement shared behavior in the core before a shell or the CLI exposes it.
4. Add automated tests for the changed contract, including the failure cases: a link must still open when a rule, a script or a browser fails.
5. Run `cargo xtask check`. For behavior that depends on the operating system, exercise the real platform and record what you ran.
6. When a feature is built on a platform, change its record in `crates/core/src/catalog.rs` and run `cargo xtask parity-sync`.

## Reviewable changes

Keep PRs focused. Explain why the change is needed, the behavior before and after, and how it was verified. Add [screenshots](screenshots/README.md) for visible changes, taken on the real platform. Distinguish a tested result from an intended capability.

Builds on Windows, macOS and Linux are part of the design. Do not make the CLI depend on a shell, a toolkit or a display server. A new native dependency needs target and packaging coverage.

## The reference application

Viareto reproduces the functions of Velja. Study its behavior, its documentation and its settings, and describe them in your own words in [docs/reference/velja.md](docs/reference/velja.md). Do not copy its source, text, icons or data files into this repository, and do not paste private data from your own installation (rules, history, links).

## Licensing

Original contributions are under the license of the folder they go to: [PolyForm Strict 1.0.0](licenses/PolyForm-Strict-1.0.0.txt) for `crates/platform-macos` and `crates/platform-windows`, [MIT](LICENSE) for everything else. The [licensing decision](docs/decisions/licensing.md) has the reasons and the rules for new code. Record adapted third-party source in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) with a pinned source and its license text in `licenses/`.

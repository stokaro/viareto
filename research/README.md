# Research

Prototypes that answer a question. Nothing here is part of the workspace, of a package or of `cargo xtask check`.

## shell-macos and shell-linux

They answer the macOS and Linux part of [#2](https://github.com/stokaro/viareto/issues/2): can a shell draw the descriptions of `viareto-ui-model` with the platform's own controls? Both draw the crate's samples and print the events. The results are in [the UI decision](../docs/decisions/ui-toolkit.md#prototype-results), the pictures in [screenshots/prototype](../screenshots/prototype).

```sh
cd research/shell-macos
cargo run --release -- show settings rules     # or browser-picker, rule-editor, script-editor, welcome
cargo run --release -- time                    # the time until the picker is drawn
cargo run --release -- shoot FOLDER            # a picture of each surface, without a window

cd research/shell-linux                        # needs GTK 4.12 and libadwaita 1.5 or newer
cargo run --release -- show settings rules dark
cargo run --release -- time
```

`shell-macos` is under PolyForm Strict like the macOS shell, `shell-linux` under MIT. The app icons in the pictures stand in for browsers.

## script-engine

It answers [#5](https://github.com/stokaro/viareto/issues/5): which engine can run the users' scripts? `src/cases.rs` has the scripts and what has to come out, `src/interface.js` what a script sees. Every case runs in a process of its own. The results are in [the decision](../docs/decisions/script-engine.md).

```sh
cd research/script-engine
cargo run --release -- check                   # add --features jsc before -- on macOS
cargo run --release -- time
cargo run --release -- standard FOLDER         # with urltestdata.json and setters_tests.json of web-platform-tests
```

The workflow `Research` runs the first two on every target.

## portable-updates

The [offline update trial](portable-updates/README.md) checks two signed metadata readers against two sets of GTK and Plasma archives from CI. It also checks a failed switch, a successful switch and a rollback on each processor. The [results and alternatives](../docs/decisions/updates.md) inform [#46](https://github.com/stokaro/viareto/issues/46). The trial is a separate manual experiment under MIT.

## store-access

[Store access during a click](store-access/README.md) exercises the router while a purchase or restore request is pending. It tests the two free choices, custom rules, a 14-day trial and fallback after a failed launch. Windows tests use the Store API types and synthetic acquisition dates. Separate local StoreKit tests check a free trial transaction, a non-consumable purchase and a refund in Xcode. All three experiments are under MIT. See [the proposal](../docs/decisions/store-purchases.md) for what still needs a store installation.

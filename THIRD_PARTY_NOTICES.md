# Third-party notices

Viareto's own source is under the licenses described in [NOTICE](NOTICE). This file lists what comes from others.

## Rust dependencies

The workspace currently depends on these crates, all through `serde_json`. Each keeps its own license; Viareto uses the MIT option where a crate offers a choice.

| Crate | Version | License |
| --- | --- | --- |
| itoa | 1.0.19 | MIT OR Apache-2.0 |
| memchr | 2.8.4 | Unlicense OR MIT |
| proc-macro2 | 1.0.107 | MIT OR Apache-2.0 |
| quote | 1.0.47 | MIT OR Apache-2.0 |
| serde | 1.0.230 | MIT OR Apache-2.0 |
| serde_core | 1.0.230 | MIT OR Apache-2.0 |
| serde_derive | 1.0.230 | MIT OR Apache-2.0 |
| serde_json | 1.0.157 | MIT OR Apache-2.0 |
| syn | 3.0.10 | MIT OR Apache-2.0 |
| unicode-ident | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 |
| zmij | 1.0.23 | MIT |

`Cargo.lock` is the exact list. The table is maintained by hand until the generated license inventory of [#4](https://github.com/stokaro/viareto/issues/4) replaces it; that inventory will also ship the full license texts in every package.

## Source and data from other projects

None. Record any adapted source or data set here with its pinned source, the changes and the license text in `licenses/`, before the code that uses it is merged. A catalog of tracking parameters, redirect services or app links taken from another project is such a data set.

## The reference application

Viareto reproduces the functions of [Velja](https://sindresorhus.com/velja) by Sindre Sorhus. It contains no code, text, icons or data from Velja. [docs/reference/velja.md](docs/reference/velja.md) describes the observed behavior in Viareto's own words.

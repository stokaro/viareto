---
name: viareto-rust
description: "Write or review Rust code of Viareto that adds a port, an operating system call, unsafe code, a dependency, a job, or a type that several crates share. Not for a rename or a text."
---

# Put the code where it belongs

[The architecture](../../../docs/architecture.md) names the crates and the ports. `cargo xtask layers` refuses a dependency that points the wrong way. Move the code then, and leave the rule.

## Which crate

| The code | goes to |
| --- | --- |
| decides something about a link, a rule or a setting | `crates/core`. It asks the system through a port |
| calls the system and needs no window | `crates/system`, in the module of the platform |
| runs a script of the user | `crates/script` |
| says what a window shows | `apps/viareto/src/app`, with the types of `crates/ui-model` |
| draws it | the shell of the platform, which knows `ui-model` only |

`crates/platform-macos` and `crates/platform-windows` have another license than the rest. Code that Linux or the CLI needs too does not go there.

## A new port

1. Write the trait in `crates/core/src/ports.rs` with what the core wants to know, in its words. "Not available here" is a value (`Availability`), an error is a failure of something that should work.
2. Give it a fake in `ports/fake.rs`. A test that needs the real system tests `crates/system`, not a rule.
3. Add the port to `PORTS` in `checks.rs`, with the check that finds its failure or the reason why there is none.

## Unsafe code

It is in one private module for each platform crate. The head of the module has the rules that it keeps, and each block has its reason in a `SAFETY` comment. A pointer to a window is used on the thread of that window. If a safe crate that is there already does the same, take it.

## Threads

A window never waits. What can take time is a `Job`, and its answer is an `Outcome`. The world can change meanwhile: number the question, and drop an answer that is late. A job that can hang, such as one on a network folder, must not keep the program from ending.

## Data of the user

- A file of the user is replaced in one step, and only while the lock of the store is held.
- A field that this version does not know stays in the file.
- Raise `SCHEMA_VERSION` only when an old field gets another meaning.
- What a program remembers and what the user has chosen are two files.

## Dependencies

Look first whether the standard library or a crate in `Cargo.lock` does it. A new one needs a license from `about.toml`, `cargo xtask notices-sync`, and a sentence in the pull request why it is there. Turn its default features off. No crate that brings a toolkit may reach the CLI.

## Style of this repository

Comments say why, in plain English, and stay true when the code around them changes. A name says what a value is for the user (`is_ahead`, `take_renamed`), not which pattern it is. Clippy runs with warnings as errors, with all features and without any; try both, because code for tests can hide that something is unused.

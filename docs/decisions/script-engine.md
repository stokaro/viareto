# Decision: QuickJS runs the users' scripts

Status: decided on 24 December 2026, after the product had run the scripts of the comparison on every target in CI for two days. Proposed on 22 December with the comparison for [#5](https://github.com/stokaro/viareto/issues/5). The code is in [research/script-engine](../../research/script-engine), and the workflow `Research` repeats it on all six targets.

## Requirement

A script rewrites a link, for every link or after a rule matched. It is JavaScript, because the scripts that users of the reference have are JavaScript. It gets the link as a URL object of the web standard and the source app. It must not hang, take all the memory, or reach anything outside of its link. A link the user clicked opens in every case.

## Decision

Viareto uses QuickJS-ng through the crate `rquickjs` 0.15, with a new engine for each run.

| Limit | Value | What happens at the limit |
| --- | --- | --- |
| Time | 500 ms, the deadline the core already has | The engine asks the program regularly, also inside its own functions and regular expressions, and stops the script |
| Memory | 64 MB | The script gets an error it can catch, and its next allocation fails again |
| Stack | 512 KB, on a thread of its own with more | The script gets a `RangeError` |

If the engine does not come back shortly after the deadline, the link continues without it.

QuickJS is C code, about 1 MB in the program. The binding needs no unsafe code in Viareto. All three platforms already need a C compiler for SQLite.

## The engines

51 scripts, each in a process of its own. "Not stopped" means that the engine still ran after five seconds with a deadline of 250 ms.

| | QuickJS-ng, `rquickjs` 0.15 | Boa 0.22 | JavaScriptCore of macOS |
| --- | --- | --- | --- |
| Scripts that do what they should | 51 on every target | 46, on the M3 Pro 45 | 37, the x86_64 build 36 |
| Endless loop | Stopped | Stopped | Not stopped |
| Endless work without a loop in a callback of the engine | Stopped | Not stopped | Not stopped |
| Slow regular expression | Stopped | Not stopped | Ends by itself |
| Long call in the engine, such as sorting a huge array | Stopped | Not stopped | Not stopped |
| Endless memory | Stopped at the limit | No limit, ends with the time | No limit, 3 to 4 GB for one buffer |
| Deeply nested code | Error in the script | Ends the whole program | Error in the script |
| Reaches something outside | No | No | No, but has WebAssembly |
| Platforms | All six targets | All six targets | macOS only |
| A new engine and a short script, median | 0.3 to 1.3 ms | 0.9 to 4.6 ms | 0.4 to 4.1 ms |
| The first run of a program | 1 to 29 ms | 2 to 106 ms | 3 to 498 ms |
| Added size, without the URL classes | 1.0 MB | 6.8 MB | None |
| Packages it adds, build tools included | 10 | 96 | None |
| License | MIT | MIT or Unlicense | Part of macOS |
| Language | C, with a Rust binding | Rust | Part of macOS |

The times are the range over the six targets in CI and an M3 Pro, release build. The slowest values are from the x86_64 build for macOS, which ran under Rosetta; the other targets need at most 7 ms for the first run of QuickJS. The memory was measured on macOS: 2 to 3 MB more for QuickJS after 500 runs, 8 to 13 MB for Boa, 3 to 7 MB for JavaScriptCore.

**Boa** would be the choice between equals, because it has no C code. They are not equal. Its limits count loops and calls, and it can pause a script only between two steps of the script itself. A script that a function of the engine calls back runs to its end. Code that is nested too deeply overflows the stack, which ends Viareto and loses the link. The endless chain of promises, which it also failed, could be solved with a job queue of our own; the other cases need changes in the engine.

**JavaScriptCore** has a function that limits the time, but Apple does not document it. It would also give macOS another engine than the other platforms, so a script could work on one and fail on the other.

Running the engine in a process of its own would make any engine safe. A process costs more time per link and a second program in every package, and QuickJS does not need it.

## The URL classes

No candidate has `URL` and `URLSearchParams` that can be used: QuickJS and JavaScriptCore have none, and those of Boa lack `searchParams`. A script of about 200 lines defines them, and the parsing is done by the Rust crate `url`, which also reads links in the rest of Viareto. A script and a rule therefore understand a link in the same way.

Compared with the test data of the URL standard (22 December 2026), 928 of 987 cases of parsing and 263 of 284 cases of setting a part give the same result. The others:

- `file:` links with several slashes at the start or with a drive letter and a host lose the extra slashes or the host.
- Spaces at the end of a link without slashes after its scheme stay as they are or are removed, instead of `%20`.
- A link with three or more slashes and no scheme is refused when it is resolved against a web link.
- Host names with a broken `xn--` part are refused.
- For schemes that are not of the web: a backslash counts as a slash, and a path that starts with two slashes can become a host.
- The port is removed instead of kept when it is set to white space only.

None of these is a link that people click in an app.

## What a script gets

- `$.url`, which the script changes or replaces with a `URL` or a text.
- `$.url.setAnyProtocol(scheme)`, because the standard does not let `protocol` change a web link into one of an app.
- `$.sourceApp` with `id`, `name` and `isCertain`, or `undefined` when the app is not known.
- `URL`, `URLSearchParams`, `crypto.randomUUID()` and `console`.
- The language itself, with dates, regular expressions and promises that are ready. There are no timers, modules, files, network or processes.

The names are those of the reference, so that existing scripts work. A script is the body of a function and may return early. `Date` gives the time of day, because a script may add it to a link; there is no clock for measurements.

## Consequences

- A flaw in the C code of the engine would be a flaw in Viareto. The scripts are the user's own, but the links are not: they come from anywhere and the script reads them. Updates of `rquickjs` have to be taken soon after they appear.
- The Rust binding is young and changes its interface between versions. Only one crate uses it.
- The scripts of the comparison are the tests of the product, in `crates/script/tests/conformance.rs` ([#27](https://github.com/stokaro/viareto/issues/27)).

## In the product

The comparison measured the engine alone. In Viareto a short script adds a median of 0.3 to 1.2 ms to the decision about a link, and the first script after the start 0.7 to 3.4 ms. The script changes the host and removes a parameter, 200 times on each of six systems: macOS 15, 26 and 27, Windows 11, Windows Server 2025 and Debian 13. [docs/development.md](../development.md) has the command.

## Sources

The source code of `rquickjs` 0.15.0, `boa_engine` 0.22.0 and `boa_runtime` 0.22.0 as published on crates.io, the headers of JavaScriptCore in the macOS 27 SDK, and the [test data of the URL standard](https://github.com/web-platform-tests/wpt/tree/master/url/resources).

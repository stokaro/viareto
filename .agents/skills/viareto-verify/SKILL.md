---
name: viareto-verify
description: "Check a change of Viareto before saying that it works or opening a pull request, and write the verification into the description. Covers which gates there are, what each one proves, and how to report what was not tried."
---

# Say only what was seen

## The gates

| Command | Proves | Does not prove |
| --- | --- | --- |
| `cargo xtask check` | Formatting, layers, generated pages, licenses, Clippy with and without features, tests and builds on this system | Anything about the other two systems |
| Clippy with `--target` for another system | The code compiles there | That it links or runs |
| The tests of a shell with `VIARETO_TEST_SCREEN` | Windows open, take keys and tell a screen reader what they are | That they look right |
| `cargo xtask gui-capture`, or the label `ci-screenshots` | How they look, when somebody looks | That a click works |
| `cargo xtask verify-package` | The packages install, take a click and leave nothing behind | An update from a version that people have |

Run the narrow test while you work, and the whole check on the final state. A generated page has its own command, such as `parity-sync`, `notices-sync` or `policies-sync`; commit what it writes.

## Reading results

- Read the exit status of the command itself, not that of `tail` or `grep` behind it.
- A run with zero tests is no pass. Look at the count.
- A failure of a registry, a download or a runner is no failure of the change, and no pass either. Run it again and say so.
- When a test fails that the change did not touch, find out why before running it again. Then it gets an issue or a fix.

## The description

What was wrong or missing, what the user gets now, and how it was verified: the commit, the command, the numbers of passed, failed and ignored tests, the system with its version. Then the limits: what was not tried, on which system, and why. Pictures link to a commit and not to a branch. A flow that changed gets a small diagram.

After the merge, tick the story in its epic only when every criterion of the issue is met. A criterion that needs a person or a machine that was not there stays open, with a comment that says which.

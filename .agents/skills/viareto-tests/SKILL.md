---
name: viareto-tests
description: "Change what Viareto does with a link, a rule, a setting, a window or a command, or fix a bug in it: which test to write first, where it goes and what it may use. Not for texts and pictures."
---

# Write the test that would have found it

## Where

| What changes | The test |
| --- | --- |
| Matching, the order of a decision, a fallback | `crates/core`, beside the code, with `FakeSystem`. Look at what was opened, not at which function ran |
| A setting or its file | `SettingsFile` with `FakeStore`: the change, another program that changes the file meanwhile, a file from before, a damaged one |
| What a window does | `apps/viareto/src/app/tests`: press the key of a control and look at the next frame. The bench refuses frames that a screen reader could not read |
| How a window looks or takes the keyboard | the test of the shell. macOS runs off the screen; Linux and Windows need `VIARETO_TEST_SCREEN` |
| What the system does | `crates/system`, with files and registry keys of its own that go afterward |
| A command | `apps/viareto-cli/tests` with the real program: standard output, standard error, the exit status and the JSON |

Every setting needs a row, every port a check, every feature a surface: tests count them and name what is missing. Such a failure is a question about the design, not a list to be silenced.

## How

1. Say what the user sees when it is wrong, and make that the name: `a_change_counts_more_than_a_deletion`.
2. Run the test before the change, and read why it fails. A test that never failed proves nothing.
3. Change as little as the test needs. Then look for the neighbors: the other platform, the CLI, the menu, the same thing from a file.
4. For state that several programs or computers change, let numbers from a fixed seed choose the steps, and check at the end what must always hold. That has found what no written case did.

## What not to do

- No sleeping for a guess. Wait for the thing, with a limit.
- No browser, profile, clipboard or screen of whoever runs the test. A folder with `VIARETO_DATA_DIR`, a fake browser, a virtual screen.
- No test that repeats the code in other words, and none for a color.
- No limit in milliseconds that a busy machine breaks.

---
name: viareto-link-safety
description: "Change or review anything that receives, changes, opens, stores or shows a link, that starts another program, or that takes rules, settings or policies from a file. Covers command lines, deadlines, consent and what may leave the computer."
---

# A link is data

Every link can come from somebody who wants to do harm, and so can a file with rules. Read [the order of a decision](../../../docs/rules.md#the-order-of-a-decision) and [the page about privacy](../../../docs/privacy.md) for what has to stay true.

## A link is never a switch, a word of a shell or a path

- Give a program its arguments as a list. No shell, no string that is split again. On Windows look at how the program at the other end takes its command line apart.
- Put a link after the marker that ends the switches, or behind a switch of its own (`OPEN_SWITCH`). A text that begins with `-` is not an option because it came from a link.
- Percent-decode for comparing and never for opening. What a rule has matched is what the browser gets, apart from the stages that the log names.
- A `file:` link opens only when it is a page, and a path inside of it is compared the way the system writes it.
- Links to `viareto:` are commands. They can choose among what the user has set up, and never add a rule, change a setting or run something.

## A link always opens, and once

- Each stage that can fail (a script, an expansion, a rule, a profile, a browser) falls back to the next one and reports it. Write the test in which it fails.
- A program that did not answer may have the link already. Decide by what the system says about it, and prefer a message over a second window.
- A link does not go back to the app that it came from. The one exception is a link from a page that belongs in the browser of that page: it opens in its tab.
- "Do not open" and "Copy the link" exist only as destinations of a rule. The user can open the link all the same.

## Everything ends

A script has a deadline and no access to files, to the network or to other links. An automation has one minute, then it is stopped with everything that it has started. A server that shortens links has two seconds for each step, there are five steps at most, and only the first 64 KiB of a page are read. Nothing that waits for one link holds up another one.

## What comes from a file waits for a yes

An automation and launch arguments can start any program. When they come from a file, from another router or from a shared folder, they are switched off and `confirmed` is false, whatever the file says. The user sees the whole command before saying yes, and a changed command needs a new yes. The one exception is a policy of the organization, because whoever can write that can start programs anyway.

## What leaves the computer

The expansion of a short link is the only request that Viareto makes on its own. A new request of any kind needs a decision of the owner and a change of the privacy page first. A link must not get into a crash note, a report, an error message for standard error of another program, or a file name.

## Tests

Use hosts below `.example` and `.test`. Try quotes, spaces, `&`, `%`, `^`, a line break, a leading hyphen, an address with a user name, letters from two scripts, and 2,000 characters. For a program of the system, look at what arrives in a program of your own, as `crates/system/tests` does it.

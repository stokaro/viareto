---
title: Import rules from another app
description: Take over rules from Finicky, Browsers, and Browser Picker.
---

Viareto reads the rules of three other apps:

| App | Systems |
| --- | --- |
| Finicky 3 and 4 | macOS |
| Browsers | macOS, Windows, Linux |
| Browser Picker | Windows |

1. Open Settings and go to the page Rules. If one of these apps is set up on the computer, there is a button for it. Otherwise press **Import…** and choose its file.
2. Look at the preview. It lists the new rules, what will be different, and what stays behind, each with a reason.
3. Press the button to add the rules.

![The import from Finicky on a Mac. Three rules can be added, one is left out, and one works differently.](../../../assets/import.webp)

New rules go to the end of your list. Your own rules and the files of the other app stay as they are. If a browser of a rule isn't installed, the rule arrives switched off.

You can also take over the default browser and the order of the browsers.

## What does not carry over

- **Functions in a Finicky file.** Viareto reads the file and doesn't run it. A rule that is a function stays behind, with its line numbers. For changes to links, write a [script](/guides/scripts/).
- **The difference between `http` and `https`,** and between an address with and without `www.`. Viareto treats them as the same site.
- **Patterns without an equivalent.** They become regular expressions. The preview says so.

Viareto has no import for the rules of Velja.

In a terminal, [`viareto-cli import`](/reference/command-line/) does the same. Add `--dry-run` to see the result without changing anything.

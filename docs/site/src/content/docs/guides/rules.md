---
title: Work with rules
description: Rules for sites, addresses, and apps, their order, exceptions, and how to check them.
---

Rules are on the page Rules of the settings. Each line says when the rule applies and where the link goes. A switch or check box turns a rule off without deleting it.

![The page Rules on a Mac with four rules. The last one is switched off and says that its browser is not installed.](../../../assets/rules.webp)

Your own rules are part of [the full version](/editions/free-mode/). On Linux they always work.

## The order decides

Viareto goes through the rules from the top. The first rule that matches decides, and the rest are not asked. Put a special rule above a general one:

1. `shop.example.com/checkout` opens in Firefox.
2. `shop.example.com` opens in Safari.

Drag a rule to change its place. With the keyboard, hold <kbd>Option</kbd> on a Mac or <kbd>Alt</kbd> elsewhere and press an arrow key.

If a rule never gets a link because an earlier one takes them all, the list says so. The editor has the button **Move Above It**.

![Two rules on a Mac. The second one says that the rule Shop comes first and takes its links.](../../../assets/rule-hidden.webp)

## Say which links you mean

These kinds of conditions are enough for most rules:

| Kind | Example | Matches |
| --- | --- | --- |
| **Domain** | `example.com` | The site and everything below it, such as `docs.example.com` |
| **Exact host** | `example.com` | Only this host, not `docs.example.com` |
| **Start of the link** | `example.com/team/` | Every page below this address |
| **Text in the link** | `/issues/` | Every link with this text anywhere |

Leave out `https://` and `www.`. To name several sites in one condition, put a comma between them. [Conditions of a rule](/reference/conditions/) has the other kinds.

## Say where you click

Under **Clicked In**, press **Add App…** and choose an app. The rule then applies only to links you click there. So links from the chat of your company can open in your work profile, whatever site they lead to. [Open Slack links in the browser you choose](/guides/slack-links-in-another-browser/) is an example.

Your system does not always say which app a link came from. Viareto can then take the app in front as a guess. A rule accepts a guess only when you turn on **Also when Viareto only guesses the app**. The editor tells you when an app needs that, for example a terminal.

## Put conditions together

With two or more conditions, **Needed** says how many of them must match:

| Choice | The rule matches when |
| --- | --- |
| **One of each kind** | One address fits, and also one app, one parameter, and so on, if the rule has them |
| **All of them** | Every condition fits |
| **Any of them** | One condition fits, or the click was in one of the apps |

Links that should go past the rule belong under **Exceptions**.

## Choose what happens

**Open in** offers your browsers, their [profiles and private windows](/guides/profiles/), and any app. It also has these choices:

- **Ask every time** shows the picker.
- **The running browser** and **The browser used last** choose at the moment of the click.
- **Ask with a short list** shows the picker with only the browsers you name.
- **Copy the link** puts the link on the clipboard and opens nothing.
- **Do not open** drops the link. A notice names the rule, so that the link does not vanish without a word.

Below that you can ask for a new window, or open the link in the background. Viareto shows only what the chosen browser can do.

## Find out why a rule does not work

- **Try a link** at the end of the editor says whether the rule matches an address.
- The menu has your last links under **Recent Links**, each with the rule that decided.
- **Log** in the menu explains every step while its window is open.

[A link opens in the wrong place](/help/wrong-place/) goes through the usual reasons.

## Save rules in a file

**Export…** on the page Rules writes all rules to a file with the ending `.viareto-rules`. **Import…** reads one. You see what the file would add before anything changes, and new rules go to the end of the list. A rule that would start a program arrives switched off.

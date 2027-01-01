---
title: Change from Velja to Viareto
description: Which feature of Velja has which name in Viareto, how to move, and what to expect.
systems: [macOS, Windows, Linux]
---

If you know Velja, you'll know your way around here soon, because both apps take the place of the default browser and pass your links on. This page is for the change: what has another name, what you have to set up again, and what is different. ([viareto.com](https://viareto.com/velja-alternative) has the comparison for choosing.)

Velja is an app by Sindre Sorhus. Viareto is made by somebody else, and the two have nothing to do with each other.

## What is called what

| In Velja | In Viareto |
| --- | --- |
| Primary and alternative browser | The same, on the page Browsers |
| Prompt | [Picker](/guides/choose-a-browser-for-each-link/) |
| Hostname in a rule | **Exact host** |
| Transformation script | [Script](/guides/scripts/), with the same names, such as `$.url` and `$.sourceApp` |
| Apps | [Apps](/guides/apps/) |
| Focus filter | [Focus filter](/guides/shortcuts/#a-focus-with-its-own-browser), also for a mode |
| `velja:open?url=…` | [`viareto:open?url=…`](/reference/url-scheme/) |

## Move

1. [Install Viareto](/start/install/) beside Velja. They don't get in each other's way until you change the default browser.
2. On the page Browsers, choose the primary and the alternative browser and turn on the profiles you use.
3. Make your rules again. Viareto can't read the rules of Velja, so open its list and take it from there. With many rules, start with those you need every day.
4. [Make Viareto the default browser](/start/default-browser/) and click a few links.
5. Turn off the start at login in Velja, and quit it.

Want to go back? Make Velja the default browser again. Neither app changes anything in the other one.

## What you'll notice

The alternative browser opens with <kbd>Fn</kbd> in both, until you choose another key.

Viareto adds [modes with a schedule](/guides/change-default-browser-by-time/), [exceptions in rules](/reference/conditions/#together-and-with-exceptions), and [settings for several computers](/guides/several-computers/) through a folder. It runs on Windows and Linux too, and the [download for the Mac](/editions/mac/) also opens links in the profiles of Safari.

Your own rules need the [full version](/editions/free-mode/), which you can try for 14 days.

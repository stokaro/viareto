---
title: Two editions for the Mac
description: The Mac App Store edition and the download from viareto.com compared.
systems: [macOS]
---

Viareto for the Mac comes from the App Store or from [viareto.com](https://viareto.com/#get). In daily use you'll hardly see a difference: rules, picker, modes, and settings are the same.

Take the one from the App Store if Apple should handle the payment and the updates. Take the download if you use profiles of Safari, if a rule should start a shortcut, or if you have macOS 12.

| | Mac App Store | Download from viareto.com |
| --- | --- | --- |
| macOS | 13 or later | 12 or later. The actions for Shortcuts need 13 |
| Free with two browsers or profiles | Yes | Yes |
| Trial of everything | 14 days, started through the App Store | 14 days, without an account |
| Full version | Purchase with your Apple Account | License key by email, paid through Paddle |
| Updates | By the App Store | [By Viareto itself](#updates-of-the-download), after you confirm |
| Profiles of Chrome, Chromium, Brave, and Vivaldi | Yes, after you allow access to the folder | Yes |
| Profiles of Firefox, Edge, and others | With [a script](/guides/profiles/#app-store-edition-the-script-for-other-browsers) that you allow once | Yes |
| Private windows, new windows, launch arguments | With the same script | Yes |
| Profiles of Safari | No | Yes, after you allow it |
| Rule that starts a shortcut | No | Yes |
| Condition for the window title | No | Yes, after you allow it |
| Workspaces of Slack | Links with the identifier of the workspace | All workspaces you are signed in to |
| Commands in a terminal | No | Yes, with [`viareto-cli`](/reference/command-line/) |

Why is there a difference at all? Apps in the App Store run in a sandbox. It keeps them out of the files of other apps and doesn't let them start a browser with options.

## Updates of the download

Some time after the first start, Viareto asks if it may check for a new version once a day. **Check for updates automatically** on the page General turns this on and off. To check at once, press **Check Now…** next to the version.

When there's a new version, the menu of the icon names it at the top. Viareto shows what has changed and installs it only after you confirm. If a link is waiting for your answer at that moment, you can answer first. The default browser, your settings, your license, and a trial stay as they are.

## Change from one to the other

For macOS both editions are the same app, so install only one. To change:

1. [Put your settings into a folder](/guides/several-computers/#move-the-settings-once), because the editions keep them in different places.
2. Quit Viareto and delete the old copy.
3. Install the other edition and [make it the default browser](/start/default-browser/) again.
4. Choose the folder from step 1 in the new edition.
5. Give the permissions again, such as the access to browser profiles.

A purchase doesn't move from one edition to the other.

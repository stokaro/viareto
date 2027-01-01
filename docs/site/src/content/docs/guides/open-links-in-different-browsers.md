---
title: Open links in different browsers
description: Send links to different browsers on a Mac, on Windows, and on Linux, by site, by app, or by asking each time.
---

A computer has one default browser, and every link you click in a mail or a chat opens there. macOS, Windows, and Linux have no setting that sends one site to Chrome and the rest to Safari. A browser picker such as Viareto adds that: it takes the place of the default browser and passes each link on.

## Set it up

1. [Install Viareto](/start/install/) and [make it the default browser](/start/default-browser/).
2. On the page Browsers of the settings, choose your **Primary browser**. All links without a rule open there.
3. On the page Rules, press **Add…**.
4. Under **Open in**, choose the other browser.
5. Press **Add Condition**, keep the kind **Domain**, and type the site, such as `wiki.example.com`.
6. Press **Save**.

Click a link to the site in another app. It opens in the browser of the rule.

If you'd rather decide at each click, [choose a browser for each link](/guides/choose-a-browser-for-each-link/). That also works in [free mode](/editions/free-mode/), which has no rules of your own.

## On a Mac

Without Viareto you change the browser for all links at once, in System Settings under Desktop & Dock. [Apple describes the steps](https://support.apple.com/en-us/102362).

With Viareto you can also hold <kbd>Fn</kbd> while you click. The link then opens in your **Alternative browser**, whatever the rules say. Choose the browser and the key on the page Browsers.

Links on a page in Safari stay in Safari. To send one to Chrome, use the [share menu or the copied link](/guides/web-pages/).

## On Windows

Windows has one default app for web links, in Settings under Apps. Some apps go past it. Outlook and Teams open links in Edge until you change a setting of theirs: see [Open Outlook and Teams links in another browser](/guides/outlook-and-teams-links/).

The key for the alternative browser is <kbd>Shift</kbd> at first.

[Windows and Linux](/editions/windows-linux/) says what else is different there.

## On Linux

The desktop has one default browser in its settings. Viareto registers itself there, and finds your browsers from packages, Flatpak, and Snap.

With X11 you can hold <kbd>Shift</kbd> while you click to use the alternative browser. With Wayland no app can see the keys you hold. Use a rule or the picker there. On Linux, rules are [free](/editions/windows-linux/#linux).

## More exact than a site

- [Open links in a Chrome profile](/guides/open-links-in-a-chrome-profile/)
- [Open Slack links in the browser you choose](/guides/slack-links-in-another-browser/)
- [Change the default browser by time of day or Focus](/guides/change-default-browser-by-time/)
- [Work with rules](/guides/rules/)

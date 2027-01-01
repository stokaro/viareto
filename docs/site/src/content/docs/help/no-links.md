---
title: Links do not arrive
description: What to check when a click does not reach Viareto.
---

Open Settings and go to the page Diagnostics. It checks what a link needs on its way and puts problems at the top, each with a button or a sentence that leads to the solution.

![The page Diagnostics on a Mac with a problem at the top and the other checks below.](../../../assets/diagnostics.webp)

## Every link opens in another browser

That browser is the default one. Press **Make Default…** on the page General. See [Make Viareto the default browser](/start/default-browser/).

If it happens again and again, a browser may take the place at its start. Look in the settings of that browser for an option to check whether it is the default browser, and turn it off.

## Only some links go past Viareto

- **The link was on a web page.** The browser opens it itself. See [Send links from a web page](/guides/web-pages/).
- **The app opens links in its own window.** Some chat and mail apps do that. Look in the settings of the app for an option such as "Open links in the default browser". Otherwise use the share menu or copy the link.
- **The app lets you choose a browser.** Some apps have a setting of their own for that. Set it to the default browser.

## A click does nothing

- Look at the menu of Viareto. A link may be waiting there as **Show 1 Waiting Link…**.
- A rule may have the destination **Do not open** or **Copy the link**. The menu shows such a link under **Recent Links**, with the rule.
- Press **Send Test Link** on the page Diagnostics. If the test link arrives, the app you clicked in did not send its link.

## The icon is not there

Start Viareto again. Its settings open, and **Show the icon** on the page General brings the icon back.

GNOME shows no icons of apps by itself. There, the same menu is in the title bar of the settings window. The GNOME extension AppIndicator and KStatusNotifierItem Support adds a place for the icon.

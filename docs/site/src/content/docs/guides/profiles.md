---
title: Profiles and private windows
description: Which browsers have profiles and private windows in Viareto, and the permissions they need on a Mac.
---

Viareto treats a browser profile as a place of its own. You can choose it in the picker, as the primary browser, and in a rule. The same goes for a private window. [Open links in a specific Chrome profile](/guides/open-links-in-a-chrome-profile/) shows the steps. This page says what works with which browser.

Open Settings and go to the page Browsers. Turn on the profiles and private windows you want to see in the picker and the menu. Drag them into your order, and give the ones you use most a letter.

![The page Browsers on a Mac with the primary and the alternative browser and the list of browsers, profiles, and private windows.](../../../assets/browsers.webp)

## Which browsers have profiles

| Browser | Profiles | Private window |
| --- | --- | --- |
| Chrome, Edge, Brave, Vivaldi, Chromium | Yes | Yes |
| Firefox, Zen, Floorp, LibreWolf, Waterfox | Yes | Yes |
| Arc, Dia | No | No |
| Safari | On a Mac, only in the edition from viareto.com | The same |
| Opera | No. Links open in Opera without a profile | Yes |

Viareto knows more browsers that are made from Chromium or Firefox. Any other browser opens links without profiles. You can [teach Viareto a browser](/reference/settings-file/#browsers-of-your-own) it does not know.

If a profile is deleted, its links open in the browser without a profile, and a message says so.

## On a Mac: allow access once

macOS protects the folders of other apps. Viareto reads the names and pictures of the profiles there and changes nothing.

**In the edition from the App Store,** the page Browsers has a button for each browser, such as **Allow Google Chrome…**. Press it. macOS shows a panel with the right folder, and you only confirm it.

![The page Browsers in the App Store edition with buttons to allow access to the profiles of Chrome and Firefox.](../../../assets/profiles-ask.webp)

**In the edition from viareto.com,** macOS 27 has a switch for each browser. Press **Files & Folders…** on the page Browsers, click ⓘ next to Viareto, and turn on the browsers you use. If macOS keeps the folder of a browser closed, the page Browsers says so and has the button that leads to the right place.

## App Store edition: the script for other browsers

Apps from the App Store may not start another app with options. Chrome, Chromium, Brave, and Vivaldi open a link in a profile all the same. These need a small script that you allow once:

- profiles of Firefox, Edge, and other browsers,
- private windows,
- new windows and launch arguments.

Press **Add Script…** on the page Browsers and confirm the folder. The script has one command, which starts the browser with the link. It gets the address of the link and sends nothing anywhere. **Show in Finder** leads you to it if you want to read or delete it. Without the script such a link opens in the browser without the profile, and a message says so.

## Safari on a Mac

Safari offers its profiles only in its menu. In the edition from viareto.com, press **Use Safari Menu…** on the page Browsers. macOS then asks you to allow Viareto to use that menu. Start Safari once so that Viareto can read the names.

The edition from the App Store cannot do this. There, links open in Safari without a profile.

## Firefox containers

Viareto can open links in the containers of Firefox with the help of its browser extension. The extension is [not in the store for Firefox yet](/guides/web-pages/#the-browser-extension).

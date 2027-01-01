---
title: Open links in a specific Chrome profile
description: Open links from other apps in the Chrome, Edge, Brave, or Firefox profile you choose, for example your work profile.
---

You have a Chrome profile for work and one for home, and a link from your mail opens in the wrong one. Your computer knows only Chrome as a whole and has no setting for a profile. For Viareto each profile is a place of its own, like a separate browser.

The steps are the same for Edge, Brave, Vivaldi, and Firefox.

## Let Viareto see your profiles

Open Settings and go to the page Browsers. The list has each profile with its name, such as "Chrome (Work)".

On a Mac, the profiles may be missing at first, because macOS protects the folders of other apps:

- **Edition from the App Store:** press the button for Chrome, **Allow Google Chrome…**, and confirm the panel. Profiles of Firefox and Edge also need [a script that you allow once](/guides/profiles/#app-store-edition-the-script-for-other-browsers).
- **Edition from viareto.com:** on macOS 27, press **Files & Folders…**, click ⓘ next to Viareto, and turn on Chrome.

## Send the links of a site to a profile

1. On the page Rules, press **Add…**.
2. Under **Open in**, choose the profile, such as "Chrome (Work)".
3. Press **Add Condition** and type the sites of your company under **Domain**, with a comma between them.
4. Press **Save**.

## Send the links of an app to a profile

Often it is not the site that matters, but where you clicked. In the same editor, press **Add App…** under **Clicked In** and choose the app, such as your work chat. Every link you click there then opens in the profile, whatever site it leads to. [Slack](/guides/slack-links-in-another-browser/) and [Outlook and Teams](/guides/outlook-and-teams-links/) have guides of their own.

## Use one profile for everything else

On the page Browsers, choose the other profile as the **Primary browser**. Links without a rule open there.

To change this at the end of the working day, use a [mode with a schedule](/guides/change-default-browser-by-time/).

## If the link opens in the wrong profile

Look at **Recent Links** in the menu of Viareto. It says which rule decided. [A profile is missing](/help/missing-profile/) helps when the browser opens without the profile.

[Profiles and private windows](/guides/profiles/) lists which browsers work, and what is different for Safari.

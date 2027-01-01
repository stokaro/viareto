---
title: Open Outlook and Teams links in another browser
description: Stop Outlook and Teams from opening links in Edge, and send their links to the browser or profile you choose.
---

On Windows, Outlook and Teams open web links in Microsoft Edge, whatever your default browser is. Microsoft [describes this and the setting for it](https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/message-body/view-emails-and-web-links-in-browser). Change that setting first. Until then no other app gets these links, and Viareto cannot help.

On a Mac, both apps use the default browser. Go straight to [the rule](#choose-a-browser-for-these-links).

## First: let them use the default browser

Change the setting in one of the two apps. Microsoft says that the choice counts for both.

| App | Where the setting is |
| --- | --- |
| New Outlook for Windows | Settings, General, Files and links, "Open hyperlinks from Outlook in" |
| Classic Outlook for Windows | File, Options, Advanced, "File and browser preferences" |
| Teams for Windows | Settings, Files and links, "Link open preference" |

Choose the default browser there.

If you cannot change it, your organization has set a policy. It is called "Choose Which Browser Opens Web Links". Ask your administrator for the value "System default browser".

With that, all links from Outlook and Teams open in your default browser. If this is all you want, you need nothing else.

## Choose a browser for these links

With Viareto the links of these two apps can open somewhere else than your other links.

1. [Install Viareto](/start/install/) and [make it the default browser](/start/default-browser/).
2. On the page Rules of the settings, press **Add…**.
3. Under **Open in**, choose the browser or the profile for work.
4. Under **Clicked In**, press **Add App…** and add Outlook, then Teams. One of them is enough for the rule to match.
5. Press **Save**.

Viareto for Windows is [not released yet](/editions/windows-linux/). On a Mac you can do this with either edition.

## Links from "Safe Links"

Microsoft Defender can put its own address in front of each link in a mail. Viareto takes the real address out, so that your rules can match the site. If your organization wants its check at every click, turn on **Use the destination for the rules only** on the page Links. See [Clean links](/guides/clean-links/).

## Meetings in Teams

Links to a meeting or a chat in Teams open in the Teams app when it is installed. You can change that on the page [Apps](/guides/apps/).

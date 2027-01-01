---
title: Open Outlook and Teams links in another browser
description: Stop Outlook and Teams from opening links in Edge, and send their links to the browser or profile you choose.
systems: [macOS, Windows]
needs: full
---

On Windows, Outlook and Teams open web links in Microsoft Edge, whatever your default browser is. But it's only a setting (Microsoft [describes it](https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/message-body/view-emails-and-web-links-in-browser)). Change it first, because until then no other app gets these links, and Viareto can't help either.

Do you have a Mac? Both apps use the default browser there, so go straight to [the rule](#choose-a-browser-for-these-links).

## First: let them use the default browser

Change the setting in one of the two apps (Microsoft says that the choice counts for both):

| App | Where the setting is |
| --- | --- |
| New Outlook for Windows | Settings, General, Files and links, "Open hyperlinks from Outlook in" |
| Classic Outlook for Windows | File, Options, Advanced, "File and browser preferences" |
| Teams for Windows | Settings, Files and links, "Link open preference" |

Choose the default browser there, and all links from Outlook and Teams open in it. Is that all you wanted? Then you're done.

Is the setting locked? Then your organization has set a policy called "Choose Which Browser Opens Web Links". Ask your administrator for the value "System default browser".

## Choose a browser for these links

With Viareto, the links of these two apps can open somewhere else than your other links:

1. [Install Viareto](/start/install/) and [make it the default browser](/start/default-browser/).
2. On the page Rules of the settings, press **Add…**.
3. Under **Open in**, choose the browser or the profile for work.
4. Under **Clicked In**, press **Add App…** and add Outlook, then Teams. One of them is enough for the rule to match.
5. Press **Save**.

On a Mac this works with [either edition](/editions/mac/).

## Links from "Safe Links"

Microsoft Defender can put its own address in front of each link in a mail. Viareto takes the real address out again, because otherwise no rule could match the site.

But what if your organization wants its check at every click? Turn on **Use the destination for the rules only** on the page Links: the rules still see the real address, and the browser opens the link as it came ([more about this](/guides/clean-links/)).

## Meetings in Teams

Links to a meeting or a chat in Teams open in the Teams app when it's installed, unless you change that on the page [Apps](/guides/apps/).

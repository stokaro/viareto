---
title: Open Slack links in the browser you choose
description: Open links that you click in Slack in another browser or in your work profile, and leave all other links alone.
systems: [macOS, Windows, Linux]
needs: full
---

The Slack app hands web links to your default browser. If that's your private one, every link from your colleagues ends up between your own tabs. A rule for the app changes that:

1. [Install Viareto](/start/install/) and [make it the default browser](/start/default-browser/).
2. On the page Rules of the settings, press **Add…**.
3. Under **Open in**, choose the browser or the profile for work, such as "Chrome (Work)".
4. Under **Clicked In**, press **Add App…** and choose Slack. The rule needs no condition.
5. Press **Save**.

Click a link in Slack, and it opens in the browser of the rule. Links in other apps open as before.

On a Mac and on Windows, your system tells Viareto that the click was in Slack. On Linux it often doesn't, so turn on **Also when Viareto only guesses the app** if the editor offers it.

## Only some links from Slack

Add a condition beside the app, for example the **Domain** `figma.com`. The rule then counts only for links to this site, and only when you click them in Slack. Put a rule like this above the general one, because [the first rule that matches decides](/guides/rules/#the-order-decides).

## Slack in the browser

Do you use Slack in a tab? Then your browser opens the links itself, and no other app gets to see them. Use the desktop app, or [send the link from the page](/guides/web-pages/).

## Links that lead to Slack

The other direction works without a rule: a link to a channel or a message in one of your workspaces opens in the Slack app. [Open links in desktop apps](/guides/apps/#slack-with-several-workspaces) has the details.

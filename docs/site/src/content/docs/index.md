---
title: 'Viareto: a browser picker for Mac, Windows, and Linux'
description: How the browser picker Viareto decides where a clicked link opens, and where to start.
---

Viareto is a browser picker: it opens each link you click in the browser, browser profile, or app you chose for it. If you want to decide yourself, it asks.

You make Viareto the default browser. When you then click a link in a mail, a chat, or a document, your computer hands the link to Viareto, and Viareto passes it on.

Viareto does not show web pages and does not replace your browsers.

| You click | For example, it opens in |
| --- | --- |
| A link to the team wiki | Chrome, in the Work profile |
| A link in the family chat | Safari |
| An invitation to a Zoom meeting | The Zoom app |
| A link to your bank | A private window of Firefox |
| Anything else | Your primary browser, or Viareto asks |

## How a link finds its place

1. If you hold the key for the alternative browser, the link opens there.
2. Otherwise Viareto looks at your [rules](/guides/rules/) from the top. The first rule that matches decides.
3. If no rule matches and the link belongs to a service such as Zoom or Slack, it opens in [the app of that service](/guides/apps/), when the app is installed.
4. Every other link opens in your primary browser. The primary browser can also be [the picker](/guides/choose-a-browser-for-each-link/), which asks you each time.

If a browser or an app cannot be used, the link still opens in the primary browser, and a message says why.

## Links on a web page

A browser opens the links on its own pages itself, so Viareto never sees those clicks. [Send links from a web page](/guides/web-pages/) shows what you can do when such a link belongs somewhere else.

## Where to go next

- [Get and install Viareto](/start/install/)
- [Open links in different browsers](/guides/open-links-in-different-browsers/)
- [Open links in a specific Chrome profile](/guides/open-links-in-a-chrome-profile/)
- [Choose a browser each time you click a link](/guides/choose-a-browser-for-each-link/)
- [Questions and answers](/help/questions/)

[viareto.com](https://viareto.com/) has a demo that runs in your browser.

This documentation describes the latest version.

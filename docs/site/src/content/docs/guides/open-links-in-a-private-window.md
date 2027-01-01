---
title: Open links in a private window
description: Open certain links in an incognito or private window of Chrome, Edge, Firefox, or Brave, without a right click.
systems: [macOS, Windows, Linux]
needs: full
---

Some links you'd rather open in a private window: your bank, a second account of the same service, or a shop that remembers too much. Browsers offer that in the menu of a right click, but only for links on their own pages. And a link in a mail? It opens in a normal tab.

In Viareto a private window is a place like any other, so you can pick it in the picker or name it in a rule.

## Show the private windows

Open Settings and go to the page Browsers. The list has an entry such as "Firefox (private window)" for each browser that can do it: Chrome, Edge, Brave, Vivaldi, Opera, Firefox, and [some more](/reference/browsers/). Turn on the ones you want.

For Safari you need the Mac edition from viareto.com.

:::note
The Mac edition from the App Store needs [a script that you allow once](/guides/profiles/#app-store-edition-the-script-for-other-browsers) for private windows.
:::

## Always use it for a site

1. On the page Rules, press **Add…**.
2. Under **Open in**, choose the private window.
3. Press **Add Condition** and type the site, such as `bank.example`.
4. Press **Save**.

## Or decide at the click

Choose a private window as the **Alternative browser** on the page Browsers. From then on one key is all it takes: hold it while you click.

## What a private window does

The browser forgets the visit when you close the window, and the site doesn't see the accounts from your normal windows. But it still sees your IP address, and your employer or provider still sees the connection.

Viareto does its part too: it keeps these links out of its [history](/guides/history/) and out of **Recent Links**.

Can you have a private window in a certain profile? No, that's up to the browser.

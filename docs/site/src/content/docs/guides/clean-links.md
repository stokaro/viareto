---
title: Clean links
description: Remove tracking parameters, skip redirect pages, and follow shortened links before a link opens.
---

Viareto can tidy a link before it opens. Your rules then see the clean link. The options are on the page Links of the settings.

![The page Links of the settings on a Mac.](../../../assets/links.webp)

| Option | What it does |
| --- | --- |
| **Remove tracking parameters** | Takes parts such as `utm_source=newsletter` out of the address. They tell a site where you came from. The page opens without them |
| **Take links out of redirect pages** | Mail services and chats often put their own page in front of a link. Viareto opens the real address. It needs no network for that |
| **Use the destination for the rules only** | The rules see the real address, but the browser gets the link as it came. Choose this when your organization wants its service to check each link |
| **Follow shortened links** | Asks a service such as bit.ly where the link leads, so that your rules can match the real site |
| **Prefer HTTPS** | Opens `http` links with encryption. It applies to links that no rule handles, and not to local addresses |

Following shortened links is the only time Viareto itself uses the network to open a link. The service sees the short link and your IP address, as it would from a browser. Your company may have a shortening service of its own. Add it under **More shortening services**.

:::tip
Some mail protection services check a link when their redirect page opens. If Viareto takes the link out of the page, this check does not happen. If your organization needs it, turn on **Use the destination for the rules only**.
:::

## Links that you copy

Three more options change a link when you copy it. They are off at first, and Viareto looks at the clipboard only while one of them is on:

- **Remove tracking parameters from copied links**
- **Copy mail addresses without “mailto:”**
- **Make copied music links work in every service** turns a link to a song or an album into a link to song.link, a site of another company. Viareto sends nothing there itself.

Viareto does not touch what a password manager marks as secret.

## Clean a link yourself

With your own [script](/guides/scripts/) you can change links in other ways. In a terminal, [`viareto-cli clean`](/reference/command-line/) prints a link without its tracking parameters.

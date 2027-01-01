---
title: Change links with a script
description: Rewrite a link with a few lines of JavaScript, for every link or for one rule.
---

A script changes a link before it opens. It is a few lines of JavaScript. You need one only for changes that the [options for clean links](/guides/clean-links/) do not cover.

There are two places for a script:

- **For every link:** on the page Links of the settings, press **Write Script…**. The script runs before the rules, so your rules see the changed link.
- **For one rule:** in the editor of the rule. The script runs after the rule has matched.

## Examples

Open the same page on your test site:

```js
if ($.url.hostname === 'www.example.com') {
  $.url.hostname = 'test.example.com'
}
```

Mark links that come from one app:

```js
if ($.sourceApp?.id === 'com.example.mail') {
  $.url.searchParams.set('from', 'mail')
}
```

Open tickets in a desktop app that has links of its own:

```js
if (!$.url.pathname.startsWith('/ticket/')) return
$.url.setAnyProtocol('tickets')
```

[Script objects](/reference/scripts/) lists everything a script can use.

## Try it before you save

Type an address under **Test link** and press **Run**. You see the changed address, or the line where the script failed, and everything the script wrote with `console.log()`. Nothing opens.

![The script editor on a Mac with a short script, a test link, and the changed address.](../../../assets/script.webp)

## If a script fails

The link opens as it was before the script, and a message says why. A script has half a second. It cannot read files, use the network, or start programs.

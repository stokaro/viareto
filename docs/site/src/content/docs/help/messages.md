---
title: Messages and what they mean
description: The notices and messages of Viareto about links, browsers, and rules, and what you can do about each.
systems: [macOS, Windows, Linux]
---

When something didn't go as you wanted, Viareto says so in a notice or in its menu. Here's what the messages mean. The words in them that change, such as the name of a browser, are only examples.

## About a link

| Message | What happened | What you can do |
| --- | --- | --- |
| **Opened in Firefox** | A rule or a service decided. You see this when you asked for [such notices](/guides/history/#notices) | Nothing, or **Open Elsewhere…** |
| **Opened in Firefox instead** | The place you chose couldn't be used, so the link opened in another one | Read the second line. It names the reason |
| **A rule kept a link closed** | A rule has the destination **Do not open** | **Edit Rule…** leads to the rule |
| **A rule copied a link** | A rule has the destination **Copy the link**. The link is on the clipboard | Paste it where you need it |
| **A link did not open** | No browser could be started | Look at the page Diagnostics |

## Why a place couldn't be used

| Message | Reason | What you can do |
| --- | --- | --- |
| "it is not installed" | The browser or app of the rule is gone | Install it again, or choose another place |
| "The profile Work of Chrome does not exist" | The profile was deleted or renamed in the browser | Choose the profile once more in the rule |
| "it cannot open a private window for a link" | This browser has no way to do it | Choose another browser. [The list](/reference/browsers/) says which ones can |
| "it is a link router, and the link would come back" | The rule names an app like Viareto | Choose a browser |
| "it has no destination on this system" | The rule comes from a computer with another system | Open it and choose a browser for this one |
| "they were not confirmed in the rule editor" | The rule comes from a file and wants to start something | Open it, look at it, and allow it |

## About the default browser

**Viareto is no longer the default browser** appears when another browser has taken the place. **Some links do not come to Viareto any more** says that only a part of them goes elsewhere.

Press **Make Default…** to change it back. If you meant to change it, press **Do Not Warn Me**. The dot on the icon goes away too.

## About settings from another computer

If you [share your settings](/guides/several-computers/), Viareto tells you when the same rule was changed on two computers. The later change counts, and the other one is the rule below it, switched off. Delete the one you don't need.

## You see no notices at all

Your system may keep them back. Look in its settings for notices, and check that Viareto may send them and that no Focus or "Do not disturb" is on. The row **Say where a link went** on the page General also says when the system shows none.

The menu has the last five links under **Recent Links** in any case.

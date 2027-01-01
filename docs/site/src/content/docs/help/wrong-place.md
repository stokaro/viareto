---
title: A link opens in the wrong place
description: Find the rule or setting that decided, and correct it.
---

## See what decided

Open the menu of Viareto and look under **Recent Links**. Each of your last links has the reason why it opened where it did. From there you can open it somewhere else, or go to the rule.

For every step, open **Log** in the menu and click the link again. The log shows the address as it arrived, what was removed from it, and which rule matched. It works only while its window is open and is not written to a file.

![The log on a Mac. A link arrived with a tracking parameter, was cleaned, and matched the rule Work wiki.](../../../assets/log.webp)

## My rule does not match

Open the rule and put the address into **Try a link**. The line below says which condition fits or why none does. The usual reasons are:

- **An earlier rule takes the link.** The first match decides. Move your rule up, or press **Move Above It** when the editor offers it.
- **The address has `https://` or `www.` in it.** Leave both out. The editor offers the corrected text.
- **Exact host instead of Domain.** Only **Domain** includes addresses such as `docs.example.com`.
- **The app is a guess.** If the rule names an app and your system does not say where you clicked, the rule does not match. Turn on **Also when Viareto only guesses the app**.
- **The link looked different when it arrived.** Viareto first takes links out of redirect pages and removes tracking parameters. A rule for the redirect page therefore gets nothing. Look at the address in the log.
- **The rule belongs to another mode.** See [Change the default browser by time of day or Focus](/guides/change-default-browser-by-time/).
- **You held a key.** The key for the alternative browser wins over every rule.
- **You are in free mode.** Your own rules then pause. See [Free mode and the full version](/editions/free-mode/).

## The link opens in an app and not in the browser

Viareto knows the links of many [services](/guides/apps/). On the page Apps of the settings, choose a browser for this service, or no special treatment. A rule for the site also comes before the app.

## The link opens in a browser without the profile

See [A profile is missing](/help/missing-profile/).

## The link opens in the primary browser with a message

The place that the rule names was not available: the browser was removed, the profile was deleted, or the app did not start. The message says which. Choose another place in the rule.

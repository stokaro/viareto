---
title: Rule examples
description: Rules for work sites, a bank, pull requests, a test server, and more, ready to take over and adapt.
systems: [macOS, Windows, Linux]
needs: full
---

Press **Add…** on the page Rules, copy the values from an example, and put in your own sites. Not sure whether it fits? **Try a link** at the end of the editor tells you before you save.

## Work sites in the work profile

| In the editor | Value |
| --- | --- |
| **Open in** | Chrome (Work) |
| **Domain** | `example.com, intranet.example, tickets.example` |

One condition takes several sites, with a comma between them. Each includes everything below it, so `docs.example.com` matches too.

## Your company on GitHub, the rest as usual

| In the editor | Value |
| --- | --- |
| **Open in** | Chrome (Work) |
| **Start of the link** | `github.com/your-company/` |

Only the repositories of your company open in the work profile. Your own ones stay in your primary browser.

## The bank in a private window

| In the editor | Value |
| --- | --- |
| **Open in** | Firefox (private window) |
| **Domain** | `bank.example` |

More about this: [Open links in a private window](/guides/open-links-in-a-private-window/).

## Your test server in the browser for development

| In the editor | Value |
| --- | --- |
| **Open in** | Firefox Developer Edition |
| **Domain** | `localhost, 127.0.0.1` |

`localhost` matches every port. If you mean only one, write it: `localhost:3000`.

## Everything you click in a terminal

| In the editor | Value |
| --- | --- |
| **Open in** | The browser where you develop |
| **Clicked In** | Your terminal |
| **Also when Viareto only guesses the app** | On |

The rule needs no condition. Systems rarely name the terminal as the source of a link, which is why the guess has to count.

## A shop in every country

| In the editor | Value |
| --- | --- |
| **Open in** | The browser where you're signed in |
| **Site in any country** | `amazon` |

This matches `amazon.com`, `amazon.de`, and `amazon.co.uk` in one go.

## Tickets by their number

| In the editor | Value |
| --- | --- |
| **Open in** | Chrome (Work) |
| **Regular expression** | `^tracker\.example/browse/[A-Z]+-\d+` |

`tracker.example/browse/WEB-42` matches, and the start page of the tracker doesn't. Write the expression without `https://`, because Viareto compares links without it.

## A site, but not one part of it

| In the editor | Value |
| --- | --- |
| **Open in** | Chrome (Work) |
| **Domain** | `example.com` |
| **Exceptions**, **Domain** | `status.example.com` |

The exception wins, and the link goes on to the next rule.

## Ask only when it's unclear

| In the editor | Value |
| --- | --- |
| **Open in** | **Ask with a short list**, with two profiles |
| **Domain** | `docs.google.com, drive.google.com` |

Nobody can tell from the address of a document which of your accounts may open it. So this rule asks, but offers only the two profiles that make sense.

## A site that should stay closed

| In the editor | Value |
| --- | --- |
| **Open in** | **Do not open** |
| **Domain** | `time-sink.example` |

Put this rule at the top. A notice says that the rule kept the link closed, and from there you can still open it.

## Reports on your computer

| In the editor | Value |
| --- | --- |
| **Open in** | The browser that prints best |
| **Start of the link** | `/Users/me/Reports/` |

A web page in a folder is a link too. On Windows, write the folder as `C:\Users\me\Reports\`.

## Save your rules

**Export…** writes them to a file, for a backup or for a colleague. [Use several computers](/guides/several-computers/) keeps them in step.

# How Viareto handles data

Read the [Mac App Store Privacy Policy](https://viareto.com/app-store/privacy) for the store edition or the [Privacy Policy](https://viareto.com/privacy) for other editions. Both explain your rights and how to contact us.

This page is the technical reference for the app.

Viareto sees every link that you click. This page says what it does with them, what it stores and what leaves your computer.

On macOS 27, you can allow access to individual browsers in System Settings > Privacy & Security > Files & Folders. Click ⓘ next to Viareto and turn on only the browsers you want. macOS grants access to the selected folders. Viareto reads profile names, pictures and Firefox containers. You can open a browser without choosing a profile if you leave access off. [Safari](interface.md#profiles-of-safari) uses a separate permission for its menu.

While the Viareto menu is open on Mac, Viareto listens for a mouse button press in another app so it can close the menu. It ignores the contents of the event. The listener receives no keystrokes and goes away when the menu closes.

## What leaves your computer

Viareto routes links on your computer. It requires no account, has no telemetry or crash service and sends no links, rules, history or settings to a licensing service.

It makes one kind of network request on its own while links open: when a link is from a shortening service such as bit.ly, Viareto asks that service where the link leads. The service sees the short link and your IP address, as it would when a browser opened the link. The request has no cookies and nothing that identifies Viareto or you. "Follow shortened links" on the page Links turns it off.

Only the edition from the website looks for [new versions](#updates-of-the-edition-from-the-website). The stores and the package managers update the other editions.

The edition from the Mac App Store also [asks the store for its price](#the-purchase-in-the-mac-app-store) while you look at the settings without a purchase.

Other things leave your computer only because you ask for them:

- A link that you click opens in a browser or an app, which loads it.
- "Send Feedback" opens the project’s issue form on GitHub. "Privacy" opens the policy for your edition on viareto.com. Both use the usual link routing.
- [A folder for several computers](settings.md#several-computers) is kept in step by a tool of yours. Your rules and settings go where that tool sends them.
- A copied link to a song can become a link to song.link, when you turn that on. Viareto sends that site nothing; whoever opens the link visits it.

## What stays on your computer

| What | Where | When it goes |
| --- | --- | --- |
| Your settings and rules | [The settings file](settings.md#locations) | With "Delete Everything" |
| Permission to reuse a shared settings folder in the sandboxed Mac application | The local [`shared.json`](settings.md#several-computers) only. The permission stays out of exports and the shared folder | Stopping sharing removes the active file. "Delete Everything" also removes local copies left by a damaged file or an interrupted write |
| Permission to read the folder of a browser in the sandboxed Mac application | `access.json`, only after "Allow…" on the page Browsers. Viareto reads the names and pictures of the profiles there and writes nothing | With "Delete Everything" |
| The script that starts browsers for the sandboxed Mac application | `~/Library/Application Scripts/com.stokaro.viareto/viareto-open`, only after "Add Script…" on the page Browsers. [It gets the address of a link](decisions/mac-browser-profiles.md#the-script) that needs a profile, a private window or launch arguments, passes it to the browser and stores nothing | When you delete it in the Finder. "Delete Everything" cannot |
| A link for a browser profile in the sandboxed Mac application | A file in the temporary folder of the container, which [tells the browser the profile](decisions/mac-browser-profiles.md) | After ten minutes, or with the next start of Viareto after that |
| The last 100 links | `history.json`, only while "Keep a history of opened links" is on. Links in private windows are left out | With "Clear History…" or "Delete Everything" |
| The last choice for a site | `memory.json`, only while "Mark the last choice for a site" is on | When you turn it off, or with the history |
| Links that wait for your answer | `waiting.json` | When you have answered |
| The names of the profiles in the menu of Safari | `safari.json`, only on macOS and only after "Use Safari Menu…" on the page Browsers | With "Delete Everything" |
| A note about a crash | `crash.json`, see below | With "Delete Everything" |

On macOS and Linux only your account can read these files. The log shows links while its window is open and is never written to a file.

The [browser extension](browser-extension.md) reads no page. For the sites that you name, it hands the address of a clicked link to Viareto on the same computer.

The sandboxed Mac application keeps a panel's temporary permission only while processing the selection. This includes reading or writing a rules file, identifying an application and checking a shared folder. It releases access when the operation finishes or is canceled. The saved permissions for a [shared folder](settings.md#several-computers) and for the folder of a browser are separate.

The [Mac sandbox build](development.md#try-the-macos-sandbox) has permission for [outgoing connections](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.network.client) to expand short links and [files you choose](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.files.user-selected.read-write) for import and export. It has no entitlement for incoming network connections. It reads browser profiles only in folders that you choose. It skips Slack workspace files and reading other applications' window titles.

## The purchase in the Mac App Store

The [edition from the Mac App Store](interface.md#free-mode) has a trial and a purchase. macOS handles both for it, with your Apple Account. Viareto gives the store the names of its two products and nothing else: no link, no browser and no setting. It asks for the price when you open the settings without a purchase, and sends a request only after you press a button in General. What Apple does with a purchase is in [its privacy policy](https://www.apple.com/legal/privacy/).

Viareto gets back whether the account has the purchase and when the trial began. It keeps these two dates in its preferences on this computer, so that a link can open before the store has answered. They are no part of the settings, of an export or of a shared folder. "Delete Everything" leaves them, because it must not cost you a purchase. Removing the container `~/Library/Containers/com.stokaro.viareto` removes them, and the store has the purchase all the same.

## The purchase on the website

In the direct Mac edition, "Start 14-Day Free Trial" saves the start date in your Mac preferences. The trial works offline without an account or a card. The date stays on this Mac, outside settings exports and shared folders.

"Buy Online…" opens a fixed checkout page in your browser. The page uses Paddle for prices and payment. Viareto sends no browser choices, links or settings with the request. The order service checks the transaction with Paddle, records the transaction and customer IDs, product, price, verification key, random license ID and delivery status, and uses Resend to email your key. The license contains the random ID. Your email address and Paddle transaction ID stay out of the license.

"Paste License Key" reads text from your clipboard when you press the button. The app verifies the key locally and keeps it in your Mac preferences outside settings exports and shared folders. It checks the saved key at startup without contacting a server. Keep your email and key private.

## The report

"Show Report…" on the page Advanced, or `viareto-cli report`, writes a text for somebody who helps you with a problem. You read it before you copy it, and Viareto does not send it.

It has:

- the version of Viareto, of the system and of the desktop,
- whether Viareto is the default browser and starts at login,
- the installed browsers that Viareto knows, by their identities, with the number of their profiles,
- which options are on, and what kind of destination the primary and the alternative browser are,
- how many rules, modes and other entries there are,
- what each of the checks on the page Diagnostics came to: passed, failed or unknown,
- the last crash, as below.

It has no link, no rule, no history, no name of a profile, a rule, a mode or an organization, no text that you have typed and no path. A test fills all of them with one word and looks for it in the report.

## A crash

When Viareto makes a mistake that it cannot handle, it writes a note to `crash.json`: the version, the time and the line of its source code. A build that still has the names of Viareto's functions in it, such as one of your own, adds those on the way there; the packages have none. The message of the mistake is not in it, because it could have a link in it. The next start tells you once, and the report has the note.

A crash in a library of the system ends the program without such a note. macOS, Windows and most Linux desktops keep reports of their own about that. Whether these are sent is your choice in the settings of the system.

## Updates of the edition from the website

This edition asks on a later start whether it may look for a new version by itself. If you agree, it reads one file from viareto.com once a day. Without your answer it asks for nothing. "Check for updates automatically" on the page General changes this at any time, and "Check Now…" looks once.

viareto.com sees your IP address, the versions of Viareto and of its updater, and the language preference of macOS, which are in the request. There is no identifier, no cookie and nothing about your Mac, links, rules or license. When there is a new version, Viareto reads what has changed from viareto.com. It gets the new version from GitHub after you press "Install Update".

Viareto keeps your answer and the time of the last check in its preferences on this Mac.

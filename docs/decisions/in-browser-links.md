# Decision: links that are clicked inside a browser

Status: decided on 26 December 2026 for [#52](https://github.com/stokaro/viareto/issues/52), after a trial with five small extensions in Chromium 156 and Firefox ESR 153. [#233](https://github.com/stokaro/viareto/issues/233) builds it. [The page about the extension](../browser-extension.md#links-that-are-clicked-on-a-page) describes it.

## Question

The system asks its default browser only for links from other apps. A link on a page never leaves its browser, so Viareto does not see it. Can the extension of Viareto send the links to some sites through Viareto, without an action for each click, and within the rules of the stores?

## Decision

Yes, in Chromium browsers and Firefox, as an option that is off by default. Not in Safari for now.

- **The user names the sites.** The extension gets the permission of the browser for these sites and for no others. It never reads a page.
- **Chromium.** A rule of `declarativeNetRequest` leads a navigation to a named site to a page of the extension. That page asks Viareto.
- **Firefox.** A listener of `webRequest` holds the navigation while it asks Viareto, and lets it go on or cancels it.
- **The question** goes through native messaging: the browser starts a small program, which asks the running application. The answer is "stay" or "taken". No answer in two seconds means "stay", and so does everything that fails. A link can wait, but it cannot get lost.
- **Private windows** are left alone. (The extension declares `"incognito": "split"` in Chromium, so that its button still works there. A page of the extension opens in a private window only then.)
- **Loops.** Viareto answers "stay" when the destination is the browser and the profile that ask, and for a link that it has opened in this browser itself a moment ago.

```mermaid
flowchart LR
  C[Click on a link to a named site] --> X[Extension holds it]
  X --> P[Program that the browser starts]
  P --> V[Viareto: the rules, the picker]
  V -- taken --> O[Opens elsewhere, the tab keeps its page]
  V -- stay --> S[The page opens in its tab]
  X -. no answer, no program .-> S
```

## Ways to notice the click

All of them were driven with real mouse events, two local sites and a program that answered by the path of the link. "Asked first" means that the server of the site got no request before the answer.

| | Rule and hand-over page | Navigation event | Click handler in the page | Listener in Firefox |
| --- | --- | --- | --- | --- |
| Permissions | the named sites, `declarativeNetRequestWithHostAccess` (no warning), native messaging | `webNavigation`: "Read your browsing history" | every site, because the click is on another page | the named sites, `webRequest`, `webRequestBlocking`, native messaging |
| Can read pages | only of the named sites, and does not | no | yes, all of them | only of the named sites, and does not |
| Click, middle click, with Control or Shift, `target=_blank`, `noopener` | yes | yes | yes | yes |
| `window.open`, a script that changes the address, a form with GET | yes | yes | no | yes |
| Redirect by a server | yes | no | no | yes |
| Asked first | yes | no, the site gets the request, and a form with POST is sent and then taken away | yes | yes |
| Form with POST | stays, untouched | see above | stays | stays, untouched |
| Page that a service worker delivers | not seen, opens in its tab | yes | yes | yes |
| Address bar | goes to Viareto too | the same | no | stays |
| Link from another app, also from Viareto | goes to Viareto too | not tried | no | stays |
| Tab that is left over | none | one for a link that comes from outside of a page | none | none, with the care below |
| No answer | opens after two seconds | opens | the click does nothing | opens after two seconds |
| Program is missing | opens at once | not tried | not tried | opens at once |

- A redirect of the rule straight to `viareto:` is accepted by Chromium too. It leaves an empty tab for every link that opens in a new one, and the browser asks the user whether it may open the app. Nothing can answer "stay".
- Chromium counts a navigation without a page behind it as one from a third party. So the rule cannot leave the address bar and links from other apps alone. Firefox says where a navigation came from.
- The hand-over page goes back when its tab has a history, and closes the tab otherwise. It marks its entry in the history, so that the button Forward does not ask again.
- Firefox does not tell the address of a tab without a permission. A new tab is known by its birth: it has loaded nothing yet, or another tab opened it less than 1.5 seconds ago.
- Fragments, plus signs and percent-encoded characters arrived unchanged in all of them.
- A site with a service worker answers a navigation inside the browser, before the rules of Chromium see it. Large web apps have one after the first visit. The permission `webNavigation` would show these too, for the price of its warning. It is not worth it at first.

## Ways to hand the link over

| | Native messaging | `viareto:` |
| --- | --- | --- |
| Question of the browser | none, a warning at the installation: "Communicate with cooperating native applications" | for each link, unless the user or a policy allows it for good |
| Answer | yes | none |
| Needs | a manifest for each browser | nothing |
| Browser from Snap or Flatpak | see below | works |

The button and the context menu keep `viareto:`. They need no answer.

| Browser | macOS, below `~/Library/Application Support` | Windows, below `HKCU\SOFTWARE` | Linux |
| --- | --- | --- | --- |
| Chrome | `Google/Chrome/NativeMessagingHosts` | `Google\Chrome\NativeMessagingHosts` | `~/.config/google-chrome/NativeMessagingHosts` |
| Chromium | `Chromium/NativeMessagingHosts` | `Chromium\NativeMessagingHosts`, which only the documentation of Edge names | `~/.config/chromium/NativeMessagingHosts` |
| Edge | `Microsoft Edge/NativeMessagingHosts` | `Microsoft\Edge\NativeMessagingHosts`, then those of Chromium and Chrome | `~/.config/microsoft-edge/NativeMessagingHosts` |
| Firefox | `Mozilla/NativeMessagingHosts` | `Mozilla\NativeMessagingHosts` | `~/.mozilla/native-messaging-hosts` |

These are from the documentation. The folders of Chromium and Firefox on Linux were tried; the others and the ones of the relatives of these browsers have to be tried when it is built.

A browser from Snap or Flatpak cannot start a program of the system. The Firefox of Ubuntu can, through a portal and with a permission of the user. A proposal for a general portal was closed without being merged. Viareto has to say that for each such browser.

## Delay

The time from a script that opens a link until the server has the request, 20 links for each number, on a busy machine:

| | Without the extension | Named site, answer "stay" | Any other site |
| --- | --- | --- | --- |
| Chromium | 23 to 30 ms | 35 to 76 ms, the first ones up to 750 ms while the extension wakes up | 18 to 30 ms |
| Firefox | 16 ms | 98 to 141 ms | 21 to 35 ms |

The program was started for each link. One that stays connected saves the start, and keeps a process for each browser. Start with one start for each link, and measure again with the real program.

## The stores

- **Chrome Web Store.** Addresses that the user visits are user data, also when they stay on the computer. The listing needs a privacy policy and a description of what is handed over and why. The policy allows browsing activity only for a feature that the user sees, and wants a single purpose: "opens links where your rules say" is one. An extension without access to all sites avoids the longer review.
- **Firefox Add-ons.** The rules about data also hold for a native application. The extension has to declare `browsingActivity` in `data_collection_permissions`, and Firefox from 140 on asks the user. As an optional entry it is asked for only when the user turns the option on. The extension declares "none" today, and the button sends an address only on a click.
- **Safari.** A redirect to a page of the extension with a part of the address is blocked, and the bug is open. Native messages reach only the app that contains the extension. The button and the context menu stay the way there.
- An administrator can allow the program with `NativeMessagingAllowlist`, and `viareto:` without a question with `AutoLaunchProtocolsFromOrigins`.

## Criteria

| Wanted | Result |
| --- | --- |
| Reads no page | yes |
| Acts only on sites that the user has named | yes, the browser enforces it |
| Never loses a navigation | yes, also without the program and without an answer |
| Leaves no empty tab | yes |
| Passes the rules of the stores | as far as their texts say. No store has seen it |
| A browser family that cannot is named | Safari in the ledger and in the settings |

## Not tried

Chrome, Edge, Brave and Vivaldi themselves; macOS and Windows; private windows; an extension from a store; several profiles; a list with thousands of sites; the question of the picker, which can take longer than two seconds. While it asks, the application has to say so, and the extension waits.

## Sources

- Rules and their permissions: <https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest>, <https://developer.chrome.com/docs/extensions/reference/permissions-list>
- Service workers and the rules: <https://groups.google.com/a/chromium.org/g/chromium-extensions/c/K2DtYbwtCAA>
- The listener of Firefox: <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/API/webRequest/onBeforeRequest>
- Native messaging: <https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging>, <https://developer.mozilla.org/en-US/docs/Mozilla/Add-ons/WebExtensions/Native_manifests>, <https://learn.microsoft.com/en-us/microsoft-edge/extensions/developer-guide/native-messaging>
- Snap and Flatpak: <https://github.com/keepassxreboot/keepassxc-browser/wiki/Troubleshooting-guide>, <https://github.com/flatpak/xdg-desktop-portal/pull/705>
- The rules of the stores: <https://developer.chrome.com/docs/webstore/program-policies/user-data-faq>, <https://extensionworkshop.com/documentation/publish/add-on-policies/>, <https://extensionworkshop.com/documentation/develop/firefox-builtin-data-consent/>
- Safari: <https://bugs.webkit.org/show_bug.cgi?id=256054>

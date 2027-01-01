# The browser extension

A browser opens the links on its pages itself, so Viareto never sees them. The extension in `extensions/browser` sends the page or a link to Viareto, which then opens it where the rules say.

| | What it sends |
| --- | --- |
| The button in the toolbar | The page in the current tab |
| "Open Page with Viareto" in the context menu | The page |
| "Open Link with Viareto" in the context menu | The link below the pointer |

A page in the reader mode or in the view of its source is sent with the address of the page itself. A page that only this browser can show, such as its settings, is not sent. The button then has a mark until the tab shows another page. The tab keeps its page in every case.

## Permissions

The extension reads no page. It has these permissions:

- `activeTab` gives it the address of the tab when the user clicks the button.
- `contextMenus` adds the two commands. The browser hands over the address with the click.
- `storage` keeps the number of the profile, see [below](#links-that-are-clicked-on-a-page), and nothing else.
- `declarativeNetRequestWithHostAccess` in Chromium, `webRequest` and `webRequestBlocking` in Firefox hold a link to a named site. They show nothing without the next two.
- The user gives the rest with the list of sites: `nativeMessaging`, and the permission for each site.
- `cookies` comes with "Open links in containers", in Firefox only. Without it an extension cannot choose the container of a tab. The extension reads no cookies.

It sends nothing over the network. The address goes to Viareto on the same computer as a [`viareto:` link](url-scheme.md), with `from=extension`.

The browser asks whether the extension may open Viareto. The question has a box to remember the answer.

## Links that are clicked on a page

A browser opens the links on its pages itself. The extension can ask Viareto first, for the sites that the user names. This is off at first, and it needs two steps:

1. The option "Answer the browser extension" on the page Links of the settings, `links.extension` in the [settings file](settings.md#format). Viareto then tells each installed browser which program answers.
2. The options of the extension, with the list of sites. The page proposes the sites that the rules of Viareto send to another place than this browser. The browser asks for the permission for each site. The list is the list of these permissions, so it is also right when the user takes one away in the browser.

A click, a click with a key or the middle button, a new window, a redirect by a server and a form that only asks for a page: whatever leads to one of these sites goes to Viareto, and the [rules](rules.md) decide. Their channel is `page`, and the browser is the source app.

| Viareto says | What happens |
| --- | --- |
| The link belongs elsewhere | It opens there. The tab keeps its page, and a tab that was new closes |
| It belongs in this browser | The page opens in its tab. A cleaned or unwrapped link opens in its new form |
| The picker asks | The tab waits. The choice of this browser opens the page in its tab, and Escape leaves the tab as it was |
| Nothing for two seconds, or Viareto is not there | The page opens in its tab |

Without the running application the program decides by the rules. Then nobody can be asked, and a link for the picker stays in its tab.

```mermaid
sequenceDiagram
    participant P as Page
    participant X as Extension
    participant C as viareto-cli
    participant V as Viareto
    P->>X: a click on a link to a named site
    X->>C: { "ask": "link", "link": "…", "until": … }
    Note over X,C: the browser starts the program
    C->>V: the question, with the browser that asks
    V-->>C: "wait", while the picker is open
    V->>C: "stay" with the link, or "leave"
    C->>X: the answer
    X->>P: opens the link here, or leaves the tab alone
```

- **Profiles.** A browser does not say which profile asks. The extension makes up a number for each one, and Viareto learns whose it is when it opens a link in a profile and the extension there tells about it. Until then a link for a profile of the same browser opens in a new tab, also when it was clicked there.
- **Not twice.** The question says until when the page waits. A program that starts later than that opens nothing, because the page does it. When Viareto needs longer, it says so in time, and the page waits for the last word. A double click is one question.
- **Pages that lead on by themselves.** Such a page does it again when its tab comes back. When the same link has left a tab twice within a minute, the tab opens it the third time. The same goes for more than ten links in ten seconds.
- **No circles.** A link that Viareto has sent to a browser stays there, although Chromium lets the extension ask about it. `viareto-cli open` and automations do not tell the application what they open. Their links to a named site are asked about in Chromium.
- **Service workers.** Some sites bring a program of their own that delivers pages after the first visit. Chromium does not show such a navigation to the extension, and the page opens in its tab.
- **Private windows** keep their links.
- **Other pages.** Any page can lead to the page of the extension that asks, with any address. The extension takes only addresses on the named sites from there, and only those of `http` and `https`.
- **Snap and Flatpak.** Such a browser cannot start a program of the system. The page Diagnostics names it.
- **Wayland.** A browser does not tell the extension the [token of the click](reference/platforms.md#the-token-of-a-click). When a rule decides, a browser that runs already opens the link, but on most desktops it stays behind the window with the page. After the picker it comes to the front.
- **Safari** has no part in this. [The decision](decisions/in-browser-links.md) says why, and what was tried.

### The program

The browser starts `viareto-cli`, which talks over standard input and output, each message in JSON with its length before it. The file that names it is `com.stokaro.viareto.json`:

| | Chromium browsers | Firefox |
| --- | --- | --- |
| macOS | `NativeMessagingHosts` in the data folder of each browser | `~/Library/Application Support/Mozilla/NativeMessagingHosts` |
| Linux | the same | `~/.mozilla/native-messaging-hosts` |
| Windows | `%LOCALAPPDATA%\Viareto\hosts\chromium.json`, and keys below `HKCU\Software` for Chrome, Chromium and Edge. Others read the one of Chrome | `firefox.json` there, and a key for Mozilla |

Viareto writes them when the option is turned on and at each start while it is on, and removes them when it is turned off, with "Delete Everything" and on Windows with the program. Removing the application on macOS or a package on Linux leaves them. A browser that finds no program opens its links itself. With `VIARETO_DATA_DIR` the files are in that folder and no browser finds them.

## The containers of Firefox

Firefox can keep the cookies of its tabs apart in containers. Viareto offers each container of a profile as a place of its own, like a profile: in the picker, in the menu and in rules. The badge on its icon has the color of the container.

It needs the extension, because Firefox has no other way to open a container:

1. Turn on "Answer the browser extension" on the page Links of the settings.
2. In each profile, open the options of the extension and choose "Open links in containers". Firefox asks for a permission. The one for cookies comes with it without a question, and the extension reads no cookie.

The containers are then in the list of browsers at the next look. Without these steps they are not there, and the page Browsers says what is missing. [The decision](decisions/firefox-containers.md) describes the way of a link.

- **Names.** "Firefox (Work)" is the container Work of a Firefox with one profile, and "Firefox (Home, Work)" the one in the profile Home. The first four containers have English names here until the user changes them, because Firefox translates them itself.
- **A container that is gone**, or an extension that does not answer within 15 seconds, or a minute when Firefox has to start: the link opens in the profile without naming a container, and a message says so.
- **Without a container** Firefox decides. It opens a link from outside in the container where the most tabs of the same site are. `browser.link.force_default_user_context_id_for_external_opens` in `about:config` turns that off.
- **A click on a page** in a container stays in its tab when the rule names this container. The place "Firefox" counts as any of them.
- **Browsers made from Firefox** have containers too. On Linux, LibreWolf 162 and Floorp 12.21 passed the same run as Firefox, and in Zen 1.28b each step was tried on its own. Zen begins without containers.

## Asking for every link of the extension

The page Picker of the settings has the option "Always ask for links from the browser extension", `picker.for_extension` in the [settings file](settings.md#format).

| | The key for the alternative browser is not held | It is held |
| --- | --- | --- |
| The option is off | The rules decide | The picker asks |
| The option is on | The picker asks | The rules decide |

So the key never means the alternative browser for these links. The picker has that browser too. The key counts at the moment when Viareto gets the link. While the browser asks first, that is after the answer. Where the system does not say which keys are held, only the option counts.

A rule can have the browser as its source app. On macOS the system names the browser that sent the link. A rule in the [settings file](settings.md#format) can have `"channel": "extension"`, and then only links of the extension match it. The rule editor shows that condition and cannot change it.

## Working on it

The folder is the extension: no step builds it, and it has no dependencies. Load it as it is.

- Chrome, Edge, Brave, Vivaldi: the page `chrome://extensions`, Developer mode, "Load unpacked", then the folder `extensions/browser`.
- Firefox: the page `about:debugging#/runtime/this-firefox`, "Load Temporary Add-on", then `extensions/browser/manifest.json`.

Each family warns about the fields in the manifest that belong to another one. The packages have only their own:

```sh
node --test 'extensions/browser/tests/*.test.js'   # its parts, with Node 22 or later
cargo build -p viareto-cli                         # and the whole extension in a real browser, on Linux
node extensions/browser/tests/ways/run.mjs chromium /usr/bin/chromium target/debug/viareto-cli
node extensions/browser/tests/ways/run.mjs firefox /usr/bin/firefox target/debug/viareto-cli
node extensions/browser/tests/ways/run.mjs firefox /usr/bin/librewolf target/debug/viareto-cli librewolf .librewolf
cargo xtask extension                              # target/extension/viareto-{chromium,firefox}-VERSION.zip
```

Safari takes an extension only from an application. `cargo xtask bundle` puts the same files into `Viareto.app/Contents/PlugIns/ViaretoSafari.appex`, with a program that has no code of its own, and macOS finds the extension there once the application has run. Without a signature from Apple, Safari shows it only after "Allow unsigned extensions" on the page Developer of its settings. That option needs the password of the user and is off again when Safari quits. Then turn on Viareto on the page Extensions.

`src/address.js` decides what can be sent and writes the command. The tests of `crates/core/src/scheme.rs` read the same text that its tests expect. The icon is drawn from `icons/icon.svg` with `rsvg-convert -w 128 -h 128 icon.svg -o 128.png`, and so on for 16, 32 and 48.

## The stores

The extension is not in a store yet. Publishing needs the accounts of the owner. Once there is a page in a store, the settings link to it.

Chrome and Edge give the extension an identity of their own, and a browser starts Viareto only for identities that are in `hosts::CHROMIUM` in `crates/system`. Without them the clicks on named sites stay in the browser, and nobody says why. So the order is: upload a draft to both stores, add the two identities, release Viareto, and then send the extension to review. In Firefox the identity is part of the package.

| Field | Text |
| --- | --- |
| Name | Viareto |
| Summary | Sends the page or a link to Viareto, which opens it in the browser or the app that your rules choose. |
| Category | Productivity (Chrome Web Store, Edge Add-ons), Tabs (Firefox Add-ons) |
| Single purpose | Hands the address of a page or a link to the Viareto application on the same computer. |
| Reason for `activeTab` | The address of the current tab, when the user clicks the button. |
| Reason for `contextMenus` | The commands for a page and for a link. |
| Reason for `storage` | A random number, by which Viareto tells the profiles of a browser apart. |
| Reason for `declarativeNetRequestWithHostAccess`, `webRequest`, `webRequestBlocking` | Holds a click on a link to a site that the user has named until Viareto has said where it opens. |
| Reason for `nativeMessaging` | Asks the Viareto application on the same computer. It is asked for only when the user names a site. |
| Reason for `cookies` (Firefox) | Opens a tab in the container that the user has chosen in Viareto. `cookieStoreId` of `tabs.create` needs it. No cookie is read. It is asked for only when the user chooses "Open links in containers". |
| Reason for the sites | The user names each one. The extension sees the address of a page only there. |
| Data | None is collected. For the sites that the user has named, the address of a clicked link goes to the Viareto application on the same computer. That is browsing activity by the rules of the stores (`browsingActivity` in Firefox). Nothing leaves the computer. Chrome and Edge want it declared all the same, with the address of a [privacy policy](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq). Use [https://viareto.com/privacy](https://viareto.com/privacy). |

Description:

> Viareto opens each link in the browser, the profile or the app that your rules choose. Links that you click on a web page stay in the browser, because the browser opens them itself. With this extension you send the page or one of its links to Viareto.
>
> Click the button to send the page. Right-click a link and choose "Open Link with Viareto" to send the link.
>
> Name the sites that belong in another browser, and a click on a link to one of them opens it there, without a further step. This is off until you turn it on.
>
> In Firefox, Viareto can also open links in your containers, when you allow it in the options.
>
> The extension needs the Viareto application. It reads no page, collects nothing and uses no network.

## Limits

- Safari 16.4 or later. There the extension loads and has its button, but nobody has seen it send a page yet: an automated session of Safari opens no other application, and an unsigned extension needs a password. The [feature ledger](parity.md) keeps it as planned on macOS until somebody has tried it by hand.
- A profile or a private window that sends the link is not known to Viareto, only the browser is.

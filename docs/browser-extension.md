# The browser extension

A browser opens the links on its pages itself, so Viareto never sees them. The extension in `extensions/browser` sends the page or a link to Viareto, which then opens it where the rules say.

| | What it sends |
| --- | --- |
| The button in the toolbar | The page in the current tab |
| "Open Page with Viareto" in the context menu | The page |
| "Open Link with Viareto" in the context menu | The link below the pointer |

A page in the reader mode or in the view of its source is sent with the address of the page itself. A page that only this browser can show, such as its settings, is not sent. The button then has a mark until the tab shows another page. The tab keeps its page in every case.

## Permissions

The extension has two permissions and reads no page:

- `activeTab` gives it the address of the tab when the user clicks the button.
- `contextMenus` adds the two commands. The browser hands over the address with the click.

It sends nothing over the network and keeps nothing. The address goes to Viareto on the same computer as a [`viareto:` link](url-scheme.md), with `from=extension`.

The browser asks whether the extension may open Viareto. The question has a box to remember the answer.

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
node --test 'extensions/browser/tests/*.test.js'   # the addresses, with Node 22 or later
cargo xtask extension                              # target/extension/viareto-{chromium,firefox}-VERSION.zip
```

Safari takes an extension only from an application. `cargo xtask bundle` puts the same files into `Viareto.app/Contents/PlugIns/ViaretoSafari.appex`, with a program that has no code of its own, and macOS finds the extension there once the application has run. Without a signature from Apple, Safari shows it only after "Allow unsigned extensions" on the page Developer of its settings. That option needs the password of the user and is off again when Safari quits. Then turn on Viareto on the page Extensions.

`src/address.js` decides what can be sent and writes the command. The tests of `crates/core/src/scheme.rs` read the same text that its tests expect. The icon is drawn from `icons/icon.svg` with `rsvg-convert -w 128 -h 128 icon.svg -o 128.png`, and so on for 16, 32 and 48.

## The stores

The extension is not in a store yet. Publishing needs the accounts of the owner. Once there is a page in a store, the settings link to it.

| Field | Text |
| --- | --- |
| Name | Viareto |
| Summary | Sends the page or a link to Viareto, which opens it in the browser or the app that your rules choose. |
| Category | Productivity (Chrome Web Store, Edge Add-ons), Tabs (Firefox Add-ons) |
| Single purpose | Hands the address of a page or a link to the Viareto application on the same computer. |
| Reason for `activeTab` | The address of the current tab, when the user clicks the button. |
| Reason for `contextMenus` | The commands for a page and for a link. |
| Data | None is collected. |

Description:

> Viareto opens each link in the browser, the profile or the app that your rules choose. Links that you click on a web page stay in the browser, because the browser opens them itself. With this extension you send the page or one of its links to Viareto.
>
> Click the button to send the page. Right-click a link and choose "Open Link with Viareto" to send the link.
>
> The extension needs the Viareto application. It reads no page, collects nothing and uses no network.

## Limits

- The extension sends a link only when the user asks for it. [A decision](decisions/in-browser-links.md) says how it can send the links to some sites by itself, and [#233](https://github.com/stokaro/viareto/issues/233) builds that.
- Safari 16.4 or later. There the extension loads and has its button, but nobody has seen it send a page yet: an automated session of Safari opens no other application, and an unsigned extension needs a password. The [feature ledger](parity.md) keeps it as planned on macOS until somebody has tried it by hand.
- A profile or a private window that sends the link is not known to Viareto, only the browser is.

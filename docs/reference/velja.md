# Reference: what Velja does

Velja is a browser picker for macOS by Sindre Sorhus. Viareto reproduces its functions on macOS, Windows and Linux. This page records what Velja does, in Viareto's own words, so that a story can be checked against it. It is not a copy of Velja's documentation, and Viareto takes no text, icon, catalog or code from Velja.

Observed version: **3.2.4** (build 113, September 2026), which requires macOS 26. Each fact has one of these sources:

- **Site**: the product page and guides at <https://sindresorhus.com/velja>, and the [App Store listing](https://apps.apple.com/app/id1607635845) with its version history.
- **App**: the installed application as any user or script sees it: its declared link schemes, document types, services, extensions and Shortcuts actions, the published browser extension, and the text of its interface.
- **Open**: not established yet. A story that depends on it settles it by using the application, and updates this page.

Do not add private data from an installation (rules, history, links) to this page.

## How it works

Velja is a menu bar application that registers as the system default browser (Site). macOS then sends it every link clicked outside a browser. For each link it decides on a destination and starts it. It also registers for HTML and XHTML documents and for file links (App). It does not handle mail links (Site).

It cannot see links clicked inside a browser, and it cannot override links that macOS sends straight to an app that claims them. For clicks inside a browser it offers browser extensions, the share menu, and a menu command that opens the copied link (Site).

## Routing

- A **primary browser** gets every link no rule handles. An **alternative browser** gets the link while a modifier key is held during the click. Both can be a browser, a browser profile, a private window, or the prompt. The alternative is the prompt by default (Site).
- The modifier key is Fn by default and can be changed. The settings explain why the other keys are poor defaults on macOS: each already means something during a click (App).
- When a target cannot be used (a missing profile, an app that is not found, a failing shortcut), the link opens in the default browser and a message says why (App).
- A link that an app hands over is not sent back to that app, and Velja never opens a link in itself (Site, App).
- Several links can arrive in one request (App).

## The prompt

- A horizontal row of browser icons. The author declined vertical and circular layouts (Site).
- It opens with the marked icon under the pointer, so a second click on the same place opens the link. The icons are 64 points wide and stand 74 points apart. The marked one has a solid background in the accent color. The position stands above an icon and the name below it. The link stands in one line below the icons, without its scheme, and a button with three dots stands after the last icon (App, seen on macOS 27 in December 2026).
- It shows the browsers the user enabled, in the user's order, including profiles and private windows (Site).
- Number keys choose by position. A browser can have a letter of its own. Arrow keys or Control+Tab move, Return or Space choose, Escape cancels (Site, App).
- A modifier key shows copy and share buttons, and a shortcut copies the link. Another modifier opens in the background. A modified click on a browser creates a rule for the link's domain, and reports when that rule exists (Site, App).
- The context menu of a browser offers the rule, a new window and a private window, where the browser supports them (Site).
- Options: icon size, browser names, the link itself, a profile badge with the profile's picture or initials, and skipping the prompt while the screen is locked (Site, App). A stored setting for listing only running browsers exists (App); whether the interface still offers it is Open.

## Browsers, profiles, private windows

- Browsers are found automatically and identified by bundle identifier (Site).
- **Profiles** appear as browsers of their own for Chrome, Edge, Brave and Vivaldi with their release channels, Chromium, and several Chromium derivatives; and for Firefox, its Nightly and Developer editions and Zen, but only for the new profile groups of Firefox 138 and later (Site, App). Velja needs the user's grant to read the browsers' data folders. On macOS 27 the [profile troubleshooting guide](https://sindresorhus.com/velja#browser-profiles-are-not-working) directs users to the per-browser switches under Velja in Files & Folders (Site, December 29, 2026).
- Safari profiles, Arc spaces, Dia profiles and Opera profiles are not supported, because those browsers offer no way to target them (Site).
- **Private windows** are destinations for Chromium- and Firefox-family browsers. A private window takes no profile and no new-window option (Site).
- A rule or the prompt can force a **new window** in Chromium- and Firefox-family browsers (Site, App).
- **Background** opening leaves the browser behind the current app. Chromium-family browsers ignore it on macOS (Site, App).
- Installed web apps of Chromium browsers can be targets, with a warning that they only take links of their own site. In the sandboxed build this needs a helper script the user installs once (Site, App).

## Rules

A rule has a name, a destination, link matchers, source apps and options (Site, App).

- **Matchers**: domain (with any or no subdomain), hostname (exact), link prefix, text anywhere in the link, regular expression. The scheme and a leading `www.` are removed before matching. Domain and hostname matchers take several values (App).
- **Source apps**: the apps the click must come from. With matchers in the same rule, one matcher and one app must both match (Site, App). Terminals and a few named apps cannot be detected reliably, and the editor warns about them (App).
- **From AirDrop only**: the rule applies to links received through AirDrop; matchers are then optional (App).
- **Destination**: a browser, a profile, a private window, any app, the prompt, or a shortcut from the Shortcuts app (Site).
- **Options**: open in the background, force a new window, run before or after the built-in app rules (App).
- **Transformation**: a script that rewrites the link after the rule matched (Site, App).
- Rules apply from top to bottom (App). They are added, edited, duplicated, deleted and removed all at once in the settings; a sample link tests the matchers (Site, App). Rules are exported to and imported from a file (Site).
- A shortcut destination gets a context file: the link, when it was opened, the source app, the held keys, the rule, whether it came from AirDrop and whether to open in the background. A Shortcuts action reads it (App).

Open: whether a rule can be disabled without deleting it, and the exact format of the export file. Reading the format needs a file that a user exported.

## Desktop apps

The Apps pane lists about thirty web services whose links open in the service's desktop app: meetings, chat, design, project, music and social services. Each has a chooser for its app, a specific browser, or off (Site). Some services have no app of their own and go to a chosen app or browser, such as a meeting service to a Chromium browser, or video and social links to third-party clients (Site, App). The author lists services that cannot be supported because their apps accept no links, and takes no new requests (Site).

Viareto builds its own catalog of services from each service's public link documentation. Which services have a desktop app differs per platform.

## Link processing

In this order (Site, App):

1. **Unwrap** known redirect and link-protection wrappers offline, such as mail security gateways and social networks' outbound links.
2. **Expand** shortened links and redirect services over the network, with a deadline per step, loop detection, a built-in list of services and the user's own list. An option turns it off, with a warning that rules and cleanup then see the short link.
3. **Remove tracking parameters**: more than 200 of them, with special handling for a few sites. On by default.
4. **Global transformation script**, if enabled. When it fails, routing continues with the link as it was.
5. **Rules**: custom rules marked to run first, then the built-in app rules, then the remaining custom rules.
6. The matched rule's own **transformation script**.
7. **Upgrade to HTTPS**, optionally, for http links that no rule handled, except local addresses.

A script is JavaScript in an embedded engine without browser interfaces. It gets the link as a standard URL object and the source app's identifier and name, can set any scheme, and can log to a console. The names are `$.url`, `$.url.setAnyProtocol(scheme)`, `$.sourceApp.id`, `$.sourceApp.name`, `URL`, `URLSearchParams`, `crypto.randomUUID()` and `console`; `$.sourceApp` is undefined when the app is not known. The editor runs it on a test link and can copy or open the result. A script that runs too long is reported (App).

## Clipboard

- A menu command opens the copied link, and two global shortcuts do it with the primary and with the alternative browser (Site, App).
- Options: remove tracking parameters when a link is copied; remove a leading `mailto:` from a copied email address; convert copied song and album links of four music services to a link that works for every service (Site).

## Menu bar item

- The menu lists the shown browsers and the prompt to set the primary browser. With a modifier, a click or a number shortcut starts the browser instead (Site).
- From the top: the command for the copied link, which is gray while there is none, a heading, the prompt and the browsers with a check mark at the primary one, the settings, a submenu with the rest, and quit. The prompt has the key P and the browsers have 1 to 8, all without a modifier. An entry has the icon of its browser, larger than in a usual menu. A profile has its own name and the plain icon of the browser, so several profiles look the same (App, seen in the menu on 22 December 2026).
- Commands: open the copied link, history, a submenu with the log and a reset of folder access, settings, feedback (Site).
- The icon is one of several styles or the primary browser's icon. It can be hidden; starting the app again shows it for a few seconds (Site, App).
- A global shortcut opens the menu (Site).

## History and log

- An option keeps the last 100 opened links with their source app in a history window (Site, App).
- A log window shows, only while it is open, what happened to each link: received, expanded, tracking removed, transformed, rule matched, prompt shown, browser opened, shortcut run, and errors (Site, App).

## System integration

- **Start at login** (Site).
- **Handoff**: a page handed over from another Apple device opens through Velja (Site, App).
- **Share extension** for links from any app's share menu (Site, App).
- **Services**: two entries open the links in selected text, directly and with the prompt (Site, App).
- **Browser extensions** for Safari, Chromium browsers and Firefox: a toolbar button sends the current page, and context menu items send a link or the page. An option forces the prompt for them, and a held key inverts it (Site, App).
- **URL scheme** `velja:`: `open` takes one or more links and optional parameters for the prompt, an app, a profile or a private window; another command starts the default browser (Site, App).
- **Shortcuts actions**: open links in a chosen browser, optionally in the background; get and set the primary and the alternative browser; start the primary or alternative browser, or a profile, without a link; remove tracking parameters from links; read a rule's context file (App).
- **Focus filter**: sets the primary browser while a Focus is active and restores it afterwards (Site, App).
- **Command line**: the primary and alternative browser are settings that the system's `defaults` tool can write; all settings can be exported and restored with it (Site).
- No AppleScript and no iCloud sync (Site).

## Settings

A window with a toolbar of seven panes: General, Browsers, Apps, Prompt, Rules, Extras and Advanced. The pane Browsers chooses the primary and the alternative browser, opens the list of shown browsers from a button, and says whether the access to the profiles is granted (App, seen in the settings window on 22 December 2026). Beyond what the sections above name: recording of global shortcuts with a check against system shortcuts, a welcome window that offers start at login and asks to become the default browser, a warning while Velja is not the default browser, deletion of all data and settings, and a debug report for support (Site, App).

## Distribution

Sold once in the Mac App Store. A trial with every feature is a direct download; it shows a reminder every 12 hours and does not update itself. Settings carry over to the paid version (Site). The application is sandboxed. It collects no personal data and sends crash reports to a crash reporting service; expanding a short link is its only other network request (Site, App). English only (Site).

## What Viareto does differently on purpose

- It reproduces behavior, not appearance. Each platform's shell follows that platform's guidelines.
- It always opens a link, including when a script hangs: scripts have a deadline and are interrupted.
- Crash reports are off until the user turns them on.
- It also lists the classic profiles of Firefox, not only the new profile groups. A profile outside the Firefox folder is left out.
- Features that exist only because of the Mac App Store sandbox (the helper script, the folder grants) exist only in a sandboxed edition.
- It builds its own catalogs of tracking parameters, redirect services and app links, under a license that allows selling the application.

# Feature parity

Generated from `crates/core/src/catalog.rs` by `cargo xtask parity-sync`. Do not edit it by hand.

Each row is one behavior of the [reference application](reference/velja.md). "Planned" links the issue that owns the work and names the platform mechanism; a cell without a mechanism is done by the shared core. "Built" means it works on that platform. "Not available" means the platform offers nothing to build the feature on, with the reason.

| Platform | Built | Planned | Not available |
| --- | ---: | ---: | ---: |
| macOS | 56 | 15 | 0 |
| Windows | 2 | 64 | 5 |
| Linux | 3 | 63 | 5 |

## Routing links

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Receive every link as the default browser<br>`routing.default-browser` | Registers as the system default browser and forwards every link. Shows a warning with a button while it is not the default. | Built: Launch Services handler for http and https; macOS asks the user to confirm | Planned ([#13](https://github.com/stokaro/viareto/issues/13)): Registered browser in Default apps; the user chooses it in Settings | Planned ([#13](https://github.com/stokaro/viareto/issues/13)): Desktop entry for the http and https scheme handlers, set with xdg-settings |
| Open links in a primary browser<br>`routing.primary-browser` | A primary browser receives the links that no rule handles. It can be a browser, a profile, a private window or the prompt. | Built | Planned ([#18](https://github.com/stokaro/viareto/issues/18)) | Planned ([#18](https://github.com/stokaro/viareto/issues/18)) |
| Open links in an alternative browser while a key is held<br>`routing.alternative-browser` | An alternative browser receives the link while a modifier key is held during the click. The key is Fn by default and can be changed. The alternative is the prompt by default. | Built: Modifier flags of the click; Fn by default | Planned ([#18](https://github.com/stokaro/viareto/issues/18)): Key state when the link arrives; Windows reports no Fn key, so another key is the default | Planned ([#18](https://github.com/stokaro/viareto/issues/18)): Key state from X11; on Wayland only where the compositor exposes it |
| Open the link somewhere when its target fails<br>`routing.fallback` | When a profile, an app or a shortcut target cannot be used, the link opens in the default browser and a message says why. | Built | Planned ([#12](https://github.com/stokaro/viareto/issues/12)) | Planned ([#12](https://github.com/stokaro/viareto/issues/12)) |
| Take several links in one request<br>`routing.several-links` | The services, the share extension, the URL scheme and the automation actions accept several links at once. | Built | Planned ([#8](https://github.com/stokaro/viareto/issues/8)) | Planned ([#8](https://github.com/stokaro/viareto/issues/8)) |
| Never loop a link<br>`routing.loop-guard` | A link that an app hands over is not sent back to the same app, and the router never opens a link in itself. | Built | Planned ([#8](https://github.com/stokaro/viareto/issues/8)) | Planned ([#8](https://github.com/stokaro/viareto/issues/8)) |
| Route local web pages like links<br>`routing.web-files` | Registers for HTML and XHTML documents and for file links, and forwards them like web links. | Planned ([#39](https://github.com/stokaro/viareto/issues/39)): Document types for HTML and XHTML and the file scheme | Planned ([#39](https://github.com/stokaro/viareto/issues/39)): File associations for .htm, .html and .xhtml | Planned ([#39](https://github.com/stokaro/viareto/issues/39)): The HTML and XHTML media types in the desktop entry |

## Browser picker

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Ask with a picker of browsers<br>`picker.prompt` | A horizontal row of the shown browsers appears for a link when the primary or the alternative browser is the prompt, when a rule asks for it, or when a command forces it. | Built: Floating panel at the pointer | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): Topmost popup window at the pointer | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): Popup at the pointer on X11; on Wayland where the compositor allows it |
| Choose from the keyboard<br>`picker.keyboard` | A number key chooses a browser by position and a letter chooses the browser it is assigned to. Arrow keys or Control+Tab move, Return or Space choose, Escape cancels. | Built | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) |
| Copy, share or redirect the link from the picker<br>`picker.link-actions` | A modifier key shows copy and share buttons, and a shortcut copies the link. The context menu of a browser opens the link in a new window or a private window. | Built: Copy and the system share menu | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): Copy and the Windows share dialog | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): Copy; a share menu only on desktops that have one |
| Open in the background from the picker<br>`picker.background-key` | Holding a modifier key while choosing opens the link without bringing the browser to the front. | Built | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) |
| Make a rule from a choice<br>`picker.create-rule` | A modified click or the context menu of a browser creates a rule that always opens the link's domain there, and says so when the rule exists already. | Built | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) |
| Adjust what the picker shows<br>`picker.appearance` | Options set the icon size and show or hide browser names, the link itself and profile badges. Another option lists only browsers that are running. | Built | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) | Planned ([#15](https://github.com/stokaro/viareto/issues/15)) |
| Skip the picker while the screen is locked<br>`picker.skip-when-locked` | An option opens the link in the default browser instead of asking while the screen is locked. | Built: The state of the login session, read when the link arrives | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): Session change notifications | Planned ([#15](https://github.com/stokaro/viareto/issues/15)): The login manager's lock signal on D-Bus |

## Browsers, profiles and private windows

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Find installed browsers<br>`browsers.discover` | Finds installed browsers without a manual list and identifies each by its application identifier, release channels included. | Built: Launch Services: apps that handle https | Planned ([#11](https://github.com/stokaro/viareto/issues/11)): Browsers registered with Windows | Built: Desktop entries that handle https, with Flatpak and Snap exports |
| Choose and order the browsers on offer<br>`browsers.shown-list` | The user chooses which browsers, profiles and private targets appear in the prompt and the menu, orders them and can give each a letter. | Built | Planned ([#17](https://github.com/stokaro/viareto/issues/17)) | Planned ([#17](https://github.com/stokaro/viareto/issues/17)) |
| Use a browser profile as a destination<br>`browsers.profiles` | Profiles of Chromium-family browsers and new-style profiles of Firefox-family browsers appear as browsers of their own, with their pictures. A missing profile falls back to the browser without one. | Built: Profile data in Application Support; a sandboxed build needs the user's grant for the folder | Planned ([#21](https://github.com/stokaro/viareto/issues/21)): Profile data under the user's local application data | Planned ([#21](https://github.com/stokaro/viareto/issues/21)): Profile data under the configuration folder, with Flatpak and Snap locations |
| Use a private window as a destination<br>`browsers.private` | A private window of a Chromium- or Firefox-family browser is a destination of its own. It takes no profile and no new-window option. | Built | Planned ([#22](https://github.com/stokaro/viareto/issues/22)) | Planned ([#22](https://github.com/stokaro/viareto/issues/22)) |
| Force a new window<br>`browsers.new-window` | A rule or the prompt can make Chromium- and Firefox-family browsers open the link in a new window instead of a tab. | Built | Planned ([#22](https://github.com/stokaro/viareto/issues/22)) | Planned ([#22](https://github.com/stokaro/viareto/issues/22)) |
| Open a link without bringing the browser forward<br>`browsers.background` | A rule, the prompt and the automation actions can open a link in the background. Chromium-family browsers ignore it. | Built: Launch without activation | Planned ([#12](https://github.com/stokaro/viareto/issues/12)): Best effort: Windows lets a started program take the foreground | Planned ([#12](https://github.com/stokaro/viareto/issues/12)): Best effort: the compositor decides which window gets focus |
| Start a browser or profile without a link<br>`browsers.launch-only` | The menu, the automation actions and the URL scheme can bring a browser forward or start it without a new tab, or open an empty private window. | Built | Planned ([#12](https://github.com/stokaro/viareto/issues/12)) | Planned ([#12](https://github.com/stokaro/viareto/issues/12)) |
| Use an installed web app as a destination<br>`browsers.web-apps` | Installed web apps of Chromium browsers and Dock web apps can be rule targets, with a warning that they only take links of their own site. | Planned ([#12](https://github.com/stokaro/viareto/issues/12)): The web app's application bundle | Planned ([#12](https://github.com/stokaro/viareto/issues/12)): The browser's app-id launch for the installed web app | Planned ([#12](https://github.com/stokaro/viareto/issues/12)): The desktop entry of the installed web app |

## Rules

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Match a domain with its subdomains<br>`rules.match-domain` | A rule matches a domain with any or no subdomain. One rule can list several domains. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Match an exact hostname<br>`rules.match-hostname` | A rule matches the exact hostname and no other subdomain. One rule can list several hostnames. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Match the beginning of a link<br>`rules.match-prefix` | A rule matches the start of the link, compared without the scheme and a leading www. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Match text anywhere in a link<br>`rules.match-contains` | A rule matches text that occurs anywhere in the link. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Match a regular expression<br>`rules.match-regex` | A rule matches a regular expression against the link without its scheme. An invalid expression is reported in the editor. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Match the app a click came from<br>`rules.source-apps` | A rule can require that the click came from one of several apps. With link matchers in the same rule, both must match. Terminals and a few apps cannot be detected, and the editor says so. | Built: The sender of the link's Apple event | Planned ([#23](https://github.com/stokaro/viareto/issues/23)): Foreground and parent process at the click, as far as Windows reveals them | Planned ([#23](https://github.com/stokaro/viareto/issues/23)): Active window or portal caller, as far as the desktop reveals them |
| Match links that arrive from a nearby device<br>`rules.airdrop` | A rule can apply only to links received through AirDrop. Link matchers are then optional. | Planned ([#37](https://github.com/stokaro/viareto/issues/37)): Links that the system's sharing service delivers | Not available: Windows has no AirDrop, and links from Nearby Sharing carry no mark of their origin | Not available: No desktop service delivers links from nearby devices with a mark of their origin |
| Apply rules in the user's order<br>`rules.order` | Rules apply from top to bottom and the first match wins. Each rule runs before or after the built-in app rules. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Send a matched link to any destination<br>`rules.targets` | A rule opens a browser, a profile, a private window, any app, the prompt or a shortcut, with options for a new window and for the background. | Built | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) | Planned ([#10](https://github.com/stokaro/viareto/issues/10)) |
| Edit rules in the settings<br>`rules.editor` | Rules are added, edited, duplicated, reordered, deleted and removed all at once. A sample link tests the matchers, and help text explains each matcher type. | Built | Planned ([#20](https://github.com/stokaro/viareto/issues/20)) | Planned ([#20](https://github.com/stokaro/viareto/issues/20)) |
| Move rules between machines<br>`rules.import-export` | Rules are exported to a file and imported from one. | Built | Planned ([#20](https://github.com/stokaro/viareto/issues/20)) | Planned ([#20](https://github.com/stokaro/viareto/issues/20)) |
| Rewrite the link of a matched rule<br>`rules.transform-script` | A rule can rewrite its link with a script after it matched. The script sees the link and the source app. | Built | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) |
| Run an automation as a rule's destination<br>`rules.shortcut-target` | A rule can run a shortcut instead of opening a browser. The shortcut gets a context file with the link, the source app, the held keys and the rule. | Planned ([#35](https://github.com/stokaro/viareto/issues/35)): A shortcut of the Shortcuts app | Planned ([#35](https://github.com/stokaro/viareto/issues/35)): A command or script the user names | Planned ([#35](https://github.com/stokaro/viareto/issues/35)): A command or script the user names |

## Links that open in desktop apps

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Open web app links in the desktop app<br>`apps.desktop-apps` | Links to about thirty services for meetings, chat, design, projects, music and social networks open in the service's desktop app. Each service has a chooser: its app, a specific browser, or off. | Planned ([#24](https://github.com/stokaro/viareto/issues/24)): Apps found by the link scheme they declare | Planned ([#24](https://github.com/stokaro/viareto/issues/24)): Apps found by their registered link scheme | Planned ([#24](https://github.com/stokaro/viareto/issues/24)): Apps found by the link scheme in their desktop entry |
| Send a service to an app of the user's choice<br>`apps.alternatives` | A service without an app of its own, or with several clients, can go to a chosen app or browser: a meeting service to a Chromium browser, video and social links to third-party clients. | Built | Planned ([#24](https://github.com/stokaro/viareto/issues/24)) | Planned ([#24](https://github.com/stokaro/viareto/issues/24)) |

## Link processing

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Unwrap redirect and link-protection wrappers<br>`links.unwrap` | Resolves known redirect and link-protection wrappers to the link inside them, without a network request. | Built | Planned ([#25](https://github.com/stokaro/viareto/issues/25)) | Planned ([#25](https://github.com/stokaro/viareto/issues/25)) |
| Expand shortened links<br>`links.expand` | Follows shortened links and redirect services to their destination, with a deadline per step, a built-in list of services and the user's own list. It can be turned off. | Built | Planned ([#25](https://github.com/stokaro/viareto/issues/25)) | Planned ([#25](https://github.com/stokaro/viareto/issues/25)) |
| Remove tracking parameters<br>`links.tracking` | Removes more than 200 tracking parameters when a link opens, with special handling for a few sites. It is on by default. | Built | Planned ([#26](https://github.com/stokaro/viareto/issues/26)) | Planned ([#26](https://github.com/stokaro/viareto/issues/26)) |
| Upgrade links to HTTPS<br>`links.https` | An option upgrades http links that no rule handles to https, except local addresses. | Built | Planned ([#26](https://github.com/stokaro/viareto/issues/26)) | Planned ([#26](https://github.com/stokaro/viareto/issues/26)) |
| Rewrite every link with a script<br>`links.global-script` | A script can rewrite every link after cleanup and before the rules. When it fails or runs too long, routing continues with the link as it was. | Built | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) |
| Test a script before using it<br>`links.script-editor` | The script editor runs the script on a test link, shows console output, and can copy or open the result. | Built | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) | Planned ([#27](https://github.com/stokaro/viareto/issues/27)) |

## Clipboard

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Open the link on the clipboard<br>`clipboard.open` | A menu command opens the copied link. Two global shortcuts do it with the primary and with the alternative browser. | Built | Planned ([#29](https://github.com/stokaro/viareto/issues/29)) | Planned ([#29](https://github.com/stokaro/viareto/issues/29)) |
| Clean a link when it is copied<br>`clipboard.clean-links` | An option removes tracking parameters from a link when the user copies it. | Built: Pasteboard change observation | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Clipboard format listener | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Selection events on X11; the data-control protocol on Wayland where the compositor has it |
| Copy an email address without its scheme<br>`clipboard.mailto` | An option removes the leading mailto: from a copied email address. | Built: Pasteboard change observation | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Clipboard format listener | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Selection events on X11; the data-control protocol on Wayland where the compositor has it |
| Make a copied music link work for every service<br>`clipboard.music-links` | An option converts copied song and album links of four music services to a link that opens in the recipient's own service. | Built: Pasteboard change observation | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Clipboard format listener | Planned ([#29](https://github.com/stokaro/viareto/issues/29)): Selection events on X11; the data-control protocol on Wayland where the compositor has it |

## Menu bar and tray

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Control routing from the menu bar or tray<br>`tray.item` | A menu bar item lists the shown browsers to set the primary one, and opens the clipboard link, the history, the log and the settings. | Built: Status item in the menu bar | Planned ([#16](https://github.com/stokaro/viareto/issues/16)): Notification area icon | Planned ([#16](https://github.com/stokaro/viareto/issues/16)): Status notifier item; on a desktop without a tray, the launcher opens the same commands |
| Start a browser from the menu<br>`tray.launch-browsers` | With a modifier key, a click or a number shortcut in the menu starts the browser or profile instead of selecting it. | Built | Planned ([#16](https://github.com/stokaro/viareto/issues/16)) | Planned ([#16](https://github.com/stokaro/viareto/issues/16)) |
| Choose the icon<br>`tray.icon-style` | The icon is one of several styles, or the icon of the current primary browser. | Built | Planned ([#16](https://github.com/stokaro/viareto/issues/16)) | Planned ([#16](https://github.com/stokaro/viareto/issues/16)) |
| Hide the icon<br>`tray.hide-icon` | The icon can be hidden. Starting the app again shows it for a few seconds. | Built: Starting Viareto again opens the settings, where the icon can be shown | Planned ([#31](https://github.com/stokaro/viareto/issues/31)) | Planned ([#31](https://github.com/stokaro/viareto/issues/31)) |
| Open the menu with a shortcut<br>`tray.menu-shortcut` | A global shortcut opens the menu. | Built: System hot keys | Planned ([#30](https://github.com/stokaro/viareto/issues/30)) | Planned ([#30](https://github.com/stokaro/viareto/issues/30)) |

## History and log

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Keep a history of opened links<br>`history.recent` | An option keeps the last 100 opened links with their source app in a history window. | Built | Planned ([#28](https://github.com/stokaro/viareto/issues/28)) | Planned ([#28](https://github.com/stokaro/viareto/issues/28)) |
| Show why a link went where it went<br>`history.log` | A log window shows each step for a link while it is open: received, expanded, cleaned, transformed, matched rule, prompt, opened, and errors. | Built | Planned ([#28](https://github.com/stokaro/viareto/issues/28)) | Planned ([#28](https://github.com/stokaro/viareto/issues/28)) |

## System integration

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Start at login<br>`integration.launch-at-login` | An option starts the app at login, so links are routed without a delay. | Built: Login item service | Planned ([#31](https://github.com/stokaro/viareto/issues/31)): Startup entry of the user | Planned ([#31](https://github.com/stokaro/viareto/issues/31)): XDG autostart entry, or the Background portal in a sandbox |
| Take a page handed over from another device<br>`integration.handoff` | A page handed over from an iPhone, iPad or another Mac opens through the router. | Planned ([#37](https://github.com/stokaro/viareto/issues/37)): Web browsing user activity | Not available: Handoff exists only between Apple devices | Not available: Handoff exists only between Apple devices |
| Send a link from another app's share menu<br>`integration.share` | A share extension sends links from any app's share menu to the router. | Planned ([#38](https://github.com/stokaro/viareto/issues/38)): Share extension | Planned ([#38](https://github.com/stokaro/viareto/issues/38)): Share target, which needs a packaged app identity | Planned ([#38](https://github.com/stokaro/viareto/issues/38)): A share plugin on KDE Plasma; other desktops have no share menu |
| Open the links in selected text<br>`integration.services` | Two system services open the links in selected text: directly, and with the prompt. | Planned ([#37](https://github.com/stokaro/viareto/issues/37)): Services menu entries | Not available: Windows has no system menu that hands selected text to another app | Not available: No desktop has a system menu that hands selected text to another app |
| Send a page or link from inside a browser<br>`integration.browser-extension` | A toolbar button and context menu items in a browser extension send the current page or a link to the router. An option forces the prompt for them. | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Safari and for Chromium and Firefox browsers | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Chromium and Firefox browsers | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Chromium and Firefox browsers |
| Take commands through a URL scheme<br>`integration.url-scheme` | A URL scheme opens one or more links, optionally with the prompt, in a given app, a profile or a private window, and can start the default browser. | Built: Scheme in the application's property list | Planned ([#32](https://github.com/stokaro/viareto/issues/32)): Protocol registration | Planned ([#32](https://github.com/stokaro/viareto/issues/32)): Scheme handler in the desktop entry |
| Change the primary browser with a focus mode<br>`integration.focus-filter` | A Focus filter sets the primary browser while a Focus is active and restores the previous one afterwards. | Planned ([#36](https://github.com/stokaro/viareto/issues/36)): Focus filter | Not available: Windows Focus has no interface for an app to change its settings with it | Not available: No desktop has a focus mode that apps can join |

## Automation

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Offer actions to the system's automation app<br>`automation.shortcuts` | Shortcuts actions open links in a chosen browser, get and set the primary and the alternative browser, start a browser or a profile, remove tracking parameters and read a rule's context file. | Planned ([#36](https://github.com/stokaro/viareto/issues/36)): Shortcuts actions through App Intents | Not available: Windows has no automation app that takes actions from other apps; the command-line program has the same operations | Not available: No desktop has an automation app that takes actions from other apps; the command-line program has the same operations |
| Do the same from the command line<br>`automation.command-line` | The primary and the alternative browser can be changed from the command line through the system's settings tool. | Built: viareto-cli | Built: viareto-cli | Built: viareto-cli |

## Settings

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Change everything in a native settings window<br>`settings.window` | A settings window has panes for browsers, apps, rules, extras and advanced options. | Built: AppKit settings window | Planned ([#17](https://github.com/stokaro/viareto/issues/17)): Windows settings window | Planned ([#17](https://github.com/stokaro/viareto/issues/17)): libadwaita preferences window |
| Keep, back up and reset settings<br>`settings.store` | Settings survive updates and a change of edition, can be exported and restored as a whole from the command line, and can be deleted with all data. | Built | Built | Built |
| Record global shortcuts<br>`settings.shortcuts` | Global shortcuts are recorded in the settings. A shortcut the system already uses is refused with the reason. | Built: System hot keys with a native recorder | Planned ([#30](https://github.com/stokaro/viareto/issues/30)): System hot keys with a native recorder | Planned ([#30](https://github.com/stokaro/viareto/issues/30)): Key grabs on X11; the GlobalShortcuts portal on Wayland |
| Guide the first run<br>`settings.first-run` | A welcome window explains the app, offers start at login and asks to become the default browser. | Built | Planned ([#19](https://github.com/stokaro/viareto/issues/19)) | Planned ([#19](https://github.com/stokaro/viareto/issues/19)) |
| Help with a support request<br>`settings.support` | A feedback command and a debug report collect what support needs. Crash reports go to a crash reporting service. | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) |

## Distribution and licensing

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Install like any other app<br>`distribution.packages` | Sold in the Mac App Store, with a trial as a direct download. | Planned ([#40](https://github.com/stokaro/viareto/issues/40)): Signed and notarized disk image; the Mac App Store | Planned ([#41](https://github.com/stokaro/viareto/issues/41)): Installer that registers the browser | Planned ([#42](https://github.com/stokaro/viareto/issues/42)): deb and rpm packages and a portable format |
| Try before buying<br>`distribution.trial` | The trial has every feature and shows a reminder every 12 hours. Settings carry over to the paid version. | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) |
| Stay up to date<br>`distribution.updates` | The store version updates through the store. The trial does not update itself. | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): Store updates, and an updater for the direct download | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): An updater for the installer | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): Package repositories, and the portable format's own update |

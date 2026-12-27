# Feature parity

Generated from `crates/core/src/catalog.rs` by `cargo xtask parity-sync`. Do not edit it by hand.

Each row is one behavior of the [reference application](reference/velja.md). "Planned" links the issue that owns the work and names the platform mechanism; a cell without a mechanism is done by the shared core. "Built" means it works on that platform. "Not available" means the platform offers nothing to build the feature on, with the reason. What Viareto does [beyond the reference](#beyond-the-reference) stands at the end and is not in the totals.

| Platform | Built | Planned | Not available |
| --- | ---: | ---: | ---: |
| macOS | 66 | 5 | 0 |
| Windows | 61 | 5 | 5 |
| Linux | 62 | 4 | 5 |

## Routing links

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Receive every link as the default browser<br>`routing.default-browser` | Registers as the system default browser and forwards every link. Shows a warning with a button while it is not the default. | Built: Launch Services handler for http and https; macOS asks the user to confirm | Built: Registered browser in Default apps; the user chooses it in Settings | Built: Desktop entry for the http and https scheme handlers, set with xdg-settings |
| Open links in a primary browser<br>`routing.primary-browser` | A primary browser receives the links that no rule handles. It can be a browser, a profile, a private window or the prompt. | Built | Built | Built |
| Open links in an alternative browser while a key is held<br>`routing.alternative-browser` | An alternative browser receives the link while a modifier key is held during the click. The key is Fn by default and can be changed. The alternative is the prompt by default. | Built: Key state of the session when the link arrives, because the event of a link carries no keys; Fn by default | Built: Key state when the link arrives; Windows reports no Fn key, so another key is the default | Built: Key state from X11. A Wayland compositor tells it only to the window that has the keyboard, so the link takes the usual way there |
| Open the link somewhere when its target fails<br>`routing.fallback` | When a profile, an app or a shortcut target cannot be used, the link opens in the default browser and a message says why. | Built | Built | Built |
| Take several links in one request<br>`routing.several-links` | The services, the share extension, the URL scheme and the automation actions accept several links at once. | Built | Built | Built |
| Never loop a link<br>`routing.loop-guard` | A link that an app hands over is not sent back to the same app, and the router never opens a link in itself. | Built | Built | Built |
| Route local web pages like links<br>`routing.web-files` | Registers for HTML and XHTML documents and for file links, and forwards them like web links. | Built: Document types for HTML and XHTML | Built: File associations for .htm, .html, .shtml, .xht and .xhtml | Built: The HTML and XHTML media types in the desktop entry |

## Browser picker

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Ask with a picker of browsers<br>`picker.prompt` | A horizontal row of the shown browsers appears for a link when the primary or the alternative browser is the prompt, when a rule asks for it, or when a command forces it. | Built: Floating panel at the pointer | Built: Topmost popup window at the pointer | Built: Window at the pointer on X11; a layer-shell surface at the pointer on Wayland, or in the middle where the compositor does not tell the place; on GNOME a normal window in the middle |
| Choose from the keyboard<br>`picker.keyboard` | A number key chooses a browser by position and a letter chooses the browser it is assigned to. Arrow keys or Control+Tab move, Return or Space choose, Escape cancels. | Built | Built | Built |
| Copy, share or redirect the link from the picker<br>`picker.link-actions` | A modifier key shows copy and share buttons, and a shortcut copies the link. The context menu of a browser opens the link in a new window or a private window. | Built: Copy and the system share menu | Built: Copy and the Windows share dialog | Built: Copy; the desktops have no share menu |
| Open in the background from the picker<br>`picker.background-key` | Holding a modifier key while choosing opens the link without bringing the browser to the front. | Built | Built | Built |
| Make a rule from a choice<br>`picker.create-rule` | A modified click or the context menu of a browser creates a rule that always opens the link's domain there, and says so when the rule exists already. | Built | Built | Built |
| Adjust what the picker shows<br>`picker.appearance` | Options set the icon size and show or hide browser names, the link itself and profile badges. Another option lists only browsers that are running. | Built | Built | Built |
| Skip the picker while the screen is locked<br>`picker.skip-when-locked` | An option opens the link in the default browser instead of asking while the screen is locked. | Built: The state of the login session, read when the link arrives | Built: Session change notifications | Built: The login manager's lock signal on D-Bus |

## Browsers, profiles and private windows

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Find installed browsers<br>`browsers.discover` | Finds installed browsers without a manual list and identifies each by its application identifier, release channels included. | Built: Launch Services: apps that handle https | Built: Browsers registered with Windows, those from packages included | Built: Desktop entries that handle https, with Flatpak and Snap exports |
| Choose and order the browsers on offer<br>`browsers.shown-list` | The user chooses which browsers, profiles and private targets appear in the prompt and the menu, orders them and can give each a letter. | Built | Built | Built |
| Use a browser profile as a destination<br>`browsers.profiles` | Profiles of Chromium-family browsers and new-style profiles of Firefox-family browsers appear as browsers of their own, with their pictures. A missing profile falls back to the browser without one. | Built: Profile data in Application Support; a sandboxed build needs the user's grant for the folder | Built: Profile data under the user's local application data | Built: Profile data under the configuration folder, with Flatpak and Snap locations |
| Use a private window as a destination<br>`browsers.private` | A private window of a Chromium- or Firefox-family browser is a destination of its own. It takes no profile and no new-window option. | Built | Built | Built |
| Force a new window<br>`browsers.new-window` | A rule or the prompt can make Chromium- and Firefox-family browsers open the link in a new window instead of a tab. | Built | Built | Built |
| Open a link without bringing the browser forward<br>`browsers.background` | A rule, the prompt and the automation actions can open a link in the background. Chromium-family browsers ignore it. | Built: Launch without activation | Built: Best effort: Windows lets a started program take the foreground | Built: Best effort: the compositor decides which window gets focus |
| Start a browser or profile without a link<br>`browsers.launch-only` | The menu, the automation actions and the URL scheme can bring a browser forward or start it without a new tab, or open an empty private window. | Built | Built | Built |
| Use an installed web app as a destination<br>`browsers.web-apps` | Installed web apps of Chromium browsers and Dock web apps can be rule targets, with a warning that they only take links of their own site. | Built: The web app's application bundle. One of a Chromium browser gets its links through the browser | Built: The entry of the installed web app in the start menu | Built: The desktop entry of the installed web app |

## Rules

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Match a domain with its subdomains<br>`rules.match-domain` | A rule matches a domain with any or no subdomain. One rule can list several domains. | Built | Built | Built |
| Match an exact hostname<br>`rules.match-hostname` | A rule matches the exact hostname and no other subdomain. One rule can list several hostnames. | Built | Built | Built |
| Match the beginning of a link<br>`rules.match-prefix` | A rule matches the start of the link, compared without the scheme and a leading www. | Built | Built | Built |
| Match text anywhere in a link<br>`rules.match-contains` | A rule matches text that occurs anywhere in the link. | Built | Built | Built |
| Match a regular expression<br>`rules.match-regex` | A rule matches a regular expression against the link without its scheme. An invalid expression is reported in the editor. | Built | Built | Built |
| Match the app a click came from<br>`rules.source-apps` | A rule can require that the click came from one of several apps. With link matchers in the same rule, both must match. Terminals and a few apps cannot be detected, and the editor says so. | Built: The sender of the link's Apple event or the program that started it; the app in front is a guess | Built: The program that started Viareto for the link; the app in front is a guess | Built: The caller on the session bus or the program that started Viareto; the active window on X11 and Plasma is a guess |
| Match links that arrive from a nearby device<br>`rules.airdrop` | A rule can apply only to links received through AirDrop. Link matchers are then optional. | Built: Links that the system's sharing service delivers | Not available: Windows has no AirDrop, and links from Nearby Sharing carry no mark of their origin | Not available: No desktop service delivers links from nearby devices with a mark of their origin |
| Apply rules in the user's order<br>`rules.order` | Rules apply from top to bottom and the first match wins. Each rule runs before or after the built-in app rules. | Built | Built | Built |
| Send a matched link to any destination<br>`rules.targets` | A rule opens a browser, a profile, a private window, any app, the prompt or a shortcut, with options for a new window and for the background. | Built | Built | Built |
| Edit rules in the settings<br>`rules.editor` | Rules are added, edited, duplicated, reordered, deleted and removed all at once. A sample link tests the matchers, and help text explains each matcher type. | Built | Built | Built |
| Move rules between machines<br>`rules.import-export` | Rules are exported to a file and imported from one. | Built | Built | Built |
| Rewrite the link of a matched rule<br>`rules.transform-script` | A rule can rewrite its link with a script after it matched. The script sees the link and the source app. | Built | Built | Built |
| Run an automation as a rule's destination<br>`rules.shortcut-target` | A rule can run a shortcut instead of opening a browser. The shortcut gets a context file with the link, the source app, the held keys and the rule. | Built: A shortcut of the Shortcuts app, through its command-line program | Built: A program or script that the user names | Built: A program or script that the user names |

## Links that open in desktop apps

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Open web app links in the desktop app<br>`apps.desktop-apps` | Links to about thirty services for meetings, chat, design, projects, music and social networks open in the service's desktop app. Each service has a chooser: its app, a specific browser, or off. | Built: Apps found by the link scheme they declare | Built: Apps found by their registered link scheme | Built: Apps found by the link scheme in their desktop entry |
| Send a service to an app of the user's choice<br>`apps.alternatives` | A service without an app of its own, or with several clients, can go to a chosen app or browser: a meeting service to a Chromium browser, video and social links to third-party clients. | Built | Built | Built |

## Link processing

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Unwrap redirect and link-protection wrappers<br>`links.unwrap` | Resolves known redirect and link-protection wrappers to the link inside them, without a network request. | Built | Built | Built |
| Expand shortened links<br>`links.expand` | Follows shortened links and redirect services to their destination, with a deadline per step, a built-in list of services and the user's own list. It can be turned off. | Built | Built | Built |
| Remove tracking parameters<br>`links.tracking` | Removes more than 200 tracking parameters when a link opens, with special handling for a few sites. It is on by default. | Built | Built | Built |
| Upgrade links to HTTPS<br>`links.https` | An option upgrades http links that no rule handles to https, except local addresses. | Built | Built | Built |
| Rewrite every link with a script<br>`links.global-script` | A script can rewrite every link after cleanup and before the rules. When it fails or runs too long, routing continues with the link as it was. | Built | Built | Built |
| Test a script before using it<br>`links.script-editor` | The script editor runs the script on a test link, shows console output, and can copy or open the result. | Built | Built | Built |

## Clipboard

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Open the link on the clipboard<br>`clipboard.open` | A menu command opens the copied link. Two global shortcuts do it with the primary and with the alternative browser. | Built | Built | Built |
| Clean a link when it is copied<br>`clipboard.clean-links` | An option removes tracking parameters from a link when the user copies it. | Built: Pasteboard change observation | Built: Clipboard format listener | Built: Selection events on X11 and XWayland; the data-control protocol on Wayland |
| Copy an email address without its scheme<br>`clipboard.mailto` | An option removes the leading mailto: from a copied email address. | Built: Pasteboard change observation | Built: Clipboard format listener | Built: Selection events on X11 and XWayland; the data-control protocol on Wayland |
| Make a copied music link work for every service<br>`clipboard.music-links` | An option converts copied song and album links of four music services to a link that opens in the recipient's own service. | Built: Pasteboard change observation | Built: Clipboard format listener | Built: Selection events on X11 and XWayland; the data-control protocol on Wayland |

## Menu bar and tray

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Control routing from the menu bar or tray<br>`tray.item` | A menu bar item lists the shown browsers to set the primary one, and opens the clipboard link, the history, the log and the settings. | Built: Status item in the menu bar | Built: Notification area icon | Built: Status notifier item; on a desktop without a tray, a menu button in the settings |
| Start a browser from the menu<br>`tray.launch-browsers` | With a modifier key, a click or a number shortcut in the menu starts the browser or profile instead of selecting it. | Built | Built | Built |
| Choose the icon<br>`tray.icon-style` | The icon is one of several styles, or the icon of the current primary browser. | Built | Built | Built |
| Hide the icon<br>`tray.hide-icon` | The icon can be hidden. Starting the app again shows it for a few seconds. | Built: Starting Viareto again opens the settings, where the icon can be shown | Built | Built |
| Open the menu with a shortcut<br>`tray.menu-shortcut` | A global shortcut opens the menu. | Built: System hot keys | Built: System hot keys | Built: As the shortcuts of the settings. The same menu from GTK, because a panel cannot be asked to open its own |

## History and log

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Keep a history of opened links<br>`history.recent` | An option keeps the last 100 opened links with their source app in a history window. | Built | Built | Built |
| Show why a link went where it went<br>`history.log` | A log window shows each step for a link while it is open: received, expanded, cleaned, transformed, matched rule, prompt, opened, and errors. | Built | Built | Built |

## System integration

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Start at login<br>`integration.launch-at-login` | An option starts the app at login, so links are routed without a delay. | Built: Login item service | Built: Startup entry of the user | Built: XDG autostart entry, which the desktop's portal writes for a sandbox |
| Take a page handed over from another device<br>`integration.handoff` | A page handed over from an iPhone, iPad or another Mac opens through the router. | Built: Web browsing user activity | Not available: Handoff exists only between Apple devices | Not available: Handoff exists only between Apple devices |
| Send a link from another app's share menu<br>`integration.share` | A share extension sends links from any app's share menu to the router. | Built: Share extension, which the user turns on in System Settings | Planned ([#179](https://github.com/stokaro/viareto/issues/179)): Share target, which needs a packaged app identity | Built: A share plugin on KDE Plasma; other desktops have no share menu |
| Open the links in selected text<br>`integration.services` | Two system services open the links in selected text: directly, and with the prompt. | Built: Services menu entries | Not available: Windows has no system menu that hands selected text to another app | Not available: No desktop has a system menu that hands selected text to another app |
| Send a page or link from inside a browser<br>`integration.browser-extension` | A toolbar button and context menu items in a browser extension send the current page or a link to the router. An option forces the prompt for them. | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Safari and for Chromium and Firefox browsers | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Chromium and Firefox browsers | Planned ([#34](https://github.com/stokaro/viareto/issues/34)): Extensions for Chromium and Firefox browsers |
| Take commands through a URL scheme<br>`integration.url-scheme` | A URL scheme opens one or more links, optionally with the prompt, in a given app, a profile or a private window, and can start the default browser. | Built: Scheme in the application's property list | Built: Protocol registration | Built: Scheme handler in the desktop entry |
| Change the primary browser with a focus mode<br>`integration.focus-filter` | A Focus filter sets the primary browser while a Focus is active and restores the previous one afterwards. | Built: Focus filter, from macOS 13 on | Not available: Windows runs nothing of an app when a focus session begins. A mode can follow the session instead | Not available: No desktop has a focus mode that apps can join |

## Automation

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Offer actions to the system's automation app<br>`automation.shortcuts` | Shortcuts actions open links in a chosen browser, get and set the primary and the alternative browser, start a browser or a profile, remove tracking parameters and read a rule's context file. | Built: Shortcuts actions through App Intents, from macOS 13 on | Not available: Windows has no automation app that takes actions from other apps; the command-line program has the same operations | Not available: No desktop has an automation app that takes actions from other apps; the command-line program has the same operations |
| Do the same from the command line<br>`automation.command-line` | The primary and the alternative browser can be changed from the command line through the system's settings tool. | Built: viareto-cli | Built: viareto-cli | Built: viareto-cli |

## Settings

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Change everything in a native settings window<br>`settings.window` | A settings window has panes for browsers, apps, rules, extras and advanced options. | Built: AppKit settings window | Built: Windows settings window | Built: libadwaita preferences window |
| Keep, back up and reset settings<br>`settings.store` | Settings survive updates and a change of edition, can be exported and restored as a whole from the command line, and can be deleted with all data. | Built | Built | Built |
| Record global shortcuts<br>`settings.shortcuts` | Global shortcuts are recorded in the settings. A shortcut the system already uses is refused with the reason. | Built: System hot keys with a native recorder | Built: System hot keys with a native recorder | Built: X11: keys grabbed from the server, with a native recorder. Wayland: the desktop assigns the keys through the GlobalShortcuts portal, where it has one |
| Guide the first run<br>`settings.first-run` | A welcome window explains the app, offers start at login and asks to become the default browser. | Built | Built | Built |
| Help with a support request<br>`settings.support` | A feedback command and a debug report collect what support needs. Crash reports go to a crash reporting service. | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) | Planned ([#49](https://github.com/stokaro/viareto/issues/49)) |

## Distribution and licensing

| Feature | Reference behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Install like any other app<br>`distribution.packages` | Sold in the Mac App Store, with a trial as a direct download. | Planned ([#40](https://github.com/stokaro/viareto/issues/40)): Signed and notarized disk image; the Mac App Store | Built: Installer for one user, and an archive | Built: deb and rpm packages, and an archive |
| Try before buying<br>`distribution.trial` | The trial has every feature and shows a reminder every 12 hours. Settings carry over to the paid version. | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) | Planned ([#47](https://github.com/stokaro/viareto/issues/47)) |
| Stay up to date<br>`distribution.updates` | The store version updates through the store. The trial does not update itself. | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): Store updates, and an updater for the direct download | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): An updater for the installer | Planned ([#46](https://github.com/stokaro/viareto/issues/46)): Package repositories, and the portable format's own update |

## Beyond the reference

| Feature | Behavior | macOS | Windows | Linux |
| --- | --- | --- | --- | --- |
| Say where a link went<br>`routing.notices` | A notice says where a link went and why. The user chooses whether it comes never, when a link could not open where it should, for links that a rule opened, or for every link, and a rule can be left out. From the notice the user opens the link in another browser too, or edits the rule. The menu has the last links with the same two commands. Links of the same moment share a notice, and it names the host unless the user wants the whole address. | Built: A notification of the system | Built: A notification of the system | Built: A notification of the desktop |
| Notice when another app becomes the default browser<br>`routing.default-lost` | When another app takes the links, or only those of http or https, one notice says which app it is, and the icon has a mark until the links are back. The user can turn the warning off. Viareto never takes the links back by itself. Before the user removes Viareto, it gives the links back to the browser from before. | Built: Looks every five seconds, because the system does not tell it; a notification of the system; macOS asks before it gives the links back | Built: Waits for a change of the user's choice in the registry; a notification of the system; Windows asks which browser gets the links | Built: Waits for a change of the lists of default apps; a notification of the desktop; writes the browser from before back |
| Open in the browser that runs<br>`routing.running-browser` | The primary browser, the alternative one and the destination of a rule can be the running browser: the first one of a list that has a window. The user chooses the list, its order, and where the link goes when none of them has a window. An entry can name a profile; Viareto does not guess which profile is in use. The log and the notice say why it was this browser. | Built: By the windows that the system lists. macOS 26 keeps a closed window of some browsers in that list, so such a browser counts until it quits | Built: By the windows on the screen and in the task bar | Built: By the windows on X11, on Plasma and on compositors with wlr-foreign-toplevel. GNOME under Wayland does not tell them, so a browser counts there while its program runs |
| Open in the browser that was used last<br>`routing.last-used-browser` | The same places can be the browser that was in front last, out of a list of the user. Viareto hears from the system which app comes to the front, keeps that in memory while it runs and writes it nowhere. Until one of the browsers was in front, the link goes where the user wants it in that case. | Built: The system reports each app that comes to the front | Built: The system reports each window that comes to the front | Built: The active window on X11 and on Plasma, and the activated one on compositors with wlr-foreign-toplevel. GNOME under Wayland does not tell it, and the settings do not offer it there |
| Ask with a short list<br>`routing.short-list` | The same places can be a list for the picker, which then shows only those browsers and apps in the order of the user. When only one of them is installed, it opens the link without a question. | Built | Built | Built |
| Switch browsers and rules by mode<br>`routing.modes` | The user defines modes such as Work, each with its own primary and alternative browser, and limits rules to modes. One mode is in force. The menu, a shortcut and viareto-cli switch it, and the menu says which one it is and why. The log names the mode of each link. A link cannot switch the mode. | Built: The filter of a Focus can choose the mode, from macOS 13 on | Built: A focus session can choose the mode, from Windows 11 on | Built |
| Switch the mode by the time<br>`routing.mode-schedule` | A mode can have times: days of the week with a beginning and an end, also past midnight. What the user switches by hand holds until the next of these times. | Built | Built | Built |
| Use one browser for a while<br>`routing.for-a-while` | The menu and viareto-cli set the primary browser for 30 minutes, two hours or another time. Then it is the one from before again. The menu shows the time that is left and offers more time or the end. | Built | Built | Built |
| Answer all waiting links in one window<br>`picker.waiting-links` | Links that arrive before the first one has an answer stand in one list with check marks. One choice opens all of them or a part, and another window gives each link a destination of its own. What has no answer yet is in the menu, also after a restart. | Built | Built | Built |
| Leave the keyboard to a user who types<br>`picker.unasked` | When a program opens a link that nobody has clicked, the picker appears without the keyboard, so the text that the user types goes on to their window and chooses no browser. A click or the menu gives the picker the keyboard. | Built: A panel that is not the key window; Viareto gives the front back to the app that had it | Built: A window that is shown without activation | Built: A window with no user time on X11, a surface without a keyboard on Wayland. GNOME gives every new window the keyboard, so the picker takes no key there until nobody has typed for a second, and that text is lost |
| Show the browsers as a list<br>`picker.list-layout` | The picker can have a list in the place of the row of icons: a line for each browser, profile and app with its icon, its name and its keys. A long list scrolls, and the keyboard scrolls with it. Everything that the row does works in the list. | Built: Buttons without a border in an NSScrollView | Built: Subtle buttons in a ScrollViewer | Built: Flat buttons in a GtkScrolledWindow |
| Find a browser by typing<br>`picker.filter` | Typing in the picker leaves the browsers, profiles and apps with these words in their name. Return opens the first one, and the digits belong to those that are left. A letter that the user gave to a browser opens it as long as nothing has been typed, and Control or Command with F goes into the field at once. A screen reader says how many are left. | Built: NSSearchField | Built: AutoSuggestBox | Built: GtkSearchEntry |
| Make a rule with a check box<br>`picker.always-control` | A check box with the name of the site makes a rule of the choice, for those who do not know the key and the menu for it. When a rule for the site exists, the picker says where it opens the links, and another choice changes it. | Built | Built | Built |
| Mark the last choice for a site<br>`picker.last-choice` | With the option on, the picker marks the browser that the user chose the last time for the site, and Return opens it. It never opens by itself. With the option off, nothing about the choices is stored. | Built | Built | Built |
| Add a browser that Viareto does not know<br>`browsers.own-file` | What Viareto knows about browsers is data: the names of each one, its family and the folder with its profiles, and how that was checked on each system. A file of the user with the same form adds browsers and replaces entries. The diagnostics say what the file changes, or which mistake it has. A browser without an entry opens links, without profiles and private windows. | Built: `browsers.json` beside the settings, read at the start | Built: `browsers.json` beside the settings, read at the start | Built: `browsers.json` beside the settings, read at the start |
| Find rules that do not do what they should<br>`rules.checks` | Viareto says when no link can match a rule, when an earlier rule takes its links or does the same, and when its browser, profile or app is gone. The editor shows it while the user types and offers the correction or the place above the other rule. It asks before it saves a rule that never matches, that covers an ending such as co.uk, or that looks for a very short text. The list of the rules, the diagnostics and viareto-cli rules check have the findings too. The order of the rules stays the user's. | Built | Built | Built |
| Combine conditions and leave links out<br>`rules.joins` | The conditions of a rule are needed one of each kind, all of them or any of them. Exceptions leave out links that the rule would match, by the same conditions and by the app. The editor explains the choice and tries it with a link. | Built | Built | Built |
| Match by the held keys<br>`rules.held-keys` | A rule applies only while exactly these modifier keys are down, or while none is. The key for the alternative browser comes before every rule, so the editor does not offer it. | Built: The keys at the moment of the click | Built: The keys at the moment when Viareto gets the link | Built: On X11. Wayland tells the held keys only to the window with the keyboard, so the editor does not offer it there |
| Match by the way a link came<br>`rules.ways` | A rule applies only to links that came one way, such as a click, the clipboard, the share menu, the browser extension or an automation. The editor offers the ways that the system has. | Built | Built | Built |
| Match by the title of the window<br>`rules.window-title` | A rule applies only when the window in which the user clicked has a text in its title, such as the name of a workspace. The title is read when a link comes and a rule needs it, and it is stored nowhere. | Built: The focused window of the app, through the accessibility interface; macOS asks for the permission when the user wants it | Built: The window in front, or the next one of the app | Built: The active window on X11 and on Plasma. Other desktops on Wayland do not tell it, and the editor does not offer it there |
| Match a site in any country<br>`rules.match-site` | A rule matches the name of a site under every ending of a registry, such as youtube.com and youtube.co.uk, and not a name below another site. The endings come from the Public Suffix List. | Built | Built | Built |
| Match by a parameter of the link<br>`rules.match-parameter` | A rule applies only when the link has a parameter, with any value, with one value or with one that fits a pattern. It comes on top of the condition about the address. | Built | Built | Built |
| Keep a link closed, or copy it<br>`rules.closed` | A rule can have "Do not open" or "Copy the link" as its destination. A notice names the rule and can open the link all the same, and the menu has the link too. Nothing but a rule can keep a link from opening. When a link cannot be copied, it opens. | Built | Built | Built: The command-line program cannot copy, because the copy would go with it, and opens the link |
| Launch arguments and app windows<br>`rules.launch-arguments` | A rule or a browser in the list has arguments for the start of the browser, each passed as it is. A rule can show a page in a window without tabs, in the browsers that have such windows. Arguments from a file do not count before the user has allowed them. | Built | Built | Built |
| Take over the rules of another link router<br>`rules.import-routers` | The settings of Finicky, Browsers and Browser Picker become rules of Viareto, with the default browser and the order of the list when the user wants them. Nothing in a file is run. The user sees what is added, what works in another way and what stays behind, each with the reason. A rule whose browser is not here is added switched off. | Built: The page Rules, the welcome window when a router is set up here, and the CLI | Built: The page Rules, the welcome window when a router is set up here, and the CLI | Built: The page Rules, the welcome window when a router is set up here, and the CLI |
| Open Slack links in the right workspace<br>`apps.slack-workspaces` | Links to channels, messages, threads, people, files and canvases of Slack open in the desktop app, in the workspace of the link, when the app is signed in there. Links of other workspaces open in the browser. A rule, or the row of Slack on the page Apps, can name one workspace. | Built: The list of the app. The edition of the App Store has it in a container, and Viareto reads that only with Full Disk Access | Built: The list of the app, also of the edition of the Microsoft Store | Built: The list of the app, also of the editions from Snap and Flathub |
| Find out why links do not arrive<br>`settings.diagnostics` | A page of the settings and viareto-cli doctor look at everything that a link needs on its way: the registration, the default browser, the running application, the settings, the browsers and their profiles, the rules, the picker and the source app. Each problem has a plain sentence and the way to put it right. A test link goes through the system and comes back without opening a browser. | Built | Built | Built |

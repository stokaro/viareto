# Rules

How Viareto decides where a link goes. `viareto-cli route LINK` shows the decision for one link, and `viareto-cli rules test LINK` shows which rule matches and why the ones before it do not. `viareto-cli rules check` finds [rules that do not do what they should](#rules-that-do-not-do-what-they-should).

## The order of a decision

1. A request that names its destination or asks for the picker gets it. Rules are not consulted.
2. While the key for the alternative browser is held, the link goes to the alternative browser. This wins over every rule. For a link from the browser extension the key means [something else](browser-extension.md#asking-for-every-link-of-the-extension).
3. Rules apply from the top. The first one that matches decides. [Rules of an organization](managed-settings.md) come before those of the user. A rule that is limited to other [modes](modes.md) than the one in force is passed over. A rule comes before the desktop apps of the services, unless its `position` is `after-apps`.
4. A link of a known service, such as a meeting or a channel, opens in the service's desktop app or where the user sends that service. See [Desktop apps](#desktop-apps). The rules with the position `after-apps` come next.
5. Every other link opens in the primary browser of the [mode](modes.md) in force. A Focus or the user can put [another one in its place for a while](modes.md#a-browser-for-a-while). Until one is chosen, it is the first browser in the list.

A destination can [name several browsers](#one-of-several-browsers). Which of them gets the link is decided last, when everything about the link is known.

Before the rules the link is unwrapped, expanded and cleaned, so a rule for `example.com` also matches a link to it inside a "safe link" wrapper. The HTTPS upgrade comes after the rules and only changes links that no rule handled.

- **Unwrapping** needs no network. Mail protection services check a link when their redirect page opens, so Viareto skips that check. With "Use the destination for the rules only" (`links.open_protected`) the browser gets the link as it came.
- **Expanding** is the only step that uses the network, and only for the shortening services that Viareto knows and those in `links.expand_hosts`. One server gets 2 seconds to answer, and one link causes at most five requests. It ends earlier when a server repeats or when the next address is a sign-in page. After that the link goes on as far as it got.
- **Cleaning** removes tracking parameters from the query. A fragment, the part after `#`, goes only when it consists of campaign parameters alone, as in `#utm_source=x&utm_medium=y`. Every other fragment stays, also a text highlight (`#:~:text=`), because it names a place in the page.

When a request goes straight to the picker, Viareto can show the browsers it just found for the decision. It checks again after a launch, for a delayed question and when the user chooses a destination. Each new request looks for browsers again.

### Free mode in the desktop tests

While the 14-day trial is active, the [test desktop](interface.md#free-mode-in-the-desktop-tests) applies the user's rules just as it does after a purchase. It checks the deadline before handling an incoming link or a picker response, including after sleep. At expiration it keeps the waiting links, the choices that are still available and the underlying rules. A purchase confirmed at the deadline keeps access uninterrupted, including any assignments made in the window for individual links.

In free mode the test desktop prepares a temporary view of the settings before the decision. It keeps managed rules and skips custom rules. Built-in services still work. When the browser chosen for a service is outside the pair, the picker asks where to open its web link. Silently using the primary browser could send a meeting to a personal profile. The same check applies to the primary and alternative destinations, a mode, a temporary override and an explicit request. An application that the router identifies as a browser counts as that browser's default profile. Other desktop applications remain available. A managed setting remains in force.

A search, automatic group or saved shortlist cannot add a third browser. In particular a running application is a different destination from a profile in that application. If a browser cannot launch, [the usual fallback](#the-order-of-a-decision) can still deliver the remaining links outside the pair. This matters when both profiles belong to one failed browser. The preview never writes the reduced choices or rules to disk. Ordinary builds and the CLI keep the decision above.

## Conditions

A rule has conditions, source apps, or both. A condition is a matcher: a type and one or more values, and one of the values has to fit. A rule with only source apps matches every link from those apps. A rule without conditions and apps never matches.

| Type | Matches | Example |
| --- | --- | --- |
| `domain` | The domain and all its subdomains | `x.com` matches `x.com` and `blog.x.com`, not `notx.com` |
| `hostname` | This host only | `x.com` matches `x.com`, not `blog.x.com` |
| `site` | [The site under any ending](#a-site-in-any-country) | `youtube` matches `youtube.com` and `m.youtube.co.uk` |
| `prefix` | The beginning of the link | `github.com/stokaro/` |
| `contains` | Text anywhere in the link | `/issues/` |
| `parameter` | [A parameter of the link](#parameters) | `account=work` matches `?tab=1&account=work` |
| `regex` | A regular expression | `^github\.com/[^/]+/[^/]+/pull/\d+` |
| `keys` | [Exactly these modifier keys are held](#held-keys) | `control+alt`, `none` |
| `channel` | [The link came this way](#the-way-a-link-came) | `airdrop` |
| `window-title` | [The text is in the title of the window](#the-title-of-the-window) | `Team Acme` |

The first seven are about the link. They compare it without its scheme, without a user name and password, and without a leading `www.`. `domain`, `hostname`, `site`, `prefix` and `contains` ignore case. An internationalized host matches in its readable form and in its `xn--` form. `domain` and `hostname` accept a port, as in `localhost:3000`; without one, every port matches.

### Local web pages

An HTML or XHTML page that is opened in the file manager is a link too, such as `file:///Users/me/Reports/a%20page.html`. Viareto does not unwrap, expand, clean or upgrade it. Rules and scripts see it.

It is compared by its path. The value of `prefix` can be a folder the way the system writes it, for example `/Users/me/Reports/` or `C:\Users\me\Reports\`. `contains` and `regex` see the path with `/` between the folders and `%20` for a space, on Windows with a `/` before the drive: `/C:/Users/me/Reports/a%20page.html`. `domain`, `hostname` and `site` match no local page.

An app that is not a browser gets a local page only through a rule. A [`viareto:` command](url-scheme.md) cannot give a file to one.

### A site in any country

`site` is the name that somebody has registered, without its ending: `youtube` matches `youtube.com`, `www.youtube.co.uk` and `m.youtube.de`. It does not match `youtube.example.com`, whose site is `example`, or `notyoutube.com`.

The endings come from the [Public Suffix List](https://publicsuffix.org), from the part with the endings of the registries. The other part has companies whose customers get a name below theirs, such as `github.io`. There a name says nothing about its owner, so `youtube.github.io` belongs to the site `github`. An address, `localhost` and a name with an ending that no registry has, such as `wiki.corp`, have no site.

Anybody can register a name under an ending that is still free. A site under all endings is not always the same company, so a list of `domain` values is better for a rule where that matters.

The list is as old as the version of Viareto. [The development page](development.md#the-endings-of-sites) says how it is renewed.

### Parameters

`parameter` looks at the query, the part after `?`. It has a name, or a name and a value:

| Condition | Matches | Does not match |
| --- | --- | --- |
| `account` | `?account=work`, `?account=`, `?a=1&account` | `?Account=work`, `#account=work` |
| `account=work` | `?a=1&account=work`, `?account=home&account=work` | `?account=workshop` |
| `account=team-*` | `?account=team-7` | `?account=my-team-7` |
| `q=a b` | `?q=a%20b`, `?q=a+b` | `?q=ab` |

- The order of the parameters does not matter. When a link has one several times, one of them is enough.
- Name and value are compared as they read after percent-decoding, and upper and lower case differ. A plus sign fits a space and itself.
- `*` in the value stands for any text. A value with a real asterisk needs a regular expression.
- One condition has one parameter. A rule that needs two of them joins its conditions by `all`.
- Rules see the link after unwrapping and cleaning. A tracking parameter such as `utm_source` is gone then, and the checks say that a condition with it never matches.

A parameter is a kind of its own [beside the address](#how-conditions-belong-together). So a rule with a domain and a parameter needs both.

### Regular expressions

The engine is Rust's [`regex`](https://docs.rs/regex/latest/regex/#syntax). It takes time in proportion to the length of the link, so no expression can hang a click. In exchange it has no look-around (`(?=…)`, `(?!…)`, `(?<=…)`) and no backreferences (`\1`), which the reference application's engine has. An expression that uses them is reported as an error when the rule is checked and never when a link is clicked.

An expression matches anywhere in the link unless it has `^` or `$`, and it is sensitive to case. `(?i)` at its start ignores case.

### Source apps

Viareto knows the app a click came from with certainty, as a guess, or not at all. It is certain when the system names the program that sent the link, or when that program started Viareto. The guess is the app whose window was in front, and it is wrong when a program in the background opened the link. On Plasma most answers are a guess, because Plasma starts the browser itself and does not say for whom. A rule with source apps only accepts a certain answer. `accept_likely_source` accepts a guess too. A link from an unknown app fits no rule with source apps.

`app` is the identity of the app: the bundle identifier on macOS and the name of the desktop entry on Linux. On Windows it is the identity of an app from a package, the name under which a browser or an app has registered itself for links, or the name of the program such as `slack.exe`. None of them changes with an update of the app. A rule keeps an identity that this computer does not know. [The platform notes](reference/platforms.md#the-app-a-click-came-from) have what was tried in real apps.

### Held keys

`keys` has the modifier keys `shift`, `control`, `alt`, `meta` and `fn`, joined with `+`. `meta` is Command on macOS and the Windows key on Windows. The rule matches while these keys and no others are down, so `shift` does not match a click with Shift and Option. `none` matches a click without any of them.

The key for the alternative browser opens it before any rule is looked at. The editor does not offer that key, and the checks say that a condition with it never matches. Some apps do something else when a key is held during the click, and then no link comes at all. [The platform notes](reference/platforms.md#held-keys-and-the-locked-screen) have what was tried in real apps.

Viareto knows the keys at the moment when it gets the link, not at the moment of the click. They are not known under Wayland, where only the window with the keyboard learns them, and when macOS does not answer within half a second. A condition about keys does not match then, and the editor does not offer it.

### The way a link came

`channel` is one of `click`, `file`, `handoff`, `airdrop`, `share`, `services`, `clipboard`, `extension`, `page`, `url-scheme`, `automation` and `command-line`. The editor offers the channels available on this system. `handoff`, `airdrop`, `services` and `automation` are on macOS only. On Windows, `share` requires the [packaged share target](share-menu.md#windows-11). The MSI and the archive preserve a saved condition from that edition and show it disabled. A Windows share has no known source app.

`page` is a link that was [clicked on a page](browser-extension.md#links-that-are-clicked-on-a-page) of a browser with the extension. A link from AirDrop, from Handoff or from the clipboard has no source app, so a rule that needs one of these channels and an app matches nothing. For a link from the Services menu the app in front is a guess.

### The title of the window

`window-title` is a text anywhere in the title of the window in which the user clicked. Case does not matter. It can tell two workspaces or two accounts of the same app apart, when the app writes them into the title.

Viareto reads the title when a link comes and a rule that is switched on asks for it, once per link. It does not store the title, and neither the history nor the log has it. The title is unknown when the app of the click is unknown.

- **macOS** shows the titles of other windows only to an app with a permission that is under Privacy & Security in the settings of the system. Its name is "Accessibility" up to macOS 26, "Device Control and Data Access" from 27.0 to 27.2, and "System & App Protection Override" from 27.3 on. The page "Accessibility" of 27.3 is for assistive apps only. There the user can also choose the apps that Viareto may read. The editor has the button that lets macOS ask, and Viareto never asks without it. The question of macOS speaks of controlling the computer, because there is no smaller permission for this. Viareto uses it for the title and for nothing else. Without the permission the condition does not match.
- **Windows** needs no permission. The window is the one in front when it belongs to the app, and the next one of the app otherwise.
- **Linux** tells the title of the active window on X11 and on Plasma. No other desktop on Wayland tells it, and the editor does not offer the condition there.

## How conditions belong together

There are six kinds of conditions: about the address of the link, its parameters, the held keys, the way, the title, and the source apps. `match` says how many of them a rule needs:

| `match` | In the editor | The rule matches when |
| --- | --- | --- |
| `each` | One of each kind | Of every kind that the rule has, one condition fits. This is the default |
| `all` | All of them | Every condition fits. The source apps are one condition together, because a click has one app |
| `any` | Any of them | One condition or one source app fits |

`except` has conditions and source apps of its own. When one of them fits, the rule leaves the link out, whatever `match` is, and the next rule is looked at. There are no groups inside groups. A rule that needs them can be written as two rules.

| Rule | Link or click | Matches |
| --- | --- | --- |
| `each`: domain `a.example`, domain `b.example` | `https://b.example/` | yes |
| `each`: domain `a.example`, app Chat | `https://a.example/` in Mail | no |
| `each`: domain `a.example`, parameter `x=1` | `https://a.example/?x=2` | no |
| `each`: domain `a.example`, contains `/x`, keys `shift` | `https://a.example/` with Shift | yes |
| `all`: domain `a.example`, contains `/x` | `https://a.example/` | no |
| `all`: domain `a.example`, contains `/x` | `https://a.example/x` | yes |
| `all`: domain `a.example`, apps Chat and Mail | `https://a.example/` in Mail | yes |
| `any`: domain `a.example`, app Chat | `https://c.example/` in Chat | yes |
| any of them, except contains `/x` | `https://a.example/x` | no |

What Viareto does not know counts as not fitting, in the conditions and in the exceptions. A rule with the exception `keys: shift` matches under Wayland. A guessed app fits an exception only when the rule accepts a guess. When an exception has a mistake, such as an expression that is not valid, the rule never matches, because it could take links that the user wanted to leave out.

## Destinations

A browser, a browser profile, a [container of Firefox](browser-extension.md#the-containers-of-firefox), a private window, any app, a [workspace of Slack](#workspaces-of-slack), the picker, or an [automation](automation.md), which is a shortcut on macOS and a program elsewhere. A rule can also [keep its links closed or copy them](#links-that-do-not-open). It can ask for a new window, for an [app window](#app-windows-and-launch-arguments) and for opening in the background. The editor offers only the options of the chosen destination. An option that a rule has and its destination does not is left out, and the log says so. A link for a profile that is gone opens in the browser without one, with a message. While the browser's list of profiles cannot be read, the profile in the rule is used as it is.

The user can have [a notice](interface.md#where-a-link-went) for each link that a rule opened. "Say where its links went" takes a single rule out of that. The editor has it for every destination but the picker, because a link that asks has no such notice.

Opening in the background is a request, and the browser has the last word. On macOS a browser of the Chromium family can come to the front anyway, and Firefox does when it gets the link as an argument, as for a private window. On Windows and Linux the browser and the window manager decide.

When a destination cannot be used, because it was removed or does not start, the link opens in the primary browser and a message says why. If the primary browser fails, the first other browser in the list gets the link. There is one such step. After it the message says that the link did not open.

The [Mac sandbox build](development.md#try-the-macos-sandbox) can open links in the profiles of [Chrome, Chromium, Brave and Vivaldi](decisions/mac-browser-profiles.md). It can use profiles of other browsers, private windows and browser switches only with [the script that the user adds](decisions/mac-browser-profiles.md#the-script). The same rules for unavailable destinations and ignored options apply to settings from the standard edition. A missing profile opens the browser without the profile and reports why. Viareto never passes a link to a Chromium web app that needs unsupported launch arguments.

### Rules from another system

Settings that [several computers share](settings.md#several-computers) can have rules from another system. A rule without a destination on this one matches nothing. The list and the editor say "No destination yet", and the diagnostics name the rule. Choose a destination, and the rule works here too. It keeps the other one there.

### Links that do not open

Two destinations open nothing. Only a rule can have them.

| In the editor | `type` | What happens to the link |
| --- | --- | --- |
| Do not open | `nothing` | Nothing |
| Copy the link | `copy` | It goes to the clipboard, without its tracking parameters and after the script of the rule. Links that come together stand on a line each |

A link that vanishes without a word would look like a mistake. So [a notice](interface.md#where-a-link-went) names the rule, also at the level "When something failed", and has "Open Elsewhere…" for a link that is wanted all the same. "Say where its links went" turns the notice off for one rule, and the level "Never" for all. The last links in the menu and the log have the link in any case. The history does not, because it has what opened.

When the clipboard does not take a link, the link opens like any other whose destination fails. `viareto-cli open` cannot copy on Linux: a copy there is gone when the program that made it ends. The application has no such limit.

A [page of the browser extension](browser-extension.md#links-that-are-clicked-on-a-page) that asks about such a link stays as it is.

### App windows and launch arguments

"Open as an app window" shows a page in a window without tabs and an address bar, by the switch `--app=` of Chromium. A browser that does not know the switch would open nothing, so only the browsers in which it was tried have the option. [platforms.md](reference/platforms.md#app-windows-of-a-page) has the list. A link that Viareto opens as an app window gets a window of its own.

"Launch arguments" go to the program of the browser, one on each line. A browser of the Chromium or the Firefox family can have them in two places: in a rule, and on the page Browsers for a browser, a profile or a private window whenever Viareto starts it. Those of the page Browsers come first.

- Every line is one argument and is passed as it is. No shell reads it, so quotation marks, spaces, `$` and `;` have no meaning.
- `{link}` stands for the link. Without it the link comes after the arguments. With it the browser starts once for each link.
- A browser that runs already hands the link to its first process, and that one leaves out some arguments, such as the size of the window. Which ones is up to the browser.
- When Viareto cannot pass arguments to a browser, the page Browsers and the editor do not have the field.

An argument can make a browser run another program or load an extension. Arguments from a file, from another router or from the settings of another computer therefore do not count until the user has read them and switched on "Allow these arguments". A rule from a [rules file](#rules-in-a-file) or from another router is off until then. In imported settings the rule or the browser opens its links without them.

### One of several browsers

The primary browser, the alternative one and the destination of a rule can be chosen at the moment of the click. Each of the three kinds has a list of browsers in the order of the user, where an entry can be a profile or a private window, and a place for the case that none of them applies.

| `type` | Which browser gets the link | Without a list |
| --- | --- | --- |
| `running` | The first one of the list that has a window | Every shown browser counts, in the order of the settings |
| `last-used` | The one that was in front last | Every shown browser counts |
| `shortlist` | The picker asks, with the entries of the list and nothing else. When one alone is installed, it opens the link without a question. An app can be in this list too | The destination cannot be used |

- **Running** means a window in the session of the user, also a minimized or a hidden one. A program without a window does not count: macOS keeps a browser after its last window is closed, and Edge starts itself with Windows. [platforms.md](reference/platforms.md#which-browser-runs-and-which-was-in-front) says how each system tells that. GNOME under Wayland does not, so a browser counts there while its program runs. The option of the picker for running browsers (`picker.running_only`) means the same.
- **Used last** comes from the messages of the system about the app in front. The application that stays open keeps them in memory, so nothing is known from before its start, and nothing is written down. `viareto-cli open` has heard no messages. Under GNOME on Wayland there are none, and the settings do not offer this kind there. Viareto does not guess: the link then goes to the place for the case that none applies.
- **Profiles.** An entry without a profile opens the link the way the browser does by itself. Viareto does not guess which profile is in use, because no system tells it.
- **None applies.** `otherwise` names a browser, a profile, an app or the picker. Without it the link goes to the primary browser, and for the primary browser itself to the first shown one. It cannot be another list. That is no failure and has no message, but the log, the notice and the history's entry are about the browser that got the link, and the log and the notice say why: "Safari, because it was running".
- An entry that is not installed is left out. When none of the entries is, the destination cannot be used, and the list of the rules says so.
- The browser that a link came from is left out as well, because [links do not go in circles](#links-do-not-go-in-circles).

Nothing here asks the system again and again. The windows are listed when a link needs them, and the messages about the app in front come by themselves.

## Desktop apps

Viareto has a catalog of services in `crates/core/src/services/table.rs`. For each service it knows the pages that belong to an app: a meeting, a channel, a document, a song. The page for signing in, a download page or a help page of the same site is a link like any other.

When the service's app is installed, the link opens there. The app gets a link of its own scheme, for example `zoommtg:` instead of `https:`, because an app that gets the web link often comes to the front and shows nothing. The app is found by that scheme, so another program for the same service works too.

The user can choose something else for each service on the page Apps of the settings: a browser, a profile, the picker, any other app, or no special treatment. The choice is `apps` in the [settings file](settings.md#format). A program that does not take the service's own links gets the web link.

The link goes on to the next rule, unchanged, when

- the app is not installed, or the user switched the service off,
- the app has no link for that page, such as a huddle in Slack, or it is not signed in to the workspace of the link,
- the link came from the same app,
- the link has to open the way it came, through its redirect page, which only a browser can do.

If the app does not start, the primary browser gets the web link.

A rule or a command can send the links of a service to its app too. The app then gets the link that it understands. When it has none for the page, it gets the web link, because the user named the app.

### Workspaces of Slack

A link such as `https://acme.slack.com/archives/C0123` names the workspace, and the app wants its identity. Only the app knows both, so Viareto reads them from the list that the app keeps: the domain, the identity and the name of each workspace it is signed in to, and nothing else in that file. [platforms.md](reference/platforms.md#the-workspaces-of-slack) has the places.

| Link of a workspace | In the app |
| --- | --- |
| `app.slack.com/client/T…`, optionally followed by a channel | The workspace or its channel |
| `/archives/…` | The channel or the direct message |
| `/archives/…/p…`, with `thread_ts` or without | The message in its channel or in its thread |
| `/team/…` | The direct message with the person |
| `/files/…` | The file |
| `/docs/…` | The canvas |

A client link contains the workspace identifier. If Viareto can read Slack’s list, the identifier must be on it. An empty list means the user has signed out of every workspace. When the list is unavailable, an explicit workspace identifier in a client link still works.

For a link that names a domain, the list must identify one workspace for that domain. A canvas also names a workspace in its path. If these disagree, the built-in rule leaves the original web link for the next rule. Choosing one workspace on the Apps page cannot override this check.

On Windows, Viareto looks up [the edition that handles Slack links](reference/platforms.md#the-workspaces-of-slack). Switching between installed editions can change the list. A newer file from another package does not take priority.

When reading Slack's list, Viareto ignores an entry whose ID disagrees with the key that identifies it. A bad entry does not hide a different, valid workspace. If the list contains entries but none has a usable format, Diagnostics reports a read problem. An empty list still means there is no workspace.

Slack documents the links for a channel, a person and a file. The ones for a message, a thread and a canvas are not documented. The app opens the channel when it does not understand the rest.

A link of a workspace that the app is not signed in to opens like any other. So do the links of an organization, such as `acme.enterprise.slack.com`, and of Slack for governments, `slack-gov.com`: the app keeps those in another way, and nobody has verified how. While the list cannot be read, all links with the name of a workspace open in the browser, and the pages Apps and Diagnostics say why.

The row of Slack on the page Apps names the workspaces, and one of them can take its links alone. A rule can have a workspace as its destination too. It takes the links of this workspace only, and any other link opens in the primary browser with a message, because the app would lose it.

To add a service, add an entry to the table with a source for every form, and its links to `crates/core/src/services/tests.rs`. No other code changes. [platforms.md](reference/platforms.md#links-into-desktop-apps) lists the services that were looked at and left out.

## Links do not go in circles

A link never goes back to the app it came from. A link from a page is the exception: when it belongs in the browser of the page, it opens in its tab. A rule whose destination is the sender is passed over. When the sender is the primary browser, the picker asks. For a browser this only holds when the system is certain about the sender. Viareto and other link routers are never offered as a destination. A rule that names one anyway, because the user picked it as an app or edited the file, is refused like a destination that is not installed: the link opens in the primary browser with a message.

## Rules that do not do what they should

A rule can be valid and still get no link, or far more than the user meant. The checks in `viareto_core::rules::review` find that:

| Check | Found when | Fix |
| --- | --- | --- |
| `cannot-match` | No link can match the rule. An expression wants `https://` or `www.` at the start, a value is empty or not valid, the rule has an app and a way on which links have no app, it needs two hosts, two sites, two sets of keys or two ways at once, it needs a parameter that [cleaning](#the-order-of-a-decision) removes, its modes are gone, it needs the key for the alternative browser, an exception leaves out everything it matches, or this computer does not tell what a condition is about | The expression without its start |
| `value-cannot-match` | The same for one value, and the rule has others | The same |
| `only-inside` | A `contains` text begins with a scheme or `www.`, so it can only match an address inside another link | The text without it |
| `hidden` | A rule that comes first matches every link of this one | A place above that rule |
| `equal` | The same, and both open the links alike | |
| `public-suffix` | A `domain` is an ending that many sites share, such as `com` or `co.uk`, by the same list that [`site`](#a-site-in-any-country) uses | |
| `short-text` | A `contains` or `prefix` text has fewer than four characters. The start of a path does not count | |
| `no-destination` | The browser, the profile or the app is gone, or the automation was not allowed to run | |

A rule is hidden when an earlier one matches whenever this one does. The earlier one has no exceptions then, or this one has the same. That is decided for `domain`, `hostname`, `site` and `prefix`, also between them, for `parameter`, and for `contains` and `regex` when both have the same text. Viareto does not guess whether one expression covers another one, or whether several earlier rules cover this one together. Rules that are switched off hide nothing, and a rule for some [modes](modes.md) hides only rules for the same modes. One kind of link gets past the earlier rule all the same: a link that comes from its destination, because [links do not go in circles](#links-do-not-go-in-circles).

The rule editor shows the findings at the condition while the user types. For a rule that never matches and one that takes too much it asks before it saves, and it asks once: a text that the rule had before needs no second answer. A hidden rule can go above the other one with a button, and the order changes when the rule is saved. Viareto never changes the order by itself. The list marks the rules that get no link and those whose destination is gone. [Diagnostics](interface.md#the-diagnostics) counts the rules that never match and those without a destination. `viareto-cli rules check` prints everything.

## Speed

`cargo bench -p viareto-core` measures a link against a thousand rules when none matches. The limit is one millisecond. On an Apple silicon Mac on 22 December 2026 the median was between 6 and 49 microseconds, depending on the type of matcher. It also measures the checks of a thousand rules, which the editor repeats after each key. Their limit is 50 milliseconds. In a Linux container on an Apple silicon Mac on 26 December 2026 the median was between 0.3 and 5 milliseconds.

## Rules made from a choice

The check box "Always use my choice" in the picker, Shift with a choice, and the context menu of an entry add a rule that always opens the link's host there. The rule has one domain matcher with the host, without a leading `www.`, so it covers the subdomains as well. After that the next link of the host opens there without a question, in the mode of that moment:

- When a rule sent the link to the picker, the new rule goes before that one, because the first match wins. Otherwise it goes to the end of the list.
- A rule that is on, applies in this mode, takes every click and names the host counts as one that exists, but only when links get to it. One that stands behind the rule that asked does not.
- When such a rule has another destination and was made the same way, with this host and nothing else, it gets the new destination. Any other rule stays as it is, and the new one goes before it.
- When it opens the host there already, nothing is added, and Viareto says so.

"Open in New Window" with the check box makes a rule for new windows. A plain choice of the same browser does not take that away again.

## Rules in a file

"Export…" on the page Rules writes all rules to a file with the ending `.viareto-rules`, and "Import…" reads one. A double click on such a file opens the same import, on Windows and Linux once Viareto is registered as a browser. Without a window, the file is not opened, and a message names `viareto-cli rules import`, which adds the rules. The file is JSON:

```json
{
  "format": "viareto-rules",
  "version": 1,
  "platform": "macos",
  "rules": [
    {
      "id": "5f0c",
      "name": "Work in Chrome",
      "matchers": [{ "type": "domain", "values": ["example.com"] }],
      "target": { "type": "browser", "browser": "com.google.Chrome" }
    }
  ]
}
```

A rule has the fields it has in the [settings file](settings.md#format). `platform` is `macos`, `windows` or `linux` and can be missing. `modes` is there when a rule is limited to [modes](modes.md): a list with the `id` that the rules use and the `name`. Raise `VERSION` in `crates/core/src/rules/file.rs` when a field changes its meaning; a new field does not raise it.

A file can come from anybody, so the import is careful:

- A file of more than 4 MB, with more than 1000 rules, in a newer version or of another kind is refused as a whole, and the message says why.
- The user sees what the file would add before anything is added. New rules go to the end of the list, so the user's own rules decide first. No rule is replaced. A rule that is there already is left out and counted.
- A rule that cannot be used stays out and is listed with the reason, such as an expression that is not valid.
- A rule with a type of condition or a `match` that this version does not know is added switched off. It stays as it is for the version that knows it, and it never matches here.
- A mode is found by its name. One that the user does not have is added without browsers of its own, and the preview names it. A rule with a mode that the file does not name stays out.
- A rule that runs an automation is added switched off, and its automation is not confirmed. The editor shows what it runs and has a switch that allows it.
- When the file comes from another platform, the preview says so, because browsers and apps have other identities there.

The rules files of the reference application are not supported yet: the format is not documented, and no export was available to read it from. The settings of [three other routers](import.md) are.

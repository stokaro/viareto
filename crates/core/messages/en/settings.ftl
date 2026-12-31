### The settings window. A label is short, a text below it is one or two
### sentences.

# The choice of language in General. The languages themselves have their own names.
language = Language
# The first entry in that choice follows the system’s language preferences.
language-system = System Default
# Other words that find the language setting, separated by commas.
language-search = English, Russian, Русский, язык, translation, locale

## Options that are on or off. A name without an ending is the label, -help is
## the text below it, and -search has other words that find it in the search of
## the settings, with commas between them.

set-full-address = Show the whole address of a link
set-full-address-help = Otherwise a notice and the menu name only the site, because others may see the screen.
set-full-address-search = URL, host, privacy, notification

set-tray-visible = Show the icon
set-tray-visible-help = Without the icon, start Viareto again to open the settings. The icon comes back when there is a problem.
set-tray-visible-search = tray, status, menu bar, hide

set-names = Show names
set-names-search = title, label

set-link = Show the link
set-link-search = address, URL

set-badges = Mark profiles with their picture
set-badges-search = badge, avatar, initials

set-last-choice = Mark the last choice for a site
set-last-choice-help = Return opens it. Viareto stores the sites and the choices until you turn this off or clear the history.
set-last-choice-search = remember, previous, recent

set-running-only = Offer only browsers that are running
set-running-only-help = When none is running, all are offered.
set-running-only-search = open, active

set-skip-when-locked = Do not ask while the screen is locked
set-skip-when-locked-help = The link opens in the primary browser. If that is the picker, it opens in the first browser of the list.
set-skip-when-locked-search = lock

set-for-extension = Always ask for links from the browser extension
set-for-extension-help = Hold the key for the alternative browser to do the opposite for one link.
set-for-extension-search = add-on, toolbar, page

set-unwrap = Take links out of redirect pages
set-unwrap-help = Opens the destination directly, without the check that a mail protection service makes. Nothing is sent for this.
set-unwrap-search = redirect, safe links, protection

set-open-protected = Use the destination for the rules only
set-open-protected-help = The link opens the way it came, so your organization still checks it.
set-open-protected-search = redirect, safe links, protection

set-expand = Follow shortened links
set-expand-help = Asks the shortening service where the link leads. Without it, rules see the short link.
set-expand-search = short, expand, network

set-clean = Remove tracking parameters
set-clean-search = privacy, clean, utm

set-https = Prefer HTTPS
set-https-help = For links that no rule handles, except local addresses.
set-https-search = secure, http, encryption

set-answer-extension = Answer the browser extension
set-answer-extension-help = It can then ask where a link opens that you click on a web page, and open links in the containers of Firefox. You choose both in its options.
set-answer-extension-search = browser, add-on, page, click, inside, container

set-clean-copied = Remove tracking parameters from copied links
set-clean-copied-search = privacy, clean, utm, copy, paste

set-strip-mailto = Copy mail addresses without “mailto:”
set-strip-mailto-search = email, address, copy, paste

set-convert-music = Make copied music links work in every service
set-convert-music-help = Links to songs and albums of Spotify, Apple Music, Tidal and Deezer, and to songs of YouTube Music, become links to song.link, a site of another company. Nothing is sent for this.
set-convert-music-search = song, album, song.link, Odesli, copy, share

set-keep-history = Keep a history of opened links
set-keep-history-help = The last 100 links, on this computer only. Links in private windows are left out.
set-keep-history-search = recent, privacy, record

## The window and its pages
# A row with the buttons for all settings, rules and the history.
data = Settings and data
# The title of the window.
settings-title = Settings
# A page of the settings.
page-general = General
# The label of a text that gives the reason for each browser.
browsers-no-profiles = Unavailable profiles
# A page of the settings.
page-browsers = Browsers
# A page of the settings. The picker is the window that asks where a link
# opens.
page-picker = Picker
# A page of the settings.
page-links = Links
# A page of the settings, about Zoom, Slack and other services.
page-apps = Apps
# A page of the settings.
page-rules = Rules
# A page of the settings. A mode is a set of browsers and rules, such as Work.
page-modes = Modes
# A page of the settings, about keys.
page-shortcuts = Shortcuts
# A page of the settings, which looks for problems.
page-diagnostics = Diagnostics
# A page of the settings.
page-advanced = Advanced
# The empty field of the search.
settings-search = Find a setting
# The search has found nothing.
settings-search-none = No setting has these words
# The title of a message. The reason follows.
not-saved = The change was not saved

## The page Browsers
# Below the choice of the primary browser.
primary-help = Opens every link that no rule handles.
# The list for the alternative browser when it is one of several.
alternative-browsers = Alternative browsers
# It gets the link while the user holds a key.
alternative-browser = Alternative browser
# Below that choice. The next row has the key.
alternative-help = Opens the link while you hold the key below.
# Other words that find this row.
alternative-search = second, modifier
# $why: the reason, as a part of a sentence.
alternative-not-here = Another browser could open a link while you hold a key. That does not work here, because { $why }.
# Below the list of the browsers. Option is a key on a Mac.
shown-order-option = Drag a row, click an arrow, or press Option + ↑/↓.
# Below the list of the browsers. Alt is a key.
shown-order-alt = Drag to reorder or press Alt + ↑/↓.
# The title of a dialog. $name: a browser.
arguments-title = Launch Arguments for { $name }
# Opens a dialog with the arguments that a browser gets on its command line.
arguments-edit = Launch Arguments…
# The name of the list, for a screen reader.
shown-browsers = Shown browsers
# The list is empty.
shown-none = No browser was found.
# Other words that find the list.
shown-search = order, hide, letter, profile, private, command line, switch, option, flag
# The title above the list. The browsers with a check mark are in the picker
# and in the menu.
shown-title = In the Picker and the Menu
# Below the list. Each line has a field for a letter.
shown-letters = Assign a letter to pick a browser.
# The label of a problem. The text comes from the system.
shown-problem = The browsers cannot be listed
# In the line of a browser. The arguments came from a file, and the user has
# not allowed them.
arguments-wait = Has launch arguments that wait for you
# The name of a check mark, for a screen reader. $browser: a browser.
shown-switch = Show { $browser }
# The name of a field, for a screen reader. $browser: a browser.
shown-letter = Letter for { $browser }
# The list for the primary browser when it is one of several.
primary-browsers = Primary browsers
# Below the choice of a key, on a Mac.
alternative-keys-macos = Browsers often use Command for background tabs, Shift for new windows, Option for downloads and Control for menus.
# Below the choice of a key, on Windows and Linux.
alternative-keys = Browsers often use Ctrl for background tabs, Shift for new windows and Alt for downloads.
# The user holds it with a click, and the link opens in the alternative
# browser.
alternative-key = Key for the alternative
# Other words that find this row.
alternative-key-search = modifier, hold, shortcut
# $browsers: names with commas between. They are in the list of the user and
# not on this computer.
browsers-missing-text = { $browsers }. Viareto keeps their place, letter and switch for the day they come back.
# A button for that text.
browsers-missing-forget = Remove from the List
# The label of that text.
browsers-missing = Not on this computer
# The first line above the browser names in Files & Folders.
browsers-refused-how = Click ⓘ next to Viareto and allow the browsers you use.
# The name of the pane in System Settings.
files-and-folders = Files & Folders…
# A button. The words of macOS.
open-system-settings = Open System Settings
# The label of that text.
browsers-refused = Browser profile access
# A text above a button for each browser. Each opens a panel of the system.
browsers-folder-how = To show the profiles, Viareto needs your permission to read the browser’s folder. It changes nothing there.
# A button. $browsers: Google Chrome, or the editions that share a folder.
browsers-folder-allow = Allow { $browsers }…
# The text in the panel, which shows the folder already. The button below it is
# “Allow”.
browsers-folder-title = Allow Viareto to read the profiles of { $browsers } in this folder. You do not have to select anything.
browsers-folder-accept = Allow
# The title of an alert. Its text says why, such as after another folder.
browsers-folder-refused = Viareto can’t read the profiles
# The label of the texts about the script, in the edition of the Mac App Store.
launch-script = Script for browsers
# $browsers: the names, such as Firefox and Microsoft Edge, with commas between.
launch-script-missing = macOS does not let this edition start a browser with a profile, in a private window or with launch arguments. A small script can do that for Viareto. It gets the address of each of these links and passes it to the browser. Profiles that need it: { $browsers }.
launch-script-changed = The script that starts browsers was changed. Viareto does not use it.
launch-script-ready = Viareto starts browsers with its script when a link needs that. Delete the script in the Finder to stop it.
launch-script-add = Add Script…
launch-script-replace = Replace Script…
# A button. It shows the file. The words of macOS.
launch-script-show = Show in Finder
# The text in the panel, which shows the folder already. The button below it is
# “Save Script”.
launch-script-folder = Allow Viareto to save its script in this folder. You do not have to select anything.
launch-script-save = Save Script
# The title of an alert. Its text says why.
launch-script-not-added = Viareto can’t add the script
# The label of the texts that follow. $name: Safari.
browser-menu = { $name } profiles and private windows
# Containers are tabs of Firefox with cookies of their own. The option is one
# of Viareto's extension. $browser: Firefox or a relative of it.
containers-text = Links can open in the containers of { $browser } too. Add the extension of Viareto there, and choose “Open links in containers” in its options.
# The label of that text.
containers = Containers

## Keys of the keyboard, as they are printed on it
key-shift = Shift
key-control = Control
key-ctrl = Ctrl
key-option = Option
key-alt = Alt
key-command = Command
key-windows = Windows key
key-super = Super
key-fn = Fn

## The page Links
# A switch. The script is a small program of the user.
run-script = Change every link with a script
# Other words that find the rows about the script.
run-script-search = JavaScript, transform, rewrite
# Opens the editor with the script that is there.
script-edit = Edit Script…
# Opens the editor. There is no script yet.
script-write = Write Script…
# The label and the title of the part about the script.
script = Script
# Below that part.
script-note = It runs before the rules look at the link. A rule can have a script of its own.
# The name of a list with hosts such as bit.ly, for a screen reader.
expand-hosts = More shortening services
# The list is empty.
expand-hosts-none = Viareto knows the common services.
# Other words that find the list.
expand-hosts-search = short, host, domain
# The title above the list.
expand-hosts-title = More Shortening Services
# Below the list.
expand-hosts-note = Your company may have its own, such as go.example.com.
# Below the options for what the user copies.
copied-note = Viareto looks at what you copy only while one of these is on, and never at what a password manager marks as secret.
# The label of the text that follows.
copied-label = Copied links
# $why: the reason, as a part of a sentence.
copied-not-here = Viareto could tidy the links that you copy. That does not work here, because { $why }.
# The title of the options for what the user copies.
copied-title = Clipboard
# What the user has typed is no host.
expand-host-wrong = Type a host such as go.example.com, or *.example.com.
# A field.
expand-host = Host
# Below the field.
expand-host-help = Viareto asks this host where its links lead. *.example.com includes every host below it.
# The title of a dialog.
expand-host-title = Add a Shortening Service

## The icon and the notices, on the page General
# The label of the text that follows.
icon-none = No place for the icon
# Linux only. The name of the extension stays as it is.
icon-none-text = The panel of this desktop shows no icons of apps, so the menu is in the title bar of this window. On GNOME, the extension AppIndicator and KStatusNotifierItem Support adds a place.
# When the desktop has no place for an icon.
icon-none-search = tray, status, panel, gnome
# Other words that find the choice of icon.
icon-search = tray, status, menu bar
# A choice: which picture the icon is.
icon-macos = Icon in the menu bar
# The same on Windows.
icon-windows = Icon in the notification area
# The same on Linux.
icon-linux = Icon in the panel
# A choice for the icon.
icon-outline = Outline
# A choice for the icon.
icon-filled = Filled
# A choice for the icon.
icon-primary = Icon of the primary browser
# A switch.
warn-default = Warn when another app becomes the default browser
# Below the switch.
warn-default-help = Shows one notice and marks the icon. Viareto never changes the default browser by itself.
# Other words that find the warning about a change of default browser.
warn-default-search = notification, notice, lost, change
# Other words that find the notices about links.
link-notices-search = notification, notice, tell, rule
# A choice: when a notice comes.
link-notices = Say where a link went
# Below that choice.
link-notices-help = Shows a notice after the link has opened. The menu has the last links in any case.
# A choice for the notices.
notices-never = Never
# A choice for the notices.
notices-failures = When something failed
# A choice for the notices.
notices-rules = When a rule opened it
# A choice for the notices.
notices-every = Every time

## The page Picker
# A choice: a row of icons or a list.
picker-layout = Layout
# Other words that find this row.
picker-layout-search = row, list, vertical, horizontal
# A choice.
picker-size = Icon size
# A choice for the layout.
picker-row = Icons in a row
# A choice for the layout.
picker-list = List of names
# A size of the icons.
size-small = Small
# A size of the icons.
size-medium = Medium
# A size of the icons.
size-large = Large

## The page Advanced
# The label of the button that follows.
removal = Before you remove Viareto
# Makes the browser from before the default one again.
give-back = Give the Links Back…
# Below the button.
give-back-help = The browser from before gets the links again, and Viareto does not start at login any more.
# Other words that find this row.
give-back-search = uninstall, default, browser, delete
# Asks before it deletes the settings, the rules and the history.
delete-everything-ask = Delete Everything…
# The button that does it.
delete-everything = Delete Everything
# Other words that find the row with these buttons.
data-search = reset, erase, remove
# The label of the buttons for help.
support = Support
# Shows a text about this computer for somebody who helps.
report-show = Show Report…
# Opens a page of the project in the browser.
feedback = Send Feedback
# Opens a page that says what Viareto stores.
privacy = Privacy
# Opens the window of the first start again.
show-welcome = Show Welcome Window
# Below these buttons.
support-help = The report says how Viareto is set up here. It has no link, no rule and no path in it.
# Other words that find this row.
support-search = help, contact, bug, debug, crash, privacy
# A question.
delete-everything-title = Delete all settings, rules and history?
# Below the question. $folder: the folder with the settings for several
# computers.
delete-everything-shared = Viareto then behaves as if it had just been installed. This cannot be undone. The settings in { $folder } stay there for your other computers.
# Below the question.
delete-everything-text = Viareto then behaves as if it had just been installed. This cannot be undone.
# A question.
give-back-title = Give the links back?
# The button that does it.
give-back-now = Give Back
# Below the question about the history.
clear-history-text = New links are not kept any more. The old ones stay until you remove them.
# The button that removes the links from the history.
clear-history-now = Remove Links
# The button that leaves the links in the history.
clear-history-keep = Keep Them
# Below the question about the rules.
remove-rules-text = Every link then opens in the primary browser. This cannot be undone. Export the rules first to keep them.
# The button that removes all rules.
remove-rules-now = Remove All
# The title of a sheet.
report-title = Report About This Computer
# The label of the text of the report. The report itself is in English.
report = Report
# The label of the text that follows.
report-note = Nothing is sent
# What the user can do with it.
report-note-text = Read the report, copy it, and paste it into your message or issue.

## Other questions
# The title of a panel that chooses a file. $service: Zoom, Slack and the
# like.
choose-app-for = Choose the app that opens the links of { $service }.

## What happens to the links when Viareto gives them back. $browser and $other
## are the names of the browsers from before: one had the links of http and the
## other one those of https. Each text is followed by give-back-then.

give-back-linux = The links go to { $browser }.
give-back-linux-two = The links go to { $browser } and { $other }.
give-back-linux-unknown = No other browser is known, so the desktop chooses the next one.
give-back-macos = The links go to { $browser }, and macOS asks you to confirm it.
give-back-macos-two = The links go to { $browser } and { $other }, and macOS asks you to confirm it.
give-back-macos-unknown = No other browser is known. macOS chooses one when Viareto is gone.
give-back-windows = Viareto leaves the list of browsers, and Windows asks at the next link which one to use. Before Viareto it was { $browser }.
give-back-windows-two = Viareto leaves the list of browsers, and Windows asks at the next link which one to use. Before Viareto it was { $browser } and { $other }.
give-back-windows-unknown = Viareto leaves the list of browsers, and Windows asks at the next link which one to use.
give-back-then = You can remove Viareto afterwards. Your rules and settings stay until you delete them.

## The profiles of Safari, which are only in its menu. $browser: Safari.
## $permission: the name of a permission of macOS.

browser-menu-unused = Viareto opens links through the { $browser } menu.
browser-menu-asks = macOS will ask for “{ $permission }”.
browser-menu-use = Use { $browser } Menu…
browser-menu-refused = Access to the { $browser } menu is off.
browser-menu-allow-in = Enable Viareto in “Privacy & Security” → “{ $permission }”.
browser-menu-unseen = Open { $browser } to load its profiles.
# Reads the menu again.
browser-menu-look = Refresh

## Questions with a number. $count is a number.

remove-rules-title = { $count ->
    [one] Remove the rule?
   *[other] Remove all { $count } rules?
}
clear-history-title = { $count ->
    [one] Remove the link that is in the history?
   *[other] Remove the { $count } links that are in the history?
}

## The store preview at the list of browsers and on the page of rules.
store-free = Free mode
store-rules-help = A one-time purchase lets you use custom rules and choose more than two browsers or profiles. Any rules you created stay saved in free mode.
store-saved-order = Saved Browser Order
store-one-choice = Only { $browser } is available.
store-two-choices = You can choose { $first } or { $second }.
store-choices-help = The first two checked browsers or profiles are active. Move an entry up to use it.
store-none-checked = With no boxes checked, the first two available browsers or profiles are active. Private windows are skipped.
store-primary-help = Opens links that do not go to an app.

## In General of the edition that a store sells.
store-name-macos = App Store
store-name-windows = Microsoft Store
store-show-offer = Show Offer
store-full-title = Full Version
store-full-terms = Use your own rules and as many browsers and profiles as you like. One payment, no subscription.
store-full-asks = Use your own rules and as many browsers and profiles as you like. Asking the { $store } for the price…
# $store is the name of the store. $why comes from the system, in its language.
store-full-no-price = The { $store } gave no price: { $why }
store-full-not-offered = The { $store } does not offer the full version right now. Try again later.
store-full-buy = Buy for { $price }
store-full-restore = Restore Purchase
store-full-again = Try Again
store-full-waits = Waiting for the { $store }. You can keep opening links.
store-approval = Somebody has to approve this first. All features turn on by themselves after that.
store-nothing = The { $store } has no earlier purchase for your account.
store-failed = The { $store } could not do this: { $why }
store-failed-unknown = The { $store } could not do this. Try again later.
store-owned = All features are available. Thank you for buying Viareto!
store-trial-title = Try All Features Free for 14 Days
store-trial-terms = After 14 days you can still choose two browsers or profiles. Your rules stay saved but stop running. A one-time purchase of { $price } keeps all features. There’s no automatic charge.
store-trial-start = Start Free Trial
store-trial-wait = Waiting for the store to confirm your trial. You can keep opening links.
store-trial-active = Free Trial
store-trial-until = All features are available until { $day } at { $time }. You won’t be charged when the trial ends.
store-trial-ended = Trial Ended
store-trial-free = You can still choose two browsers or profiles. Your rules are saved and paused. A one-time purchase turns them back on and removes the limit.

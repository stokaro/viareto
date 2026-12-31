## The editor for a script
# The title of the window.
script-title = Script for Every Link
# The title of the window.
script-title-rule = Script of the Rule
# Takes the script over into the rule.
script-use = Use Script
# Below the field with the script.
script-when = It runs for every link, before the rules look at it.
# Below the field with the script.
script-when-rule = It runs after the rule has matched. What it leaves is what opens.
# The label of a button that opens a page.
help = Help
# Opens a page of the project in the browser.
script-help = What a Script Can Do
# A field. The script is tried with this link.
script-sample = Test link
# The field is empty.
script-sample-missing = Type a link to run the script on.
# The label of some buttons, for a screen reader.
actions = Actions
# Tries the script. Nothing opens.
script-run = Run
# Copies the link that the script leaves.
script-copy = Copy Result
# Opens the link that the script leaves.
script-open = Open Result
# The script has changed since then.
script-result-old = Earlier result
# What the script writes with console.log().
script-console-title = Console
# $app: its name.
script-sample-source = In the test the link comes from { $app }.
# undefined is a word of JavaScript.
script-sample-no-source = In the test no app is known, so $.sourceApp is undefined.
# There is no result yet.
script-result-none = Run the script to see the link that it leaves.
# The script has written nothing.
script-console-none = No output
# A question when the window closes.
script-save = Save the changes to the script?
# A question when the window closes.
script-use-changed = Use the changed script?
# The rule keeps the script from before.
script-use-not = Don’t Use
# Below that question.
script-lost = Otherwise your changes are lost.
# The title of a message. The reason follows.
script-not-saved = The script was not saved

## The page Shortcuts
# Other words that find the rows.
shortcuts-search = keyboard, hot key, global, clipboard
# What the keys do.
shortcut-menu = Open the menu
# What the keys do.
shortcut-copied = Open the copied link
# What the keys do, below "Open the copied link".
shortcut-copied-alternative = Open it in the alternative browser
# What the keys do.
shortcut-next-mode = Switch to the next mode
# The user has pressed a key alone.
shortcut-bare-macos = Hold Control, Option or Command with the key.
# The user has pressed a key alone.
shortcut-bare = Hold Ctrl, Alt or Shift with the key.
# These keys write a letter.
shortcut-types-macos = Hold Control or Command as well. Option and Shift are for typing.
# These keys write a letter.
shortcut-types = Hold Ctrl or Alt as well. Shift is for typing.
# These keys belong to the app in front.
shortcut-apps-macos = Apps use Command and one key for their own commands. Hold another key as well.
# These keys belong to the app in front.
shortcut-apps = Apps use Ctrl or Alt and one key for their own commands. Hold another key as well.
shortcut-kept-macos = macOS keeps these keys for itself.
shortcut-kept-windows = Windows keeps these keys for itself.
shortcut-kept-linux = The system keeps these keys for itself.
# The page of the system's settings is named as macOS does.
shortcut-system-macos = macOS has a command with these keys, see System Settings > Keyboard.
shortcut-system = The system has a command with these keys.
shortcut-taken = Another app has these keys. The system does not say which one.
# $why: the reason, as a part of a sentence.
shortcut-failed = The system did not take these keys: { $why }.
# Why the system cannot listen for the shortcut.
shortcut-no-key = The system did not take these keys: the keyboard does not have this key.
shortcut-no-code = The system did not take these keys: macOS has no number for the key.
shortcut-no-x = The system did not take these keys: this is no X server.
# $status is the error code from macOS, with its sign.
shortcut-status = The system did not take these keys: error { $status }.
# What the keys do, in the middle of a sentence.
shortcut-copied-alternative-full = Open the copied link in the alternative browser
# A reason, as a part of a sentence.
shortcut-waits = the desktop has not answered yet
# $command: what the keys do.
shortcut-own = “{ $command }” has these keys already.
# $command: what the keys do. $why: a sentence.
shortcut-broken = The shortcut for “{ $command }” does not work. { $why }
# The empty field. The user presses it and then the keys.
shortcut-record = Record Shortcut
# The field waits for the keys.
shortcut-recording = Press the keys
# A sign in the field, for a screen reader.
shortcut-clear = Remove the shortcut
# Below the fields.
shortcuts-note-windows = These keys work in every app. A shortcut goes with its letter when you change the keyboard layout.
# Below the fields.
shortcuts-note-linux = These keys work in every app. A shortcut stays on the same keys of the keyboard when you change the layout.
# $why: the reason, as a part of a sentence.
shortcut-desktop-failed = The desktop did not assign the keys: { $why }.
# $why: the reason, as a part of a sentence.
shortcuts-not-here = Viareto could have keys that work in every app. That does not work here, because { $why }.
# The command has no keys.
shortcut-none = No keys
# Opens a dialog of the desktop.
shortcut-choose = Choose Keys…
# Opens a dialog of the desktop.
shortcut-change = Change Keys…
# Below the list.
shortcuts-note-desktop-asks = These keys work in every app. Your desktop assigns them, and a dialog of the desktop asks you which ones.
# Below the list.
shortcuts-note-desktop = These keys work in every app. Your desktop assigns them. You can change them in its settings for the keyboard.
# The label of the button.
shortcut-keys = Keys

## The page Apps
# A title.
services-installed = Installed Apps
# Below the services.
services-installed-note = Links to meetings, chats, documents and the like open in the app of the service. Your own rules can come first.
# A title.
services-without = Services Without an App
# Below the services.
services-without-note = Viareto knows no desktop app that takes links of these services. You can still choose where they open.
# A title.
services-missing = Apps That Are Not Installed
# Below the services.
services-missing-note = The links open like any other until the app is installed.
# Below a service.
service-signed-out = The app is not signed in to a workspace. The links open in the browser.
# A choice: the rules and the primary browser decide.
service-off = Like any other link
# Below a service.
service-some = The app cannot open every link. The others open in the browser.

## Settings for several computers, on the page Advanced
# A button.
folder-take-and-add = Use Them and Add My Rules
# A button.
folder-take = Use Them
# A question.
folder-found = Use the settings that are in this folder?
# The title of a panel that chooses a folder.
folder-choose-title = Choose the folder for the settings of your computers.
# The button of that panel.
folder-choose-now = Use This Folder
# Opens that panel.
folder-choose = Choose a Folder…
# The label of the row.
folder = Settings for several computers
# Below the button. The names are programs that copy files between computers.
folder-help = Put them into a folder that iCloud Drive, Dropbox, Syncthing or Git keeps in step. Viareto itself sends nothing.
# The settings are only on this computer again.
folder-leave = Stop Using the Folder

## The history
# The head of a column.
column-time = Time
# The head of a column.
column-link = Link
# The head of a column: the app that the link comes from.
column-from = From
# The head of a column: the browser or app.
column-opened-in = Opened in
# The title of the window.
history-title = History
# The name of the table, for a screen reader.
history-list = Opened links
# The table is empty.
history-none = No links yet.
# The search has found nothing.
history-none-found = No link has this text.
# Asks before it removes all links.
history-clear = Clear History…
# A button and an entry in a menu.
copy-link = Copy Link
# Opens the selected links once more.
history-again = Open Again
# Below a question.
no-undo = This cannot be undone.
# The button that removes all links.
history-clear-now = Clear History
# The label of a text.
history-off = Viareto does not keep the links that it opens
# Switches the history on.
history-keep = Keep Links
# The empty field of a search, and its name.
search = Search
# A submenu with browsers.
open-in = Open In
# An entry in the menu of a line.
history-remove = Remove from History

## The log
# A choice: which lines are shown.
log-all = Everything
# A choice.
log-received = Received links
# A choice.
log-changed = Changes of the link
# A choice.
log-console = Output of scripts
# A choice.
log-decided = Rules and decisions
# Filters the log to actions such as opening a link.
log-opened = Opened links
# A choice.
log-problems = Problems
# The title of the window.
log-title = Log
# The name of the table, for a screen reader.
log-list = What happened to each link
# The label of the choice.
log-show = Show
# The head of a column.
column-event = Event
# The head of a column.
column-details = Details
# The table is empty.
log-none = Click a link in another app to see what happens to it.
# The choice leaves nothing.
log-none-kind = Nothing of this kind has happened.
# Empties the table.
log-clear = Clear
# Copies the lines.
log-copy = Copy as Text
# The label of a text.
log-note = The log exists only while this window is open

## The events in the log. Each is a few words, as the head of a line.
event-received = Received
# A mode is a set of browsers and rules, such as Work.
event-mode = Mode
event-protected = Kept as it came
# The details for the event before. A redirect page is the one of a mail
# protection service.
event-protected-text = The rules saw the destination, and the browser gets the redirect page.
event-rule = Rule matched
event-rule-skipped = Rule passed over
# A service is Zoom, Slack and the like.
event-service = Service matched
event-service-skipped = Service passed over
event-option = Option left out
# One browser of a list was taken.
event-picked = One of several
event-stays-closed = Stays closed
event-is-copied = Is copied
event-goes-to = Goes to
event-asked = Picker shown
event-opened = Opened
event-stayed = Stayed in its tab
event-ran = Automation ended
event-dropped = Kept closed
event-copied = Copied
event-failed = Cannot be used
event-not-opened = Did not open
# A step that did not work, as a column entry. Unwrap: take a link out of a
# redirect page.
event-no-unwrap = Not unwrapped
# Expand: follow a shortened link.
event-no-expand = Not expanded
# Clean: remove tracking parameters.
event-no-clean = Not cleaned
event-no-script = Script skipped
event-no-rule-script = Rule's script skipped
event-no-rules = Rules skipped
event-no-https = Not moved to HTTPS
event-no-edit = Not changed
event-no-open = Not opened

## The page Diagnostics
# The title while Viareto looks.
checks-looking = Looking…
# The title after that.
checks-fine = No problem was found
# Below the title.
checks-text = Viareto looks at everything that a link needs on its way. It changes nothing and opens no browser.
# A button.
checks-again = Check Again
# Other words that find the row.
checks-search = diagnose, problem, help, check
# The title above the checks without a problem.
checks-others = Other Checks
# A button.
test-link = Send Test Link
# Beside the button.
test-link-text = Opens a link the way other apps do, and tells you whether it comes to Viareto. No browser opens.
# After the button was pressed.
test-link-waits = The link is on its way…
# Other words that find the row.
test-link-search = try, receive, arrive
# Other words that find the row with a command.
command-search = terminal
# A button that repairs a problem.
fix-login = Start at Login
# A button that opens the page Browsers.
fix-browser = Choose a Browser…
# A button that opens the page Browsers, to allow access to profiles there.
fix-browsers = Show Browsers
# A button that opens the page Rules.
fix-rules = Show Rules
# A button that opens the options for copied links.
fix-options = Show Options

## The picker, which asks where a link opens
# A message instead of the picker.
picker-nothing = There is nothing to choose from, because no browser was found.
# A reason, as a part of a sentence.
picker-deleted = everything was deleted
# $error: from the system.
waiting-not-written = The waiting links were not written: { $error }
# $host: a site such as example.com. $error: from the system.
site-rule-failed = The rule for { $host } was not saved: { $error }
# A notice. $host: a site. $place: a browser, a profile or an app.
site-rule-new = A new rule opens links to { $host } in { $place }.
# A notice, as above.
site-rule-changed = The rule for { $host } opens its links in { $place } now.
# A notice, as above.
site-rule-same = A rule opens links to { $host } in { $place } already.

## Changing a link in the picker
# The field for the changed link is empty.
link-missing = Type a link
# The field has something else.
link-wrong = This is not a link
# $scheme: such as ftp.
link-scheme = Viareto does not open { $scheme }: links
# The field has a link that begins with viareto:.
link-command = This is a command for Viareto and not a link
# A sign beside the link: it begins with http.
link-http = Not encrypted
# A sign beside the link: a page in a file.
link-file = On this computer
# A sign beside the link.
link-other = Not a web page
# The second line of an entry.
private-window = Private window
# An entry in the menu of a browser.
picker-new-window = Open in New Window
# An entry in the menu of a browser.
picker-private = Open in Private Window
# An entry in the menu of a browser. $host: a site.
picker-rule-same = A Rule Already Opens { $host } Here
# An entry in the menu of a browser that makes a rule. $host: a site.
picker-rule = Always Open { $host } Here
# The title of the picker. $host: a site.
picker-question-host = Choose a browser for { $host }
# In a line about a link, after its app and its time.
link-http-phrase = not encrypted
# In a line about a link. $place: where it is open already.
link-open-in = open in { $place }
# Opens a window with a destination for each link.
picker-each = Choose for Each…
# The search has found nothing.
picker-found-none = Nothing found
# $left and $all are numbers.
picker-found = { $left } of { $all } found
# Below the button that makes a rule.
picker-rule-asks = A rule asks about it every time
# Below the button that makes a rule. $browser: its name.
picker-rule-opens = A rule opens it in { $browser }
# No link of the list has a check mark.
picker-check = Check the links to open
# $count and $all are numbers.
picker-opens-some = Opens { $count } of { $all } links
# $place: where the link is open already.
picker-stays = It also stays open in { $place }
# $browser: its name. "Here" is the site of the link.
picker-last = You chose { $browser } here last time
# What a held key does.
picker-background = Opens in the background
# What a held key does. $host: a site.
picker-always = Always opens { $host } there
# Discard the current edit and return to the last accepted address.
picker-undo = Cancel Changes
# Keep the edited address in the picker without opening it.
picker-apply = Apply Changes
# A field with the link opens.
picker-edit = Edit Link
# A button that is off.
picker-code-long = Too Long for a QR Code
# A button.
picker-code = Show as QR Code
# A button.
copy-links = Copy Links
# Opens the share menu of the system.
share = Share…
# The name of the field that searches.
picker-search = Find a browser
# A check mark. $host: a site.
picker-remember = Always use my choice for { $host }
# $name: a browser.
name-private = { $name } (private window)

## The question when Viareto is removed from Windows
leave-title = Delete your settings too?
# A button.
leave-settings = Keep Settings

## The language and the objects of a script, below its field. JavaScript and
## the words with $ and . stay as they are.

script-language = The language is JavaScript.
script-url = $.url is the link. Change it, for example with $.url.hostname = 'example.org', or put another link there.
script-source = $.sourceApp has the id and the name of the app that the link comes from, if Viareto knows it.
script-console = console.log() writes a line below.
# Follows the reason why the script has failed.
script-failed = The link stays as it was.
# The last line of a long output. $count (number): lines without room.
script-more-lines = … and { $count } more lines

## The folder with the settings for several computers. $folder: its path.
## $why: the reason, as a part of a sentence.

folder-search = sync, share, cloud, icloud, dropbox, syncthing, git, dotfiles, backup, computers
# $count (number): the rules in the folder.
folder-has = { $count ->
    [0] { $folder } has settings without a rule. They take the place of the settings on this computer, and a copy of yours is kept.
    [one] { $folder } has settings with one rule. They take the place of the settings on this computer, and a copy of yours is kept.
   *[other] { $folder } has settings with { $count } rules. They take the place of the settings on this computer, and a copy of yours is kept.
}
folder-in-use = Your settings and rules are in { $folder }.
folder-trouble = The settings in { $folder } cannot be used at the moment: { $why }. Viareto goes on with the ones it knows, and your changes wait on this computer.
folder-trouble-now = The settings in the folder cannot be used: { $why }. Viareto goes on with the ones it knows, and your changes wait on this computer.
# A reason.
folder-silent = it does not answer
# $file: the name of the copy.
folder-kept = Your settings from before are kept as { $file }.
# The title of a message. The reason follows.
folder-not-used = The folder cannot be used

## The workspaces of a service such as Slack, on the page Apps

# $workspaces: names with commas between.
service-workspaces = Signed in to { $workspaces }. Links of other workspaces open in the browser.
# $why: the reason, as a part of a sentence.
service-workspaces-unknown = Links with the name of a workspace open in the browser, because { $why }.

## The history

# $count (number): how many links it holds at most.
history-off-text = The history holds the last { $count } links and never leaves this computer.
# Follows the text above.
history-off-before = The links below are from before.
# A line, for a screen reader. $browser: where the link was opened. $time: when.
history-line = { $link }, opened in { $browser } at { $time }
# The same when the app is known that the link came from.
history-line-from = { $link } from { $app }, opened in { $browser } at { $time }
# $count (number): how many links there are.
history-clear-title = { $count ->
    [one] Remove the link from the history?
   *[other] Remove all { $count } links from the history?
}

## The details of a line in the log. $reason and $why: the reason, as a part
## of a sentence.

# $count (number): how many lines it holds at most.
log-note-text = It holds the last { $count } lines, and nothing is written to a file.
# $mode: the name of the mode, and why it is in force.
log-mode-chosen = { $mode }, as you chose
log-mode-schedule = { $mode }, by its schedule
log-mode-focus = { $mode }, while the Focus is on
# $rule: its name. $value: what fitted. $organization: who manages the rule.
log-rule-by = { $rule }, by { $value }
log-rule-managed = { $rule } (managed by { $organization })
log-rule-by-managed = { $rule }, by { $value } (managed by { $organization })
# $from: such as "The running browser". $name: the browser that was taken.
log-picked = { $from }: { $name }, because { $why }
log-because = because { $reason }
# $place: the browser, with options such as ", in the background".
log-goes-to = { $place }, because { $reason }
# $name: the automation.
log-ran-fine = { $name }, without an error

## How a link came. $way is one of the first twelve, $app the name of an app.

log-way-click = Clicked
log-way-file = Opened as a file
log-way-handoff = Handed over from another device
log-way-airdrop = Received through AirDrop
log-way-share = Shared
log-way-services = Sent from the Services menu
log-way-clipboard = Taken from the clipboard
log-way-extension = Sent by the browser extension
log-way-page = Clicked on a page
log-way-scheme = Sent as a viareto: link
log-way-automation = Sent by an automation
log-way-command = Sent from the command line
log-from = { $way } in { $app }
log-from-likely = { $way }, probably in { $app }
log-from-unknown = { $way }. App unknown: { $why }

## Numbers in the diagnostics and the picker. $count is a number.

checks-found = { $count ->
    [one] One problem was found
   *[other] { $count } problems were found
}
# The title of the picker when no site is named.
picker-question = { $count ->
    [one] Choose a browser for the link
   *[other] Choose a browser for { $count } links
}
picker-opens-all = { $count ->
    [one] Opens the link
   *[other] Opens all { $count } links
}
# Other links wait as well.
picker-more-in-menu = { $count ->
    [one] 1 link more in the menu
   *[other] { $count } links more in the menu
}
# In a line about a link: how often it came.
picker-times = { $count } times
links-count = { $count ->
    [one] 1 link
   *[other] { $count } links
}
links-waiting = { $count ->
    [one] A link is waiting
   *[other] { $count } links are waiting
}
# In the picker while the keyboard is in another window.
picker-quiet = Click here to use the keys
# For a screen reader. $first: the entry that Return opens. $all is a number.
picker-choose-return = { $all } to choose from, Return opens { $first }
picker-found-return = { $count } of { $all } found, Return opens { $first }
# What the user has typed is no whole link.
link-start = Begin with https://

## Viareto is being removed from Windows. The sentences follow each other.

leave-going = Viareto is being removed.
leave-windows = Windows asks at the next link which browser to use.
# $browsers: the names of one or two browsers.
leave-windows-before = Windows asks at the next link which browser to use. Before Viareto it was { $browsers }.
leave-keep = Your settings, rules and history can stay for a later installation.

## Messages in the menu and in alerts. $error and $why come from the system or
## are a part of a sentence.
# The title of a message. The reason follows.
rules-not-exported = The rules were not exported
# After a crash. "Show Report…" is report-show, "Send Feedback" is feedback,
# and Advanced is page-advanced.
crash-told = Viareto made a mistake the last time, and may have ended. “Show Report…” on the page Advanced of the settings has a note about it. It would help to get it with “Send Feedback”. Nothing is sent by itself.
settings-not-saved = The settings were not saved: { $error }
# The title of a message with several texts.
messages-title = Messages from Viareto
# When there is no window, $title and $problem share a single line.
message-detail = { $title }: { $problem }
# macOS only: the user has sent a text from another app.
service-no-link = There is no link in the selected text.
# The keys that work in every app.
shortcuts-broken = The shortcuts do not work: { $why }
# The title of a message. The reason follows.
rules-not-imported = The rules were not imported
history-not-written = The history was not written: { $error }
# The title of a message. The reason follows.
history-not-read = The history cannot be read
# $problem: from the system.
login-not-changed = The system did not change the start at login: { $problem }
# $command: for a terminal.
default-run-command = Run this command to make Viareto the default browser: { $command }
# $problem: the reason.
default-not-now = Viareto is not the default browser: { $problem }
# The title of a message. The reason follows.
give-back-failed = The links were not given back
# A reason why the app is not known, as a part of a sentence: it is a link of
# Viareto.
sender-self = Viareto itself

## Clipboard and app settings. $error comes from the system.
clipboard-no-link = There is no link on the clipboard.
# A reason why the app is not known, as a part of a sentence.
sender-clipboard = the link came from the clipboard
link-not-copied = The link was not copied: { $error }
system-settings-failed = System Settings did not open: { $error }
system-did-not-ask = The system did not ask: { $error }
did-not-work = That did not work: { $error }.
# "It" is an app that the user has chosen for a rule.
app-is-helper = Links from it would carry the name of another app, or of none.
app-takes-no-links = The chosen app takes no links.
browsers-not-listed = The browsers cannot be listed: { $error }

## Errors while opening a link or working with files. $error comes from the system.
# A part of Viareto has stopped while it opened a link.
crash-now = Viareto made a mistake. The link may not be open.
# $why: the reason, as a part of a sentence.
own-link-refused = A viareto: link did nothing: { $why }.
# $name: a browser or an app.
app-not-started = { $name } did not start: { $error }
# $file: a path.
file-not-written = { $file } was not written: { $error }.
# $file: the name of a file, or of two with list-and between them.
file-not-read = { $file } cannot be read: { $error }.
# The links stay in the history. The title of a message.
history-not-cleared = The links were not removed
# For a screen reader, after a line of a list has moved. $line: its text.
# $place and $count are numbers.
line-moved = { $line }, { $place } of { $count }

## The history, log and shortcuts

# Width samples for the time, source and destination columns, never shown.
# Use a realistic time, app name and browser with a profile.
history-time-width = 10:00 PM
history-source-width = Microsoft Outlook
history-browser-width = Google Chrome, Work
# The previous address of a link. $how explains the change.
log-before = Before: { $before }
log-how-before = { $how }. Before: { $before }
# $name is a rule, option, app or service. $why comes from the program or system.
log-reason = { $name }: { $why }
# Headings for successful steps of link processing.
event-unwrapped = Unwrapped
event-expanded = Expanded
event-cleaned = Cleaned
event-script = Changed by the script
event-rule-script = Changed by the rule's script
event-https = Moved to HTTPS
event-edit = Changed by you in the picker
event-changed = Changed
# Follows the reason for rejecting a new shortcut.
shortcut-previous = The shortcut from before still works.
# Reason for an unknown source in the log.
sender-no-process = nobody looked up the process

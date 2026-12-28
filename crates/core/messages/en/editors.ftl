### The editors for rules, modes and the arguments of a browser.

## The arguments that a browser gets on its command line
# A field with several lines.
arguments = Launch arguments
# A switch.
arguments-allow = Allow these arguments
# Other words that find the field.
arguments-search = command line, switch, option, flag, parameter
# Below the field. $link: a sign such as {link}, which stays as it is.
arguments-help = One on each line. { $link } stands for the link, and without it the link comes last. A browser that runs already may leave some of them out.
# Below the switch. $count (number): how many arguments there are.
arguments-allow-rule = { $count ->
    [one] The rule comes from a file, and an argument can make a browser run a program. Read it before you allow it.
   *[other] The rule comes from a file, and an argument can make a browser run a program. Read all { $count } before you allow them.
}
# As above, when only the arguments came from the file.
arguments-allow-several = { $count ->
    [one] They come from a file, and an argument can make a browser run a program. Read it before you allow it.
   *[other] They come from a file, and an argument can make a browser run a program. Read all { $count } before you allow them.
}

## The window that edits a rule
# The title of a message. The reason follows.
rule-not-saved = The rule was not saved
# The title of the window.
rule-new = New Rule
# The title of the window.
rule-edit = Edit Rule
# The name of the only page of the window, for a screen reader.
rule = Rule
# A field with the name of a rule or a mode.
name = Name
# An example in the empty field.
rule-name-example = Work links
# The field is empty.
rule-name-missing = Type a name.
# A choice for the destination: the link is copied and does not open.
target-copy = Copy the link
# A choice for the destination.
target-nothing = Do not open
# A choice: the destination of the rule.
rule-target = Open in
# $app: its name.
rule-web-app = { $app } is an app made from a web page
# Such an app belongs to one web site.
rule-web-app-text = It takes links of its own site only.
# The title of a list.
rule-conditions = Conditions
# The list is empty.
rule-conditions-none = Add a condition, or an app below.
# The list is empty, and the rule names apps.
rule-conditions-apps = Every link from the apps below matches.
# Puts a new line into the list.
rule-condition-add = Add Condition
# The rule cannot be saved like this.
rule-conditions-missing = A rule needs a condition or an app.
# The label of a warning. The reason follows.
rule-dead = This rule matches no link
# A choice: how many conditions have to match.
rule-join = Needed
# The rule comes from a newer version.
rule-join-unknown = This version does not know this choice, so the rule never matches.
# Below that choice.
rule-join-each-one = One of the conditions has to match.
# Below that choice.
rule-join-each-apps = One of the apps below has to match.
# Below that choice.
rule-join-each = At least one condition of each kind in the rule must match. The address and its parameters count as separate kinds.
# Below that choice.
rule-join-all-apps = Every condition has to match, and the click has to be in one of the apps below.
# Below that choice.
rule-join-all = Every condition has to match.
# Below that choice.
rule-join-any = One of the conditions is enough.
# Below that choice.
rule-join-any-apps = One of the conditions is enough, or a click in one of the apps below.
# The label of a warning.
titles-refused = Viareto cannot read the titles of windows yet
# macOS only. $name: the name of the permission in the system's settings.
titles-refused-text = Allow it in System Settings, under “Privacy & Security” and “{ $name }”. Viareto reads the title only when a link comes, and stores it nowhere.
# The title of a list with links that the rule leaves out.
rule-exceptions = Exceptions
# The list is empty.
rule-exceptions-none = There are no exceptions.
# Puts a new line into that list.
rule-exception-add = Add Exception
# Chooses an app for the list.
rule-app-add = Add App…
# Below the list.
rule-exceptions-help = A link that matches an exception goes past this rule.
# The label of a warning. $rule: the name of another rule.
rule-hidden = “{ $rule }” comes first
# The rule above takes the links.
rule-hidden-text = It matches the same links, so this rule does not get them.
# Puts this rule above the other one.
rule-hidden-move = Move Above It
# The label of a text. $rule: the name of another rule.
rule-equal = “{ $rule }” does the same
# The rule above does the same with the links.
rule-equal-text = It comes first, so nothing is left for this rule.
# The user has pressed "Move Above It". $rule: the name of the other rule.
rule-above = This rule goes above “{ $rule }”
# Below that.
rule-above-text = The order changes when you save the rule.
# The rule stays where it is.
rule-above-undo = Keep the Order
# The name of a list with the apps that a click can come from.
rule-apps = Apps
# The list is empty.
rule-apps-none = A click in any app counts.
# For an app that is not on this computer. A dialog asks for its technical
# name.
rule-app-identity = Add by Identity…
# A switch.
rule-likely = Also when Viareto only guesses the app
# Below the list.
rule-apps-any = A click in one of these apps is enough for the rule.
# Below the list.
rule-apps-only = The rule then applies only to clicks in these apps.
# Follows the text below the list.
rule-guess = When the system does not name the app, Viareto takes the one in front as a guess.
# Follows the text below the list. Linux only.
rule-no-guess = When the desktop does not name the app, the rule does not match.
# The title above the list of the apps.
rule-apps-title = Clicked In
# The label of a warning. The reason follows.
rule-unsure = Links from most apps may not match
# The same for one app. $name: the app.
rule-unsure-app = Links from { $name } may not match
# A switch. The browser stays behind the window in front.
rule-background = Open in the background
# A switch.
rule-new-window = Open in a new window
# A switch.
rule-app-window = Open as an app window
# Below that switch.
rule-app-window-help = A window without tabs and an address bar.
# A switch. A notice of the system comes.
rule-notice = Say where its links went
# Below that switch. "When a rule opened it" is notices-rules.
rule-notice-off = This has no effect now. On the page General of the settings, choose “When a rule opened it”.
# A choice: before or after the desktop apps of the services.
rule-position = Order
# Below that choice.
rule-position-help = Links of a service such as Zoom open in its desktop app. A rule for the same links has to come before that.
# The rule has no script any more.
script-remove = Remove Script
# Below the buttons for the script.
rule-script-help = It changes the link after the rule has matched.
# The title of the switches for the rule.
rule-options = Options
# A field. The rule is tried with this link, and nothing opens.
sample-link = Try a link
# A choice: the link comes from an app that the rule does not name.
sample-app-other = Another app
# A choice: the app of the link in the test.
sample-app = Clicked in
# A condition, and a choice in the test: which keys are down during the click.
condition-keys = Held keys
# A condition, and a choice in the test: from a click, the clipboard, the
# share menu and so on.
condition-channel = Way it came
# A condition, and a field in the test: the title of the window with the
# click.
condition-title = Window title
# An example for the title of a window. Acme is a company that nobody has.
condition-title-example = Team Acme
# The label of what the test says.
result = Result
# The title of the part that tries a rule or a script.
test = Test
# The field for the link is empty.
sample-none = Type a link to see whether the rule matches it.
# What the user has typed for the test.
sample-no-link = This is not a link.
sample-no-condition = The rule has no condition.
# Other conditions have a mistake and were left out.
sample-hit-fine = The link matches the conditions without a mistake.
sample-hit-all = The rule matches by all of its conditions.
# The link comes from an app that the rule names.
sample-hit-app = The rule matches by the app.
sample-miss = The rule does not match this link.
# $why: the reason, as a part of a sentence.
sample-miss-why = The rule does not match: { $why }.
# The field in the dialog is empty.
identity-missing = Type the identity of an app.
# The title above the choices for the destination.
target-browsers = Browsers
# A choice for the order.
position-before = Before the desktop apps
# A choice for the order.
position-after = After the desktop apps
# The title of a panel that chooses an app.
choose-app-target = Choose the app that opens the links.
# The title of a panel that chooses an app.
choose-app-source = Choose the app that the links come from.
# The title of a panel that chooses an app.
choose-app-exception = Choose the app whose links go past this rule.
# Below the field. Info.plist is a file in an app.
identity-macos = The bundle identifier of the app, as its Info.plist has it.
# Below the field, on Windows.
identity-windows = The name that the app registers for links, or its program.
# Below the field, on Linux.
identity-linux = The name of the app's desktop entry, without .desktop at the end.
# A field for the technical name of an app.
identity = Identity
# The title of a dialog.
identity-title = Add an App by Its Identity
# A question when the window closes.
rule-save-new = Save the new rule?
# A question when the window closes. $rule: the name of the rule.
rule-save-changes = Save the changes to “{ $rule }”?
# Below that question.
save-lost = Without saving, your changes are lost.
# The rule probably does not do what the user wants.
rule-save-anyway = Save Anyway
# Closes the window without the changes.
save-not = Don’t Save
# Viareto corrects the condition as the message says.
rule-correct = Correct and Save
# The title of a question. The reasons follow.
rule-doubt-dead = This rule will never match
# The title of a question. The reasons follow.
rule-doubt = Do you want to save this rule?

## The conditions of a rule
# Between alternatives in a condition with a fixed set of values.
condition-or = {" "}or{" "}
# The field of a condition is empty.
condition-empty = Type a value, or remove the condition.
# The rule comes from a newer version.
condition-unknown = This version does not know this kind of condition.
# A choice: how many conditions have to match. The address, parameters, keys,
# way the link came, window title and source apps are separate kinds.
join-each = One of each kind
# A choice.
join-all = All of them
# A choice.
join-any = Any of them
# A choice that this version does not know.
join-unknown = Set by another version
# A choice for the held keys.
keys-none = No key
# A kind of condition.
condition-domain = Domain
# A kind of condition.
condition-hostname = Exact host
# A kind of condition: amazon.de as well as amazon.com.
condition-site = Site in any country
# A kind of condition.
condition-prefix = Start of the link
# A kind of condition.
condition-contains = Text in the link
# A kind of condition: what stands behind the question mark of a link.
condition-parameter = Parameter
# A kind of condition.
condition-regex = Regular expression
# An example in the empty field.
condition-domain-example = example.com, example.org
# An example in the empty field.
condition-site-example = youtube, google
# What the kind of condition means. The example is condition-title-example.
condition-title-means = Team Acme matches anywhere in the title of the window that the link was clicked in.
# What the kind of condition means.
condition-domain-means = example.com matches the site and everything below it, such as docs.example.com. Put a comma between several domains.
# What the kind of condition means.
condition-hostname-means = example.com matches this host, but not docs.example.com.
# What the kind of condition means.
condition-prefix-means = example.com/docs/ matches every page below it. Leave out https:// and www.
# What the kind of condition means.
condition-contains-means = /issues/ matches anywhere in the link.
# What the kind of condition means.
condition-site-means = youtube matches youtube.com, www.youtube.co.uk and m.youtube.de, but not youtube.example.com. Put a comma between several names.
# What the kind of condition means.
condition-parameter-means = account=work matches a link with ?account=work, wherever the parameter stands. account alone matches any value, and * stands for any text, as in account=work-*.
# What the kind of condition means.
condition-channel-means = a click in an app, or another way to Viareto.

## The ways in which a link can come, as choices
way-click = A click in an app
# A feature of Apple's devices.
way-handoff = Handoff
way-share = The share menu
# A menu of macOS.
way-services = The Services menu
way-clipboard = The clipboard
way-extension = The browser extension
way-page = A link on a page
way-scheme = A viareto: link
way-automation = An automation
way-command = The command line

## The lines of the two lists. $number: the place in the list.

condition-number = Condition { $number }
condition-kind = Kind of condition { $number }
condition-value = Value of condition { $number }
exception-number = Exception { $number }
exception-kind = Kind of exception { $number }
exception-value = Value of exception { $number }

## Below the list: what each kind of condition in it means.

# $kind: such as condition-domain. $text: such as condition-domain-means.
condition-means = { $kind }: { $text }
# $key: the key for the alternative browser.
condition-means-keys = Held keys: these keys and no others are down during the click. { $key } is not in the list, because it opens the alternative browser.

## What the test says about a link that the rule matches. $value: what fitted.

rule-hit-domain = The rule matches by the domain { $value }.
rule-hit-hostname = The rule matches by the host { $value }.
rule-hit-site = The rule matches by the site { $value }.
rule-hit-prefix = The rule matches by the start { $value }.
rule-hit-contains = The rule matches by the text { $value }.
rule-hit-parameter = The rule matches by the parameter { $value }.
rule-hit-regex = The rule matches by the expression { $value }.
rule-hit-keys = The rule matches by the held keys: { $value }.
rule-hit-channel = The rule matches by the way it came: { $value }.
rule-hit-title = The rule matches by the window title { $value }.
rule-hit-unknown = The rule matches by { $value }.
# Follows the reason why a rule never matches. $text: a corrected condition.
rule-doubt-instead = Viareto can use “{ $text }” instead.

## The page Rules
# The kind of a file in the panel that opens one.
import-kind = Rules of Viareto and other routers
# The name of a list, for a screen reader.
import-refused = Rules that cannot be used
# The name of the list, for a screen reader.
rules = Rules
# The list is empty.
rules-none = Every link opens in the primary browser. Add a rule for links that belong elsewhere.
# Makes a second rule with the same content.
duplicate = Duplicate
# Other words that find the list.
rules-search = condition, match, domain, order
# The label of the buttons that follow.
rules-all = All rules
# Writes the rules into a file.
rules-export = Export…
# Asks before it removes the rules.
rules-remove-all = Remove All…
# Other words that find these buttons.
rules-all-search = file, backup, share
# The name of a check mark, for a screen reader. $rule: the name of the rule.
rule-use = Use the rule { $rule }
# In the line of a rule.
rule-needs-titles = No link matches yet: Viareto needs a permission to read the titles of windows. The editor of the rule asks for it.
# In the line of a rule: no key is held during the click.
rule-line-no-key = no key
# The kind of a file.
rules-kind = Viareto rules
# The title of a panel that chooses a file. Finicky, Browsers and Browser
# Picker are other programs.
import-choose = Choose a file with rules, or the settings of Finicky, Browsers or Browser Picker. You see the rules before they are added.
# A button.
open = Open
# The title of a panel that asks where the file goes.
export-choose = The file gets all rules.
# A button.
export = Export

## Where a link comes from, in the line of a rule: "example.com from a file"
rule-line-click = from a click in an app
rule-line-file = from a file
rule-line-handoff = from another device
rule-line-airdrop = through AirDrop
rule-line-share = from the share menu
rule-line-services = from the Services menu
rule-line-clipboard = from the clipboard
rule-line-extension = from the browser extension
rule-line-page = from a link on a page
rule-line-scheme = from a viareto: link
rule-line-automation = from an automation
rule-line-command = from the command line

## What a file with rules holds, before anything of it is added
# The name of a list, for a screen reader.
import-new = New rules
# The list is empty.
import-new-none = Every rule of the file is there already, or cannot be used.
# The title above the list.
import-new-title = New Rules
# Below the list.
import-new-note = They go to the end of the list, so your own rules decide first.
# The title above the list of the rules that cannot be used.
import-refused-title = Left Out
# The label of a list of names.
import-modes = New modes
# Below the names.
import-modes-help = Rules of the file are limited to them. They have the browsers of the default mode until you choose others.
# The label of a number: rules of the file that the user has already.
import-known = Already there
# $system: Windows, Linux or macOS.
import-platform = The file comes from { $system }
# Below that.
import-platform-text = Browsers and apps have other names there. Check where the new rules open links.
# The title of the sheet.
import-title = Import Rules
# The title of the sheet. $program: another link router.
import-title-from = Import from { $program }
# In place of the name of a rule: a remark about everything.
import-whole = The whole file
# The title of a list. Each line says what works in another way than in the
# other program.
import-different = Different in Viareto
# A switch: takes this over as the primary browser.
import-primary-ask = Ask for all other links
# A switch: takes this browser over as the primary one. $browser: its name.
import-primary = Open all other links in { $browser }
# Below the switch. $program: another link router.
import-primary-help = { $program } does it that way.
# Below the switch. $browser: the primary browser of today.
import-primary-now = Now they open in { $browser }.
# A switch.
import-list = Take over the list of browsers
# Below the switch.
import-list-help = The order in the picker and the menu, and what is hidden there.

## Destinations
# The title of a message. The reason follows.
app-not-usable = This app cannot be used
# The picker opens for each link.
target-ask = Ask every time
# The rule has none on this system.
target-absent = No destination yet
# Below that.
target-absent-text = The rule comes from another system. Choose where its links open on this one.
# In the middle of a sentence. $name: a program or a shortcut.
target-automation = the automation “{ $name }”
# Below the name of the automation.
target-automation-off = Viareto does not run it until you allow it in the editor of the rule.
# $why: the reason, as a part of a sentence.
target-last-used-unknown = Nobody can tell which browser was used last, because { $why }.
# $name: a browser or an app.
target-missing = { $name } (not installed)
# Opens a panel that chooses an app.
target-other-app = Another App…
# The button of a panel that chooses a file or an app.
choose-now = Choose
# $name: an app like Viareto.
target-router = { $name } is a link router, and the link would come back from there.

## One of several browsers
# A choice.
several-running = The running browser
# A choice.
several-last-used = The browser used last
# A choice: the picker with a few browsers.
several-shortlist = Ask with a short list
# In the middle of a sentence.
several-running-phrase = the running browser
# In the middle of a sentence.
several-last-used-phrase = the browser used last
# In the middle of a sentence.
several-shortlist-phrase = a short list in the picker
# In the line of a browser.
several-missing = It is not on this computer, so it is left out.
# The list is empty.
several-none-shortlist = Add the browsers that the picker shows.
# The list is empty.
several-none = Every shown browser counts, until you add one.
# Below the list.
several-running-help = The first one that has a window gets the link.
# Below the list.
several-last-used-help = The one that you used last gets the link.
# Below the list.
several-shortlist-help = The picker shows only these. When one of them alone is on this computer, it opens the link at once.
# Other words that find the list.
several-search = order, profile
# The list has nothing, and it cannot be saved like this.
several-empty = A short list needs a browser.
# A choice that puts a browser into the list.
several-add = Add a browser
# A choice.
several-otherwise-first = The first shown browser
# A choice.
several-otherwise-primary = The primary browser
# A choice: the browser for a link that none of the list gets.
several-otherwise = Otherwise
# Below that choice.
several-otherwise-running = Opens the link when none of them has a window.
# Below that choice.
several-otherwise-last-used = Opens the link when you have used none of them since Viareto started.
# Below that choice.
several-otherwise-shortlist = Opens the link when none of them is on this computer.
# Other words that find this row.
several-otherwise-search = fallback, else

## The window with a destination for each waiting link
# A choice for a link: it goes on waiting.
each-later = Later
# A choice for a link, and a button: it does not open.
discard = Discard
# The links have different choices.
each-mixed = Different Destinations
# The title of the window.
each-title = Waiting Links
# One choice for all links.
each-all = All links
# Below that choice.
each-all-help = Then change the links that belong somewhere else.

## A rule that runs a program or a shortcut
# A switch.
automation-allow = Allow this rule to run it
# $name: a shortcut of the user that is not there.
automation-gone = { $name } (not found)
# A choice. A shortcut of Apple's Shortcuts app.
automation-shortcut = Shortcut
# Below that choice.
automation-shortcut-help = The shortcut gets a file about the link as its input. When it fails, the link opens in the primary browser.
# Nothing is chosen.
automation-shortcut-missing = Choose a shortcut.
# The label of a problem. The reason follows.
automation-list-failed = Viareto cannot list your shortcuts
# The label of a text.
automation-list-empty = You have no shortcuts
# Below that.
automation-list-empty-text = Make one in the Shortcuts app.
# The label of a warning.
automation-gone-label = You have no shortcut with this name
# Below that.
automation-gone-text = Until there is one, the link opens in the primary browser.
# A field for the path of a program.
automation-program = Program
# Below the field.
automation-program-help = It has a minute. When it fails or does not end, the link opens in the primary browser.
# The field is empty.
automation-program-missing = Type the path of a program.
# A field with several lines.
automation-arguments = Arguments

## The page Modes, and the editor of a mode
# In the middle of a sentence: the window that asks where a link opens.
picker-phrase = the picker
# The text of a notice after the mode has changed.
mode-notice-asks = Viareto asks about links without a rule.
# The name and the title of the list of the modes.
modes = Modes
# The list is empty.
modes-none = With modes such as Work and Personal, each has browsers of its own, and a rule can be limited to some of them.
# Other words that find the list.
modes-search = work, personal, schedule, time, profile, focus
# A choice: which mode decides at the moment.
mode-now = Mode in force
# Other words that find this row.
mode-now-search = switch, active, current
# Help under the choice of mode. $time is when the next mode ($next) starts.
mode-chosen = Chosen by you until { $time }, then { $next }.
mode-schedule-until = By schedule until { $time }, then { $next }.
mode-scheduled = By schedule.
# The operating system's Focus keeps the mode in force.
mode-focus = As long as the Focus is on.
# The label of the times at which a mode is in force by itself.
mode-schedule = Schedule
# No day is chosen.
days-never = Never
# The field is empty.
mode-name-missing = The mode needs a name.
# The field has a name that is there already.
mode-name-taken = Another mode has this name.
# An example in the empty field.
mode-name-example = Work
# Below the choice of the alternative browser of a mode.
mode-alternative-help = Opens the link while you hold the key for it.
# Adds days with a beginning and an end.
mode-time-add = Add a Time
# The label of the button when there is a time already.
mode-time-more = Another time
# Below the button.
mode-schedule-help = At these times the mode is in force by itself, unless you switch to another one.
# A switch. A focus session is a feature of Windows.
mode-focus-session = Use it during a focus session
# Below the switch.
mode-focus-session-help = A focus session of Windows, from the Clock app or the calendar.
# The title of the sheet.
mode-new = New Mode
# The title of the sheet.
mode-edit = Edit Mode
# A choice: the user picks each day.
days-some = Some days
# A choice.
days = Days
# No day is chosen.
days-missing = Choose a day.
# A time of day: the beginning.
time-from = From
# Below the end, which is after midnight.
time-next-day = On the next day.
# The label of the button "Remove" for one time.
mode-time-this = This time
# Below the list of the modes in the editor of a rule.
rule-modes-note = The rule applies only in the modes that are on.

## Parts of the lists and the lines above

# Between the parts of a list: "a, b".
list-comma = ,{" "}
# Between the last two parts of a list: "a and b".
list-and = {" "}and{" "}
# Below the list of the rules. Option and Alt are keys.
rules-note-option = The first rule that matches decides. Drag a rule to change the order, or press Option and an arrow key.
rules-note-alt = The first rule that matches decides. Drag a rule to change the order, or press Alt and an arrow key.
# Follows the text above. $count (number): how many. $name: an organization.
rules-managed = { $count ->
    [0] {""}
    [one] One rule is managed by { $name } and comes before yours.
   *[other] { $count } rules are managed by { $name } and come before yours.
}

## The line of a rule: "wiki.example from Slack with Shift held, with
## exceptions → Chrome, with a script, only in Work".

# $count (number): values that have no room in the line.
rule-line-more = { $count } more
# Between values that are all needed.
rule-line-and = {" "}and{" "}
# Between conditions when one of them is enough.
rule-line-or = {" "}or{" "}
# $apps: the names of the apps that the click comes from.
rule-line-apps = from { $apps }
# $keys: such as "Shift and Alt".
rule-line-keys = with { $keys } held
# $titles: titles of windows, each in quotes.
rule-line-titles = in a window { $titles }
# $title is a window title as the user typed it.
rule-line-title = “{ $title }”
# $conditions describes the match. $destination says where the link goes.
# $exceptions, $script and $limited are true or false. A limited rule applies
# only in the modes named in $modes.
rule-line = { $conditions }{ $exceptions ->
    [true] , with exceptions
   *[false] { "" }
    } → { $destination }{ $script ->
    [true] , with a script
   *[false] { "" }
    }{ $limited ->
    [true] , only in { $modes }
   *[false] { "" }
}

## What a file with rules holds. $count is a number.

# The last line of a list that has no room for all.
import-more = and { $count } more
import-count = { $count ->
    [one] 1 Rule
   *[other] { $count } Rules
}
# The button that adds them.
import-add = { $count ->
    [one] Add 1 Rule
   *[other] Add { $count } Rules
}
# In the line of a rule that is added and switched off, with the reason.
import-off-automation = It runs something on this computer. The rule is added switched off.
import-off-arguments = It starts its browser with more arguments. The rule is added switched off.
import-off-version = This version does not know one of its conditions. The rule is added switched off.

## The buttons of the window with the waiting links. The numbers say how many
## links open and how many are discarded.

open-links = { $count ->
    [one] Open 1 Link
   *[other] Open { $count } Links
}
discard-links = { $count ->
    [one] Discard 1 Link
   *[other] Discard { $count } Links
}
open-and-discard = Open { $opened }, Discard { $discarded }

## A rule from a file that runs something. Viareto asks before it does.

automation-consent-shortcut = The rule comes from a file. Look at the shortcut before you allow it. The rule is switched on when you save it.
# $count (number): how many arguments the program gets.
automation-consent = { $count ->
    [0] The rule comes from a file. Look at the program, which gets no arguments, before you allow it. The rule is switched on when you save it.
    [one] The rule comes from a file. Look at the program and its argument before you allow it. The rule is switched on when you save it.
   *[other] The rule comes from a file. Look at the program and its { $count } arguments before you allow it. The rule is switched on when you save it.
}
# $file: a sign such as {file}, which stays as it is.
automation-arguments-help = One on each line. { $file } stands for the path of a file about the link.

## Modes. $browser: a browser, or one of the texts whose names end in -phrase.

# On the page Browsers, after the text about the primary browser. $time:
# "18:00" or "Monday 09:00".
mode-instead-until = Until { $time } that is { $browser }.
mode-instead-focus = Until the Focus ends, that is { $browser }.
# $mode: the name of the mode.
mode-instead = In the mode { $mode }, which is in force now, that is { $browser }.
# The text of a notice after the mode has changed.
mode-notice-opens = Links without a rule open in { $browser }.
# Below the list of the modes. $mode: the name of the mode that is always there.
modes-note-option = The mode { $mode } is always there and has the browsers of the page Browsers. When the times of two modes overlap, the upper one counts. Drag a mode to change the order, or press Option and an arrow key.
modes-note-alt = The mode { $mode } is always there and has the browsers of the page Browsers. When the times of two modes overlap, the upper one counts. Drag a mode to change the order, or press Alt and an arrow key.
# A choice: the browser is that of the mode $mode.
mode-same = As in the mode { $mode }
# $days: "Monday to Friday". $from and $to: times of day.
mode-period = { $days }, { $from } to { $to }
days-work = Monday to Friday
days-weekend = Saturday and Sunday
days-all = Every day
# A time of day: the end.
time-to = To
mode-delete-title = Delete the mode “{ $mode }”?
# One name in a list of modes to delete.
mode-delete-name = “{ $mode }”
# $modes: the names, with list-and between them.
mode-delete-title-many = Delete the modes { $modes }?
# $count (number): the rules that are limited to the mode.
mode-delete-text = { $count ->
    [one] 1 rule applies only in this mode. What you keep applies in every mode afterwards.
   *[other] { $count } rules apply only in this mode. What you keep applies in every mode afterwards.
}
mode-delete-text-many = { $count ->
    [one] 1 rule applies only in these modes. What you keep applies in every mode afterwards.
   *[other] { $count } rules apply only in these modes. What you keep applies in every mode afterwards.
}
mode-delete-keep = { $count ->
    [one] Keep the Rule
   *[other] Keep the Rules
}
mode-delete-too = { $count ->
    [one] Delete It Too
   *[other] Delete Them Too
}

# What the kind of condition "Regular expression" means. $example: one.
condition-regex-means = { $example } matches a page with a number. Upper and lower case differ, unless the expression starts with (?i).

## Destinations and rule tests

# Options in the list of destinations. Shortcut is the Apple app action.
target-shortcut = A Shortcut
target-program = A Program
# An item in the list of ways a link can arrive.
way-file = A file
way-airdrop = AirDrop
# Explanation when a rule test has no source app.
sample-source = this is a test
# The name suggested for an exported file, without the extension.
export-filename = Rules
# $day is the name of a weekday and $time is a local time.
mode-day-time = { $day } { $time }
# Names of weekdays in the schedule.
day-monday = Monday
day-tuesday = Tuesday
day-wednesday = Wednesday
day-thursday = Thursday
day-friday = Friday
day-saturday = Saturday
day-sunday = Sunday

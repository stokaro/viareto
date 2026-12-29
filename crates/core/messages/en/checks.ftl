### The diagnostic checks and the test link

## Names of the checks in the settings

check-title-settings = Settings file
check-title-registration = Known to the system
check-title-default-browser = Default browser
check-title-application = Running application
check-title-login = Start at login
check-title-browsers = Browsers
check-title-browser-file = Your file with browsers
check-title-folder = Folder with the settings
check-title-managed = Settings of your organization
check-title-extension = The browser extension
check-title-profiles = Browser profiles
check-title-workspaces = Workspaces of Slack
check-title-rules = Rules
check-title-source-app = App that a link comes from
check-title-held-keys = Held keys
check-title-window-titles = Titles of windows
check-title-picker = Picker
check-title-own-links = Browser extension and other programs
check-title-clipboard = Copied links
check-title-office-links = Links in Outlook and Teams
check-title-test-link = Test link

## Can Viareto read the settings?

check-settings-new = You have not changed any setting yet. The usual ones apply.
check-settings-ok = Your settings and rules can be read.
check-settings-newer = A newer version of Viareto wrote the settings. This one uses what it understands and changes nothing. Update Viareto.
# $error is the system message.
check-settings-read = The settings cannot be read, so your rules do not work: { $error }.
# $problems lists the parts that could not be read.
check-settings-damaged = A part of the settings cannot be read and uses its defaults: { $problems }.

## Does the system know Viareto? $why is the explanation.

check-registration-ok = The system knows that Viareto opens links.
check-registration-broken = The system knows Viareto, but a link may not start it: { $why }.
check-registration-missing = The system does not know that Viareto opens links.
# $problem explains why a link does not reach Viareto on macOS.
check-put-in-applications = { $problem } Put Viareto into the Applications folder and open it there.
check-no-answer = The system gave no answer: { $why }.

## The default browser and the running application. $why comes from the system.

check-default-ok = The links that you click in other apps come to Viareto.
check-running = Viareto runs and takes links.
check-not-running = Viareto does not run now. The next link starts it.
check-silent = Viareto runs, but it does not take links: { $why }. They open without it, and it cannot ask you. Quit Viareto and start it again.

## Start at login

check-login-on = Viareto starts when you log in, so the first link opens without a delay.
check-login-off = This is switched off. The first link after a login takes a moment longer.
check-login-mac = macOS does not start Viareto. It is switched off in System Settings, under General, Login Items.
check-login-windows = Windows does not start Viareto. It is switched off in Settings, under Apps, Startup.
check-login-linux = The desktop does not start Viareto. It is switched off in the settings of the desktop.
# $why is the reason.
check-login-missing = Viareto cannot start at login here: { $why }.

## The browsers found and the ones used by the settings

# $error comes from the system.
check-browsers-failed = The browsers cannot be listed: { $error }.
check-browsers-none = No browser was found on this computer, so no link can open.
# The primary browser, as part of the list of missing browsers below.
check-primary = primary
# The alternative browser, as part of the same list.
check-alternative = alternative
# $name is the name of a mode.
check-primary-mode = primary ({ $name })
# $name is the name of a mode.
check-alternative-mode = alternative ({ $name })
# $count is the number of missing browsers. $roles is a list such as "primary and alternative".
check-browsers-gone = { $count ->
    [one] Your { $roles } browser is not on this computer any more. The links open in another one.
   *[other] Your { $roles } browsers are not on this computer any more. The links open in another one.
}
# $browsers lists the installed browsers.
check-browsers-found = Found: { $browsers }.

## The rules. $count is a number, $rules lists names in quotes.

check-rules-off = No rule is switched on.
# $name is a rule in a list.
check-rule-name = “{ $name }”
# The remaining $count names do not fit.
check-rule-more = { $rules } and { $count } more
check-rules-gone = { $count ->
    [one] The links of one rule open elsewhere, because its destination cannot be used: { $rules }.
   *[other] The links of { $count } rules open elsewhere, because their destinations cannot be used: { $rules }.
}
check-rules-absent = { $count ->
    [one] One rule from another system has no destination on this one yet, so it is passed over: { $rules }.
   *[other] { $count } rules from another system have no destination on this one yet, so they are passed over: { $rules }.
}
check-rules-dead = { $count ->
    [one] No link can match one rule: { $rules }.
   *[other] No link can match { $count } rules: { $rules }.
}
check-rules-unknown = The browsers cannot be listed, so nobody knows whether the rules can open their links.
check-rules-ok = { $count ->
    [one] Your rule can match, and its destination is there.
   *[other] Your { $count } rules can match, and their destinations are there.
}

## Which browsers can use the extension

check-extension-unknown = Nobody knows the browsers, so nobody knows whether they can ask.
# $name is a browser and $error is the explanation.
check-extension-failed = { $name } cannot ask: { $error }.
check-extension-none = The extension can ask Viareto in no browser.
# $browsers lists names.
check-extension-ready = The extension can ask Viareto in { $browsers }.

## Settings of an organization. $why explains the error.

check-unmanaged = No organization manages Viareto here.
check-policy-error = What your organization has set has a mistake, so nothing of it counts: { $why }. Tell it to whoever manages this computer.
# $organization is the name. $rules and $settings are counts.
check-managed = Managed by { $organization }: { $rules ->
    [one] one rule
   *[other] { $rules } rules
    } and { $settings ->
    [one] one setting
   *[other] { $settings } settings
    } that you cannot change.
# $text is the previous sentence. $keys lists unknown settings.
check-policy-unknown = { $text } This version of Viareto does not know the following: { $keys }.

## Settings on several computers. $place is the folder. $why explains the error.

check-folder-local = Your settings are on this computer only.
check-folder-trouble = Viareto uses the settings that it knows, because those in { $place } cannot be used: { $why }. Your changes wait on this computer.
check-folder-shared = Your settings are in { $place }, for all your computers.

## The browser file. $file is its name. $added and $replaced list browser identifiers.

# $why explains the error.
check-file-failed = Your file { $file } has a mistake, so nothing in it counts: { $why }.
check-file-empty = Your file with browsers is empty.
check-file-add = Your file { $file } adds { $added }.
check-file-replace = Your file { $file } replaces what Viareto knows about { $replaced }.
check-file-both = Your file { $file } adds { $added } and replaces what Viareto knows about { $replaced }.

## Access to profiles. $browsers lists browser names.

check-profiles-unknown = The browsers cannot be listed, so nobody knows their profiles.
check-profiles-refused = The system does not let Viareto read which profiles these browsers have: { $browsers }. Links still open there, but you cannot choose the profile.
check-profiles-unreadable = The list of profiles of these browsers cannot be read: { $browsers }. Links still open there, but you cannot choose the profile.
check-profiles-menus = The system does not let Viareto use the menu of { $browsers }. Links still open there, but not in a profile or a private window that you choose.
check-profiles-unseen = Viareto reads the profiles of { $browsers } from its menu. Open it once.
check-profiles-none = No browser here has profiles that Viareto can use.
check-profiles-ok = Viareto can read which profiles your browsers have.

## Slack workspaces

# $count is the number of workspaces.
check-slack-known = { $count ->
    [one] Slack is signed in to one workspace, and its links open in the app.
   *[other] Slack is signed in to { $count } workspaces, and their links open in the app.
}
check-slack-permission = The system blocked access to Slack’s workspace list. Links that name a workspace by domain open in the browser. Client links with a workspace ID can still open in Slack.
check-slack-unreadable = Viareto could not read Slack’s workspace list. Links that name a workspace by domain open in the browser. Client links with a workspace ID can still open in Slack.
check-slack-none = Slack is not signed in to a workspace, so its links open in the browser.

## Information available when a link arrives. $why is a reason from the system.

check-source-guess = Viareto sees from which app a link comes, so a rule can use it. Where the system does not say it, Viareto takes the app in front.
check-source-mostly = This desktop hides from which app most links come. Viareto takes the app in front, so a rule for an app can be wrong when a program opens a link in the background.
check-source-no-guesses = Viareto sees which app has started it for a link. For some apps this desktop does not tell it, and then no rule for an app applies.
check-keys-ok = Viareto sees which keys you hold during a click, so the key for the alternative browser works.
check-keys-none = The key for the alternative browser does not work here, because { $why }.
check-titles-unused = No rule looks at the title of a window, so Viareto reads none.
check-titles-ok = Viareto can read the title of the window that a link comes from.
# $name is the permission in the system settings.
check-titles-ask = A rule looks at the title of a window, and the system does not let Viareto read it. The permission has the name “{ $name }”.
check-titles-refused = No rule can look at the title of a window here, because { $why }.
check-titles-unknown = A rule looks at the title of a window. The page Diagnostics in the settings says whether Viareto can read it.
check-picker-pointer = The picker appears above every window, at the pointer.
check-picker-window = The picker is a window like any other here: the desktop chooses its place and gives it the keyboard.
check-picker-none = No picker can appear here, because { $why }. Links open without a question.
check-own-ok = What the browser extension and other programs send comes to Viareto.
# Leave the viareto: scheme unchanged.
check-own-unknown = What the browser extension and other programs send does not come to Viareto, because the system does not know the links that begin with “viareto:”.
check-clipboard-off = Viareto does not look at what you copy. The options for that are switched off.
check-clipboard-ok = Viareto sees what you copy, as you have switched it on.
check-clipboard-failed = Copied links stay as they are, because { $why }.

## Where to find the browser choice in each installed Microsoft app

check-outlook = In Outlook it is under File, Options, Advanced, File and browser preferences.
check-new-outlook = In the new Outlook it is in the settings, under General, Files and links.
check-teams = In Teams it is in the settings, under Files and links.
check-office-none = Neither Outlook nor Teams is installed.
# Follows the list when there is more than one app.
check-office-shared = A choice in one of them counts for all.
# $places contains one or more complete sentences about the apps above.
check-office-apps = These apps have a setting of their own for the browser, and open links in Microsoft Edge until you change it. { $places }

## The test link. $error comes from the system. $app is an app name.

# $why explains why the check cannot run.
check-test-refused = The link was not sent. { $why }
check-test-failed = The link was not sent: { $error }.
check-test-not-opened = The system did not open the link: { $error }.
# $seconds is how long Viareto waited.
check-test-late = { $seconds ->
    [one] The link was sent, but it did not come to Viareto within one second.
   *[other] The link was sent, but it did not come to Viareto within { $seconds } seconds.
}
check-test-certain = The system said that it came from { $app }.
check-test-likely = Viareto took { $app } for the app that it came from.
check-test-unknown = The system did not say from which app it came.
# $from is the sentence about the sender.
check-test-arrived = The link came to Viareto, as every link does. { $from }

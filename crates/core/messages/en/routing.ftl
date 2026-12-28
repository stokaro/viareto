### How and why a link opens

## Destinations within a sentence

place-handler = the app for this kind of link
# $name is a shortcut or a program.
place-automation = the automation { $name }
place-nowhere = nowhere

## The destination that a rule or the user asked for

# The link arrived earlier, so the state of the keys is unknown.
route-old = the link comes from an earlier time
# $name is a destination. $why explains the problem.
route-unusable = { $name } cannot be used: { $why }. The link opens in the primary browser.
route-missing = it is not installed
# $name is the missing container of $browser.
route-no-container = The container { $name } of { $browser } does not exist. The link opens in { $browser } without it.
# $name is the missing profile of $browser.
route-no-profile = The profile { $name } of { $browser } does not exist. The link opens in { $browser } without it.
route-no-private = it cannot open a private window for a link
route-loop = it is a link router, and the link would come back
route-workspace = it is not signed in to this workspace
route-rule-only = only a rule can do that
route-absent = it has no destination on this system
route-no-name = it has no name
route-unconfirmed = it was not confirmed in the rule editor
route-depends = which browser it is depends on the moment
route-newer = this version of Viareto does not know it

## What happened to the link

route-browser-list = the list of browsers
route-command = Viareto does not open its own commands as links
# The title of the window was not read.
route-no-rule = no rule looks at it
# Reason for a change to the link. $destination is a browser or an app.
route-for = for { $destination }
# $count is the number of incorrect entries in the list.
route-host-lines = { $count } lines of the list of short link hosts are not host names
# How a link was expanded. $host is a host name.
route-network = over the network, { $host }
# How a link was unwrapped. $services is a list of services.
route-offline = offline, { $services }
# $kind is the key used in the rule file. $value is the text that matched.
route-matched = { $kind } { $value }

## Names of options in the log

option-arguments = launch arguments
option-title = title of the window
option-alternative = alternative browser
option-script = script
option-profile = profile
option-skip-locked = skip the picker while the screen is locked
option-background = background
option-new-window = new window
option-app-window = app window

## Why an option, rule or service was skipped

# When the organization has not given its name.
route-organization = your organization
# $by is the organization.
route-managed = { $by } does not allow it
route-own-link = the link came from the rule's own destination
# Refers to launch arguments.
route-no-arguments = they were not confirmed in the rule editor
route-off = the user switched it off
route-from-there = the link came from there
route-unchanged = the link has to open as it arrived, and only a browser can do that
# $name is a destination.
route-from = the link came from { $name }
route-locked = the screen is locked
# $name is a destination.
route-unsupported = { $name } does not support it

## When a browser cannot start or a link cannot open. $error can include a message from the system.

route-list-error = The browsers cannot be listed: { $error }
route-nobody = nobody sent a link
route-no-browser = No browser is installed.
# $name is a destination.
route-no-start = { $name } did not start: { $error }
route-not-picker = the picker is not a destination
# Refers to the picker.
route-no-picker = it cannot be shown
# $link is a single address.
route-lost-link = { $link } did not open: { $error }
# $count is at least two.
route-lost-many = { $count } links did not open: { $error }
route-none-installed = no browser is installed
# $name is a destination.
route-failure = { $name } cannot be used: { $error }.
# $problem is the preceding sentence.
route-instead = { $problem } The link opens in { $destination } instead.
# Two reasons after “because”. $reason explains the destination and $picked explains the choice within it.
route-because = { $reason }, and { $picked }

## Choosing between several browsers. Reasons after “because”.

picked-running = it was running
picked-last = it was used last
picked-only = no other of its list is on this computer
# $count is the number of browsers to choose from.
picked-ask = { $count } of its list are on this computer
# $name is a destination.
picked-no-stand-in = { $name } cannot stand in for it
picked-empty = it has no browser
# $case describes when to use a fallback. $problem says why it failed.
picked-case = For the case that { $case }: { $problem }.
# $because and $why are two reasons.
picked-neither = { $because }, and { $why }
# $because is why no browser applied. $why is why the fallback $name failed.
picked-failed = { $because }, and { $name } cannot be used: { $why }
# Refers to the sender of a link.
picked-no-source = it does not matter

### Browsers, senders and the destinations of links

## The profiles of a browser called $name

profiles-not-permitted = Profile access is off for { $name }.
profiles-not-chosen = Viareto cannot read the profiles of { $name } yet. Allow it on the page Browsers of its settings.
profiles-unreadable = Can’t read profiles for { $name }.
profiles-menu-unused = { $name } has its profiles in its menu. Viareto uses that when you choose so on the page Browsers of its settings.
profiles-menu-forbidden = The system does not let this program use the menu of { $name }.
profiles-menu-not-seen = Viareto reads the profiles of { $name } from its menu, while { $name } runs.
profiles-no-menu = The { $name } menu is unavailable.
profiles-no-arguments = This edition can’t select profiles for { $name }.
profiles-untested = { $name } — untested.
profiles-unknown = { $name } — profiles unsupported.

## A letter that selects a destination

letter-only = Type one letter.
# $letter is a single letter. $by is a browser or another destination.
letter-in-use = The letter { $letter } already belongs to { $by }.

## The default browser. Keep http and https as written.

# Stands in for a browser whose name is unknown.
role-other = another app
# $other is the other browser.
role-http = Viareto gets the links with http, and { $other } those with https, which are nearly all.
role-https = Viareto gets the links with https, and { $other } those with http.
# $https and $http name two different browsers.
role-split = { $https } is the default browser, and { $http } gets the links with http. The links that you click do not come to Viareto.
# $name is a browser name.
role-lost = { $name } is the default browser, so the links that you click do not come to Viareto.
role-unknown = Viareto is not the default browser, so the links that you click do not come to it.

## Reasons that follow “because” in a log entry

reason-primary = no rule matches and this is the primary browser
# $key is a modifier key.
reason-alternative = { $key } is held
reason-extension = the browser extension sent it
# $name is the name of a rule.
reason-rule = the rule "{ $name }" matches
# $name is a service such as Zoom.
reason-service = it is a link of { $name }
reason-requested = the sender asked for it
reason-chosen = it was chosen
# $from is a destination. $error can include the original system error.
reason-fallback = { $from } cannot be used: { $error }

## Groups of browsers at the beginning of a sentence

group-running = The running browser
group-last = The browser used last
group-shortlist = The short list

## Why no browser in the group could open a link

group-not-running = none of its browsers was running
group-no-last = none of its browsers was used since Viareto started
group-none = none of its browsers is on this computer

## Names of destinations within a sentence

# $name is a browser. $profile is one of its profiles.
name-profile = { $name } ({ $profile })
place-picker = the picker
place-nothing = nothing
place-clipboard = the clipboard
place-absent = nowhere on this system
place-running = the running browser
place-last = the browser used last
place-shortlist = the short list
place-unknown = a destination of a newer version
# $name is a destination. The switches choose how to open it. $values lists the arguments for the browser.
place-options = { $name }{ $background ->
    [true] , in the background
   *[false] { "" }
    }{ $window ->
    [true] , in a new window
   *[false] { "" }
    }{ $app ->
    [true] , as an app window
   *[false] { "" }
    }{ $arguments ->
    [true] , with { $values }
   *[false] { "" }
}
# $name is an app. $workspace is one of its workspaces.
name-workspace = { $name } ({ $workspace })

## Reasons from the system or a script

port-no-settings = this system has no settings for that
port-no-folder = this edition needs no permission for a folder
port-no-menu = no browser here has its profiles in a menu
port-no-automations = this system has no list of automations
port-no-run = this build cannot run automations
port-timeout = the server did not answer in time
port-script-time = the script ran too long and was stopped
port-no-scripts = this build cannot run scripts
# $message comes from the script.
port-script-threw = the script failed: { $message }

## Why the name of a sender may be a guess

source-command = The system names a terminal when you click a link in it. For a link that a command opens, Viareto can only guess it.
source-intermediary = It opens links through another program, and macOS names that one.
source-windows-settings = Windows opens the links of its settings without naming them.
source-flatpak = It runs in a sandbox, and the desktop opens its links without naming it.
source-snap = It runs in a sandbox, and snapd opens its links without naming it.
source-plasma = Plasma names only the apps that use the libraries of GNOME, such as Thunderbird. For the others, Viareto takes the app in front as a guess.

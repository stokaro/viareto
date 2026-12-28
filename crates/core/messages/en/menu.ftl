### The menu of the icon in the menu bar, the notification area or the panel.
### The entries are short. "…" stands at the end when a window follows.

# Opens the way to make Viareto the browser that gets every link.
menu-become-default = Make Viareto the Default Browser…
# Opens the messages about problems. $count (number): how many there are.
menu-messages = { $count ->
    [one] Show 1 Message…
   *[other] Show { $count } Messages…
}
# Opens the links that nobody has answered yet. $count (number): how many.
menu-waiting = { $count ->
    [one] Show 1 Waiting Link…
   *[other] Show { $count } Waiting Links…
}
# Heading above the list of the browsers. The user picks the one for links
# without a rule.
menu-open-links-in = Open Links In
# An entry of that list: Viareto asks for each link.
menu-ask = Ask Every Time
# An entry of that list: the browser that runs at the moment.
menu-running = Running Browser
# An entry of that list: the browser that was in front last.
menu-last-used = Browser Used Last
# An entry of that list: the picker with a few browsers only.
menu-shortlist = Ask with a Short List
# Starts a browser without a link. $browser: its name.
menu-start = Start { $browser }
# A submenu with the browsers, to start one without a link.
menu-start-browser = Start a Browser
# Opens the link that the user has copied.
menu-open-copied = Open Copied Link
# Opens the window with the links that were opened.
menu-history = History
# Opens the window that shows what Viareto does with each link.
menu-log = Log
# Opens the settings.
menu-settings = Settings…
# Opens a page of the project in the browser.
menu-feedback = Send Feedback…
# Ends the application.
menu-quit = Quit Viareto

## A browser for a while: the user has lent the links to another browser.

# Heading: which browser gets the links, until when, and how long that is.
# $browser: its name. $time: "18:00" or "Monday 09:00". $minutes (number).
menu-while = { $minutes ->
    [one] { $browser } until { $time }, 1 minute left
   *[other] { $browser } until { $time }, { $minutes } minutes left
}
# Adds time. $minutes (number): how much.
menu-while-more = { $minutes ->
    [one] 1 More Minute
   *[other] { $minutes } More Minutes
}
# The usual browser gets the links again at once.
menu-while-end = End Now
# A submenu with "30 Minutes" and "2 Hours", and the browsers in each.
menu-for-a-while = For a While
# An entry of that submenu. $minutes (number).
menu-while-minutes = { $minutes ->
    [one] 1 Minute
   *[other] { $minutes } Minutes
}
# An entry of that submenu. $hours (number).
menu-while-hours = { $hours ->
    [one] 1 Hour
   *[other] { $hours } Hours
}

## Modes, such as Work and Personal. Each has its own browsers.

# A submenu with the modes. $mode: the name of the one in force, by the user.
menu-mode = Mode: { $mode }
# Why this mode is in force. $time: "18:00" or "Monday 09:00". $next: the name
# of the mode after that.
menu-mode-chosen = Chosen by you until { $time }, then { $next }
# As above, when the times of the modes decide.
menu-mode-schedule = By schedule until { $time }, then { $next }
# As above, when no other mode follows.
menu-mode-schedule-only = By schedule
# As above. A Focus is a state of macOS or Windows, such as Do Not Disturb.
menu-mode-focus = As long as the Focus is on
# The times of the modes decide again.
menu-mode-follow = Follow the Schedule

## What a screen reader says about the icon, and its tooltip.

# $app is Viareto. $modes, $temporary and $lost are true or false. $mode is
# the current mode, $browser receives links until $time and $lost means
# another app has the links. $count (number) counts the ones still waiting.
menu-icon = { $app }{ $modes ->
    [true] , mode { $mode }
   *[false] { "" }
    }{ $temporary ->
    [true] , { $browser } until { $time }
   *[false] { "" }
    }{ $lost ->
    [true] , not the default browser
   *[false] { "" }
    }{ $count ->
    [0] { "" }
    [one] , 1 link is waiting
   *[other] , { $count } links are waiting
}

## Whoever looks after the computer has set something.

# Beside a setting that the user cannot change. $name: the organization.
managed-by = Managed by { $name }.

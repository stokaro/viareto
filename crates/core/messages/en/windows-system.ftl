### Messages from Windows

## Opening a link and reading the current session

# $name is an app. $scheme is a scheme such as https, without the colon.
win-scheme = { $name } takes only links that begin with { $scheme }:
win-no-lock = Windows does not say whether the session is locked
win-no-focus = this version of Windows has no focus sessions
win-no-window = Windows does not tell which window is in front
win-no-title = the app has no window with a title
win-no-source = Windows does not say which app opened the link

## The clipboard. $error comes from the system.

system-clipboard-error = the clipboard cannot be used: { $error }
win-busy-clipboard = another program does not let go of the clipboard

## Starting at login. $error comes from Windows.

win-registry = the registry: { $error }
# $path names the program.
win-long-path = Windows starts no program with a path as long as { $path }
win-no-startup = Viareto is switched off in Settings, under Apps, Startup, and that page did not open ({ $error })
# Invalid setting in the registry.
win-policy-value = it is neither a text nor a number

## Default browser. $error comes from Windows.

# $program is the path to the app.
system-gone = { $program } is gone
win-missing-entries = a part of its entries in the registry is gone
win-no-default = Viareto is registered, but its page in Settings did not open ({ $error }). Choose Viareto in Settings, under Apps, Default apps

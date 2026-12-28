### Messages from the Linux desktop

## Starting a program

# $name is a program name.
linux-no-program = the program { $name } was not found
linux-no-command = the desktop entry has no command

## Information from the desktop

linux-keys = Wayland does not tell an app which keys are held
linux-no-x = there is no X server to ask
linux-session-unknown = the login manager does not know this session
linux-no-focus = the desktops have no focus sessions

## The sender of a link, its window and its title

linux-source-sandbox = the app runs in a sandbox, and the desktop does not name it
linux-source-unnamed = the desktop does not say which app opened the link
linux-source-not-app = the program that sent the link belongs to no installed app
linux-no-title = the window has no title
linux-wrong-app = a window of another app is in front
linux-front-unnamed = the desktop did not name the window in front
linux-front-unknown = this desktop does not tell a program which window is in front
# $group is a systemd group name.
linux-source-service = a program without a window sent the link ({ $group })

## Position of the picker

linux-no-compositor = the Wayland compositor does not answer
linux-no-display = this session has no display
linux-ended = the desktop has ended

## Reading the active window on KDE Plasma

linux-bus-name = the bus gave no name
linux-kwin-script = KWin did not run the script

## When the desktop asks for permission. $why comes from the desktop.

linux-denied = the desktop does not allow it
linux-ended-question = the desktop ended the question
linux-no-answer = the desktop did not answer
linux-portal-error = the desktop's portal failed: { $why }
linux-disconnected = the connection was lost

## Global keyboard shortcuts

linux-no-keys = there are no keys yet
linux-no-session = the desktop did not open a session
linux-cannot-assign = the desktop has no way to assign them

## The KDE Plasma share menu

linux-share-socket = KDE's share menu names no socket
linux-share-error = KDE's share menu: { $error }

## Starting at login and choosing a default browser

linux-watch-default = the lists of default apps cannot be watched: { $error }
# The reason given to the desktop when asking for permission to start at login.
linux-start-reason = Viareto opens each link in the browser you choose.
# Description in the desktop entry for starting at login. Keep it on one line.
linux-start-comment = Opens each link in the browser you choose
linux-no-home = there is no home folder
# Why the Flatpak build cannot check the default.
linux-flatpak = the Flatpak sandbox hides it
linux-bus-start = the session bus does not know how to start it

## The clipboard

linux-clipboard-silent = the program with the content does not answer
linux-clipboard-hidden = the desktop shows a copy only to the window in front
linux-clipboard-changes = other programs change it all the time
linux-clipboard-busy = another program was faster
linux-clipboard-long = the content is too long

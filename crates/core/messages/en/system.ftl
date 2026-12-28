### Messages from the operating system

## A file, program or registry key and the original error

# Leave the system message in $error intact.
system-detail = { $name }: { $error }
# Why a platform cannot assign a shortcut through a desktop portal.
system-keys-here = a program takes the keys itself here

## Running a program for a rule. $folder is a path. $error comes from the system.

program-path = { $folder } is not a readable path
program-write = the file for it cannot be written to { $folder }: { $error }
# $code is the exit code.
program-code = it ended with exit code { $code }
# $status describes how the program ended.
program-status = it ended early, { $status }
# $seconds is the time limit.
program-time = it did not end within { $seconds } seconds

## What needs the running application

system-no-copy = the copy would be gone at once, because Viareto does not run
system-no-front = only the Viareto that stays open sees which browser was in front

## Handing a link to the running application

handover-command = a command sent the link
handover-version = it is of another version than this program
handover-silent = it does not answer
handover-no-window = it runs without windows
handover-no-answer = the running application did not answer
handover-message = a message of another version
handover-cannot = nobody here can do that
handover-next = a click for the next one
handover-stuck = the sender did not let go
handover-stopped = no more links arrive: { $error }
# $name is an environment variable.
system-missing-variable = the environment variable { $name } is not set

## The browser extension, profiles and web apps

system-no-extension = the extension of Viareto did not answer there
# $name is Flatpak or Snap.
host-sandbox = it comes from { $name } and cannot start a program outside of it
system-unsupported = this system is not supported
host-no-folder = Viareto does not know where it keeps its data
host-missing = { $path } is not there or not right
# $key is a Windows registry key.
host-registry = the registry has no { $key }
# $site is a web origin.
web-app-site = it opens only pages of { $site }
web-app-web = it opens only pages of the web

## Using a menu of Safari

safari-read = its menu cannot be read
safari-missing = the profile is not in its menu
safari-no-private = its menu has no private window
safari-no-window = it opened no window
safari-no-answer = its menu does not answer
safari-wrong-profile = it opened a window of another profile
safari-not-private = it opened a window that is not private
safari-not-front = its window did not come to the front

## Files, folders and preferences. $path and $folder are paths.

system-not-file = this is not a file
system-no-parent = { $path } has no folder
system-copies = { $path } has too many old copies
# $name identifies the app.
system-preferences = the preferences { $name }
system-no-folder = there is no folder { $folder }

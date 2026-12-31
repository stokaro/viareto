### Messages from macOS

## The system settings. Match the names of pages in this version of macOS.

# Through macOS 26.
mac-accessibility = Accessibility
# macOS 27 through 27.2.
mac-device-control = Device Control and Data Access
# From macOS 27.3 on.
mac-protection = System & App Protection Override

## Reading the preferences of an organization

mac-large-value = a number is too large
mac-no-dictionary = it is no dictionary
mac-not-value = a value is neither a text, a number, a list nor yes or no

## An app for a website

mac-no-app-profile = no profile of its browser has the app
mac-no-app-browser = the browser of the app is not installed

## Profiles, windows and the source of a click

mac-no-menu = an app in the App Sandbox cannot use the menu of another one
mac-no-source = the link did not come from the system
mac-menu-denied = macOS does not let Viareto use its menu
mac-launch-failed = it did not start
mac-no-app = no app has started the program
system-unknown-source = nobody knows the app that the link came from
mac-sandbox-access = This edition can’t request access to other apps’ data
mac-sandbox-titles = this edition cannot read window titles in the App Sandbox
mac-sandbox-arguments = the App Sandbox prevents Viareto from passing arguments to a browser
mac-no-title-access = macOS does not let Viareto read it yet
system-no-processes = the list of processes cannot be read
mac-no-title = the app has no window with a title, or macOS does not let Viareto read it

## Launching applications and shortcuts

# open is the name of the command. $status comes from the system.
mac-open-ended = open ended with { $status }
mac-no-shortcuts = the App Sandbox keeps Viareto from running shortcuts
# $name is an app name.
system-not-installed = { $name } is not installed
# $path names a file or folder.
system-not-found = { $path } does not exist

## Access to the settings folder across launches in the App Sandbox
mac-folder-remember = Viareto could not save permission to use this folder. Choose the folder again.
mac-folder-denied = Viareto cannot access this folder. Check that it is available. If necessary, stop sharing settings and choose the folder again.

# The user has chosen another folder than the one of the browser.
mac-other-folder = The profiles are in another folder: { $folder }. Open the panel again and choose that one.

# The user has chosen another folder than the one for scripts.
mac-script-folder = Scripts for Viareto go into another folder: { $folder }. Open the panel again and confirm that one.
# $error comes from the system.
mac-script-failed = the script for browsers has failed: { $error }

## Default browser

mac-default-ask = macOS asks for this only in the name of the application: use its menu
mac-default-remove = macOS lets only the application give the links back: open its settings, under Advanced, or choose another default browser in System Settings, under Desktop & Dock

## What macOS can tell Viareto

mac-no-keys = macOS does not say which keys are held
mac-no-session = this process is not part of a window session
mac-no-focus = macOS has a filter for a Focus instead

## Starting another instance of an application. $path names its bundle.

mac-missing-bundle = { $path } cannot be found
# $status is the error code from macOS.
mac-no-start = { $path } did not start (error { $status })

## Reading the clipboard

# $code is the signed error code.
mac-clipboard-error = the clipboard answered with error { $code }
mac-clipboard-none = there is no clipboard
mac-clipboard-many = too many items
mac-clipboard-no-forms = the item has no forms
mac-clipboard-no-content = the form has no content

## Start at login

mac-no-startup = the system has no login items for apps
mac-startup-old = starting at login needs macOS 13
mac-startup-app = only the application can start at login

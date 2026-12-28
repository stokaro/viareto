### The window of the first start, and the rows that the settings share with
### it.

# The title of the window.
welcome-title = Welcome to Viareto
# The name of its only page, for a screen reader.
welcome-page = Welcome
# Closes the window.
welcome-done = Done
# What Viareto does, in one line.
welcome-about = Each link opens where it belongs
# The same in two sentences.
welcome-about-text = You click a link in any app, and Viareto opens it in the browser, the profile or the app that your rules choose. It can also ask you each time.
# Below the choice of the primary browser.
welcome-primary-help = You can add rules for the links that belong somewhere else.
# The label of the text that follows.
welcome-inside = Links inside a browser stay there

## The text for each system. "Open Copied Link" is the entry menu-open-copied,
## and the end names the place where the menu is.

welcome-inside-macos = A browser opens the links on its own pages itself. To send one through Viareto, copy it and choose Open Copied Link from the icon in the menu bar.
welcome-inside-windows = A browser opens the links on its own pages itself. To send one through Viareto, copy it and choose Open Copied Link from the icon in the notification area.
welcome-inside-linux = A browser opens the links on its own pages itself. To send one through Viareto, copy it and choose Open Copied Link from the icon in the panel.
# There is no icon, because the desktop has no place for one.
welcome-inside-no-icon = A browser opens the links on its own pages itself. To send one through Viareto, copy it and choose Open Copied Link from the menu of the settings.
# Follows the text above.
welcome-inside-extension = The browser extension of Viareto does it from the page.

## The primary browser

# Gets every link that no rule handles.
primary-browser = Primary browser
# Other words that find this row in the search of the settings.
primary-browser-search = default, main

## Whether Viareto is the default browser

default-is = Viareto is the default browser
default-is-text = The links you click in other apps come to it.
default-is-not = Viareto is not the default browser
# In the warning, $status names the app that gets links and $action
# explains how to change the default. Each is a complete sentence.
default-warning = { $status } { $action }
# The label of the row while the system gives no answer, and that answer.
default-unknown = Default browser
default-unknown-text = The system does not say which browser is the default one.
default-search = default, links
# The label of a command for the terminal.
default-command = Command
default-command-search = terminal, xdg-settings
# What the user has to do. "Set default" and "Web browser" are the words of
# Windows.
default-how-command = This desktop does not let an app change it. Run the command below in a terminal.
default-how-settings = On Windows 11, choose Set default at the top of the page that opened. On Windows 10, choose Viareto under Web browser.
default-how-macos = macOS asks you to confirm a change.
default-how-windows = Windows lets you change it in Settings.
default-how-linux = One press changes it.

## Start at login

login-start = Start at login
login-start-search = startup, autostart, boot, log in
login-start-help = The first link then opens without a delay.
# The user has switched it off in the system. The names are those of the
# system's own settings.
login-refused-macos = Viareto is switched off in System Settings, under General, Login Items.
login-refused-windows = Viareto is switched off in Settings, under Apps, Startup.
login-refused-linux = The desktop does not start Viareto.

## Rules of another link router on this computer. $router: its name.

setup-rules = Rules of { $router }
setup-rules-help = { $router } is set up on this computer. Viareto reads its settings when you press the button, and changes nothing in them. You see the rules before they are added.
setup-rules-search = import, other, router
# Reads the rules.
setup-import = Import…

### Starting and stopping the desktop application

## Messages from the program, including a start without a window.
## $why is an explanation. $error comes from the system.

start-another = another Viareto is running
start-beside = another Viareto is running, so this one ends
start-silent = the running Viareto does not answer
start-no-window = the running Viareto shows no window: { $why }
start-display = Viareto cannot use the display: { $error }
start-linux-shell = Install the GTK or Plasma edition of Viareto. The desktop program could not start ({ $error }).
start-no-display = Viareto can show no window here
start-stays = the running Viareto does not end
start-unsupported = this system is not supported
start-missed = the running Viareto did not take the link: { $why }
start-share-read = Viareto could not read the shared link.
start-share-links = Share a complete HTTP or HTTPS link. To share several links, put each one on a separate line.
start-not-listening = links from other programs do not arrive any more: { $why }
start-role = a change of the default browser is seen later: { $why }
start-clipboard = copied links stay as they are: { $why }
start-copy = a copied link stays as it is: { $why }
start-history = the history was not written: { $error }
start-settings = the settings cannot be read: { $error }
# $file is a path. Keep the command unchanged.
start-rules = no window can show the rules in { $file }; add them with viareto-cli rules import
# $argument is what the user typed. Keep the command unchanged.
start-argument = { $argument } is no link; see viareto --help

## What the desktop program prints for --help. Leave the commands unchanged.

start-help =
    Usage: viareto [LINK...]

    Opens each link where the rules say. Without a link it starts the application, or shows the settings of the one that runs.

    The settings and the rules on the command line:
      viareto-cli features    what is planned and built on each platform
      viareto-cli --help      every command

## Commands from the Shortcuts app on macOS

# $command is the name of a command.
action-unknown = { $command } is no command for an action
# $program is the name of an executable. $error comes from the system.
action-failed = { $program } does not start: { $error }

## Replies to the browser. The protocol stays in English.

page-local = viareto-cli answers this itself
page-no-link = this is no link to a page
page-no-browser = the browser that asks is not known
page-ending = Viareto is ending

## Explanations from the desktop. $error comes from the system.

shell-handoff = The page from another device did not arrive: { $error }
shell-bus = The desktop cannot pass links over D-Bus: { $error }
shell-default-bundle = macOS makes only an app bundle the default browser. This program runs without one.
shell-notices-bundle = macOS shows notices of an app bundle only. This program runs without one.
shell-notices-mac = macOS does not show the notices of Viareto. You can allow them in System Settings, under Notifications.
shell-notices-windows = Windows does not show the notices of Viareto. You can allow them in Settings, under System, Notifications.
shell-all-notices-windows = Windows shows no notices of any app. You can allow them in Settings, under System, Notifications.
shell-notices-policy = The administrator of this computer has turned the notices off.
shell-no-notices-windows = Windows does not show the notices of Viareto.
shell-no-notices-linux = This desktop does not show notices.

## Why the application that sent a link is unknown

sender-other-device = the page came from another device
sender-airdrop = the link came through AirDrop
sender-program = a program that is no app sent the link
sender-unnamed = the system did not name the sender

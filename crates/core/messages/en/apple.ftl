### Texts read by macOS outside Viareto. The bundle build writes the native strings tables.

## The two entries in the system Services menu. macOS also shows each explanation.
mac-service-open = Open Links with Viareto
mac-service-open-help = Opens every link in the selection. Your rules decide where.
mac-service-choose = Open Links with Viareto Picker…
mac-service-choose-help = Asks where to open the links in the selection.

## Action names and descriptions in the Shortcuts app.
intent-open = Open Links in a Browser
intent-open-help = Opens links in the browser, the profile or the private window that you choose. The rules of Viareto are not asked.
intent-background = In the Background
intent-background-help = Leaves the browser behind the current window.
intent-get-primary = Get the Primary Browser
intent-get-primary-help = Says where links open that no rule of Viareto handles.
intent-set-primary = Change the Primary Browser
intent-set-primary-help = Chooses where links open that no rule of Viareto handles.
intent-get-alternative = Get the Alternative Browser
intent-get-alternative-help = Says where links open while you hold the key for the alternative browser of Viareto.
intent-set-alternative = Change the Alternative Browser
intent-set-alternative-help = Chooses where links open while you hold the key for the alternative browser of Viareto.
intent-start-primary = Start the Primary Browser
intent-start-primary-help = Starts the primary browser without a link.
intent-start-alternative = Start the Alternative Browser
intent-start-alternative-help = Starts the alternative browser without a link.
intent-start = Start a Browser or a Profile
intent-start-help = Starts a browser, one of its profiles or its private window without a link.
intent-clean = Remove Tracking from Links
intent-clean-help = Takes the parameters out of links that only follow the reader. Other links stay as they are.
intent-read = Read the File from a Rule
intent-read-help = A shortcut that a rule of Viareto runs gets a file as its input. This action gives you the link in it, the app with the click, and what else is known.

## Action summaries. Each value is an editable field in Shortcuts.
## $links is a list of URLs, $browser is a destination, $file is an input file.
intent-open-summary = Open { $links } in { $browser }
intent-primary-summary = Make { $browser } the primary browser
intent-alternative-summary = Make { $browser } the alternative browser
intent-start-summary = Start { $browser }
intent-clean-summary = Remove tracking from { $links }
intent-read-summary = Read { $file } from a rule

## Browser choices, parameters and fields of the link returned to Shortcuts.
intent-browser = Browser
intent-hidden = Hidden in the Picker
intent-picker = Ask with the picker
intent-name = Name
intent-id = Identifier
intent-link = Link
intent-links = Links
intent-arrived = Link as It Arrived
intent-context = Link from a Rule
intent-file = File
intent-date = Date
intent-way = Way
intent-source = Source App
intent-source-id = Identifier of the Source App
intent-keys = Held Keys
intent-rule = Rule

## Focus filter and the names of its selected fields.
intent-focus = Change the Primary Browser or the Mode
intent-focus-help = While the Focus is on, links that no rule handles open in this browser, or Viareto is in this mode. Afterwards the browser and the mode from before are back.
intent-primary = Primary Browser
intent-mode = Mode
intent-primary-or-mode = Primary Browser or Mode
intent-primary-and-mode = Primary Browser and Mode

## An action in Shortcuts could not finish. $reason is a system error.
intent-primary-unset = No primary browser is chosen yet.
intent-alternative-unset = No alternative browser is chosen yet.
intent-primary-unsupported = The primary browser is none that an action can name.
intent-alternative-unsupported = The alternative browser is none that an action can name.
intent-no-link = There is no link to open.
intent-failed = Viareto could not do it.
intent-no-start = Viareto does not start.
intent-no-home = There is no home folder.
intent-long-home = The path of the home folder is too long.
intent-unknown = The running Viareto does not know this action. Start it again.
intent-no-answer = Viareto does not answer.
intent-cannot-connect = Viareto cannot be reached: { $reason }

## The sandbox offers ordinary browsers only.
intent-sandbox-open-help = Opens links in the browser you choose without applying Viareto's rules.
intent-sandbox-start = Start a Browser
intent-sandbox-start-help = Starts the browser you choose without opening a link.
intent-sandbox-read-help = Reads a link, its source app and other details from a file supplied to Shortcuts. Rules in this build cannot run shortcuts.

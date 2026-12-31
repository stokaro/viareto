# Shortcuts and Focus on macOS

Viareto has actions for the Shortcuts app and a filter for a Focus. Both need macOS 13 or later. Start Viareto once, so that macOS learns of them. Windows and Linux have no such app; the [command-line program](development.md#command-line-contract) has the same operations everywhere.

The [sandboxed development build](development.md#try-the-macos-sandbox) includes the same ten actions and the Focus filter inside Viareto. Its browser choices omit profiles and private windows. The action for starting a browser is called “Start a Browser” there. “Read the File from a Rule” can read a file supplied to Shortcuts, for example one from the standard edition. A rule in this build still cannot run a shortcut as its destination. That would ask another application to run an automation for Viareto.

## Actions

Search for "Viareto" in the list of actions. macOS can display the names, fields, summaries and explanations in English or Russian. The same applies to the Focus filter. Switching the language in Viareto has no effect on Shortcuts. A saved shortcut keeps the same actions, browser identifiers and profile names in either language.

| Action | What it does | The same in a terminal |
| --- | --- | --- |
| Open Links in a Browser | Opens links in a browser, a profile, a private window or the picker, on request behind the current window. The rules are not asked | `open --app … LINK...` |
| Get the Primary Browser, Get the Alternative Browser | Returns the browser, with its name and its identifier | `primary`, `alternative` |
| Change the Primary Browser, Change the Alternative Browser | Sets it | `primary set`, `alternative set` |
| Start the Primary Browser, Start the Alternative Browser | Starts it without a link | `start`, `start --alternative` |
| Start a Browser or a Profile | Starts it without a link | `start --app …` |
| Remove Tracking from Links | Returns the links without tracking parameters | `clean LINK...` |
| Read the File from a Rule | Returns what the input of an [automation](automation.md) says: the link, the source app, the held keys, the rule | `context FILE` |

A field for links takes text with a link on each line, or the result of the action before: "URL", "Get URLs from Input" or "Remove Tracking from Links". A field for a browser offers what the picker shows, in the same order, and then what is hidden there. It also takes a variable: the result of "Get the Primary Browser", or text with the name or the identifier of a browser. The identifier stays the same as long as the browser and the profile are there, so a shortcut can compare it.

macOS asks at the first run of a shortcut whether it may run actions from Viareto, and whether it may pass a result to them. An action starts Viareto when it does not run. When an action fails, Shortcuts shows why.

## A Focus with another primary browser

Open System Settings > Focus, choose a Focus, and add the filter "Viareto" under "Focus Filters". The filter has a browser and a [mode](modes.md), and one of them is enough. Links that no rule handles then open in the browser of the filter while the Focus is on. With a mode, its browsers and its rules count.

When the Focus ends, the browser and the mode from before are back, also when Viareto was started again in the meantime. One Focus can follow another. If you choose another primary browser or another mode during the Focus, that choice stays.

The settings say when a Focus has chosen the primary browser or the mode. An exported file has neither. On other systems a script can do the same with `viareto-cli focus begin` and `viareto-cli focus end`. On Windows 11 a focus session can bring a mode, see [modes.md](modes.md#which-mode-is-in-force).

## How it works

The actions and the filter use App Intents. The Swift code in [shortcuts](../crates/platform-macos/shortcuts) turns each action into a command of `viareto-cli`. A test compares the two lists.

In the standard Mac build the code runs in an extension with its own sandbox.

```mermaid
sequenceDiagram
    participant S as Shortcuts or Focus
    participant E as ViaretoShortcuts.appex
    participant V as Viareto
    participant C as viareto-cli
    S->>E: action with its values
    E->>V: the command (starts Viareto when nobody listens)
    V->>E: ready and the process number
    E->>V: yours
    V->>C: runs it
    C->>V: JSON, or what went wrong
    V->>E: the answer
    E->>S: the result
```

Both senders check the complete reply before handing over a command. The first line must fit in 64 bytes including the newline. A `ready` reply must include the process number. A resident that is closing can reply `closed` before taking the command. The sender can try again then. Once it sends `yours`, it never repeats the command, even if it loses the answer.

The sandbox lets the extension reach the socket of the running application and nothing else of the user. The [steps](architecture.md#entry-on-each-platform) are those of a click, so a command is not run twice. Viareto runs only the commands that the actions need.

The [edition for the Mac App Store](interface.md#free-mode) has a free mode with two browsers or profiles. There Viareto looks at a command before it runs it. A link for another browser goes to the picker, and the action does not start another browser.

In the sandboxed build the Swift code runs in the application. It waits for the listener to start and uses the same exchange inside the application's container. There is no second process to start Viareto or reach through another sandbox. The command-line helper inherits the application's sandbox.

The [development checks](development.md#try-the-macos-sandbox) test the packaged metadata, translated labels and calls to the action code. Discovery by Shortcuts, a saved shortcut after an upgrade and a real change of Focus still need testing with a signed store build.

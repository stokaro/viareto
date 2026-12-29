# Automations

A rule can run something of yours in place of a browser: a shortcut of the Shortcuts app on macOS, a program or a script on Windows and Linux. It gets everything Viareto knows about the click, and it decides what happens to the link.

Choose "A Shortcut" or "A Program" under "Open in" in the editor of a rule. [settings.md](settings.md) has the fields of `automation`, and [rules.md](rules.md) says which links a rule matches.

In the [sandboxed macOS development build](development.md#try-the-macos-sandbox) you cannot select a shortcut for a new rule. A rule saved in the standard build keeps its shortcut. The editor explains the restriction, and a link that matches that rule falls back to the browser.

## What it gets

Viareto writes a JSON file and passes its path:

- **macOS.** The file is the input of the shortcut, as if the user had run `shortcuts run "Read Later" --input-path FILE`. In the shortcut, the action ["Read the File from a Rule"](shortcuts.md) gives you the link and the rest. On macOS 12, "Get Dictionary from Input" reads the file, and "Get Dictionary Value" with the key `link` has the link.
- **Windows and Linux.** `{context}` in an argument stands for the path of the file. A new rule has it as its only argument. Each line of the field "Arguments" is one argument, so spaces need no quotes.

```json
{
  "schema_version": 1,
  "opened": 1766570400000,
  "link": "https://example.com/article",
  "arrived": "https://example.com/article?utm_source=mail",
  "channel": "click",
  "source": { "id": "com.example.mail", "name": "Mail Example", "confidence": "certain" },
  "keys": ["alt"],
  "rule": { "id": "rule-1", "name": "Save for later" },
  "background": false
}
```

| Field | Meaning |
| --- | --- |
| `schema_version` | 1. It is raised when a field changes its meaning or goes away. A new field does not raise it |
| `opened` | When the automation started, in milliseconds since 1970 |
| `link` | The link as a browser would get it, after the cleanup and the scripts |
| `arrived` | The link as it came to Viareto |
| `channel` | The way it came, with the values of `channel` in a [rule](settings.md#format) |
| `source` | The app of the click with `id`, `name` and `confidence`, which is `certain` or `likely`. `null` when Viareto does not know it |
| `keys` | The modifier keys held at the click. `null` where the system does not tell |
| `rule` | The rule that ran the automation |
| `background` | The click or the rule asked to stay in the background |

Only the user can read the file. Viareto deletes it when the automation ends, so a program that needs it for longer has to copy it.

## A link is text from somebody else

Nothing of a link is on the command line, and Viareto starts the program without a shell. A script has to be as careful: put the link in quotes, pass it after `--` where the program knows that, and never build a command from it.

`viareto-cli context FILE --link` prints the link of the file, and `--json` all of it. A script that keeps the links in a file:

```sh
#!/bin/sh
link=$(viareto-cli context "$1" --link) || exit 1
printf '%s\n' "$link" >> "$HOME/links.txt"
```

The same for PowerShell, with the program `powershell.exe` and the arguments `-NoProfile`, `-File`, the path of the script and `{context}`, each on a line of its own:

```powershell
$context = Get-Content -Raw -Encoding UTF8 -LiteralPath $args[0] | ConvertFrom-Json
Add-Content -Encoding UTF8 -LiteralPath "$HOME\links.txt" -Value $context.link
```

## When it fails

An automation has done its work when it ends with exit status 0. The log then says that it ended. In every other case the link opens in the primary browser, and a message names the automation and the reason:

- It cannot be started, or there is no shortcut with this name.
- It ends with another exit status. The first line that it writes to standard error is in the message.
- It has not ended after 60 seconds. Viareto stops it and everything it has started.

Viareto waits for the end, so a program with a window that should stay has to be started by a script that does not wait for it. Other links do not wait. Several links that are opened together run the automation once for each link, one after the other.

On Windows, a console program runs without a window.

macOS asks the user before a shortcut does something for the first time, such as "Allow “Read Later” to copy to the clipboard?". The minute goes on while the question is open. Run a new shortcut once in the Shortcuts app and answer there.

## Who may add one

An automation runs a program with the rights of the user, so one that comes from a file with rules or settings does not run at once. Its rule is added switched off, and the editor has the switch "Allow this rule to run it". Switching it on and saving the rule allows the automation and switches the rule on.

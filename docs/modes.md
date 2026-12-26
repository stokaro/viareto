# Modes

A mode such as "Work" or "Personal" has browsers of its own, and a rule can be limited to some modes. Exactly one mode is in force. The mode "Default" is always there. It has the browsers of the page Browsers in the settings.

A user who needs no modes sees only the page "Modes" in the settings. The menu, the rule editor and the page Shortcuts say nothing about modes until the user adds one.

## What a mode has

| Field | Meaning |
| --- | --- |
| Name | Shown in the menu, in the rule editor and in the log. Two modes cannot have the same name |
| Primary browser, alternative browser | The browsers while the mode is in force. "As in the mode Default" follows the page Browsers |
| Schedule | Days and times at which the mode is in force by itself |
| Focus session | On Windows 11, a focus session brings this mode |

A rule names its modes under "Modes" in the rule editor. When all of them are on, the rule has no limit, and it applies in a mode that is added later too. Rules, their order and everything else in the settings are the same in every mode.

## Which mode is in force

```mermaid
flowchart TD
    F{Is a Focus on that chose a mode,<br/>and no switch by the user<br/>since then?} -->|yes| FM[that mode]
    F -->|no| S{Did the user switch<br/>since the schedule last<br/>changed the mode?}
    S -->|yes| SM[the mode of the user]
    S -->|no| T{Has a mode a time<br/>that covers now?}
    T -->|yes| TM[the upper one<br/>of these modes]
    T -->|no| D[Default]
```

- **The user switches** in the menu, on the page Modes, with a shortcut, or with `viareto-cli mode set`. All four do the same, at once, and the switch is still there after a restart.
- **A schedule** switches at its times. A switch by the user holds until the schedule wants another mode the next time. "Follow the Schedule" ends it earlier. Without any schedule it stays.
- **A time that ends before it starts** goes on until the next day. The day is the one on which it starts. A time with the same start and end lasts a whole day.
- **When times overlap,** the upper mode in the list counts.
- **When the clocks change,** the schedule goes by what the clocks show. A time that comes twice counts from its first occurrence, and one that is left out counts from the moment of the jump.
- **A Focus** on macOS chooses a mode with the [filter of Viareto](shortcuts.md#a-focus-with-another-primary-browser), and a focus session on Windows 11 brings the mode that has the switch for it. The mode from before is back when it ends. A switch by the user during that time counts more and stays.

The mode is computed for each link from the settings and the time. No timer has to run for that, so the first link after a sleep or a restart gets the right mode. The application looks at the clock only to keep the menu and the settings up to date, and only while a schedule or a browser for a while exists: at the next change, or after a minute.

The menu names the mode, says why it is in force and until when, and lists the others. The name of the icon in the tray has the mode too.

## A browser for a while

"For a While" in the menu makes a browser, or the question of the picker, the primary one for 30 minutes or 2 hours, in every mode. `viareto-cli primary set --for MINUTES` takes any time up to a day. Until it is over, the menu says how many minutes are left and has "30 More Minutes" and "End Now". Then the browser from before is back. A primary browser that the user chooses in that time ends it too.

The submenu is there once the user has a mode. A browser for a while that the command line has chosen shows in the menu also without one.

These choices for the primary browser count in this order: the browser for a while, the browser of a Focus, the one of the mode, the one of the mode "Default". Rules come before all of them, as always.

## Deleting, moving and sharing

- When rules are limited to a mode that is deleted, a question asks what happens to them. "Keep the Rules" takes the mode out of them, and a rule that was limited to this mode alone applies in every mode then. "Delete Them Too" deletes the rules of this mode alone.
- A [settings file](settings.md#moving-settings) has the modes with their browsers and schedules. It does not have what belongs to the moment: the switch of the user, the Focus, and the browser for a while.
- A [rules file](rules.md#rules-in-a-file) has the names of the modes that its rules need. The import takes the mode with the same name, and otherwise adds one without browsers of its own.

A link cannot switch the mode: the [`viareto:` scheme](url-scheme.md) has no command for it, because every web page can open such a link.

## In a terminal

```sh
viareto-cli mode                      # the mode in force, and why
viareto-cli mode list
viareto-cli mode set work
viareto-cli mode next
viareto-cli mode reset                # follow the schedule again
viareto-cli primary set --app firefox --for 30
viareto-cli primary reset
viareto-cli focus begin --mode work   # until `focus end`
viareto-cli route --mode work https://example.com/   # changes nothing
```

A script of the user can switch the mode for something that Viareto does not know, such as the network. On Linux `focus begin --mode` and `focus end` in the scripts of a desktop do what the filter of a Focus does on macOS.

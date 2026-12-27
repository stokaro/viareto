---
name: viareto-design
description: "Design, change or review a window, a menu, the picker, a notice or a text of Viareto on macOS, Windows or Linux, and take or review its screenshots. Not for changes that nobody can see."
---

# Make it look like a part of the system

Read [the page about the interface](../../../docs/interface.md) for the surface that changes. It says what each platform uses today and why.

## Before the first line of code

1. Say what the user wants to do at this place, what is there before, and what is there after: nothing yet, one, many, a problem, a slow answer.
2. Look at how the system's own apps do it: System Settings and Finder, the settings of Windows 11, GNOME Settings, and Plasma for a window under KDE. Take the control that they take.
3. Describe it in `crates/ui-model` first. If the description has a word that belongs to one toolkit, it is in the wrong place. A shell chooses the control, the application chooses the words.

## The bar on each platform

- **macOS.** AppKit controls at their standard sizes: 13 pt text, 11 pt for notes. A settings window has a toolbar of panes and a grid with labels on the left. Check boxes for options, a sheet for a dialog with rows, an `NSAlert` for a question. Return never deletes.
- **Windows.** WinUI 3 with its theme brushes. A row of settings is a card, the control stands on the right. Symbols from Segoe Fluent Icons. A window follows the light and the dark theme and a high contrast.
- **Linux.** libadwaita rows and dialogs, symbolic icons by their names in the Adwaita set, with a look at the same window under Plasma, whose theme has other pictures for some of them. A name that ends in `-symbolic` can fall back to another icon there.

On all of them: every action has a key, a screen reader says what a sign means, no color carries a meaning alone, and nothing moves when a problem comes or goes.

## What went wrong before

- Room for a sign that is not there. A hidden prefix or an empty column moves every other row. Compare the pictures of rows that did not change.
- A menu entry without its icon, or with a picture where the platform has none in this menu.
- A text that a control changes while the user types: AppKit turns two hyphens into a dash.
- A popup without a click. Wayland closes it at once, and a picture of it shows nothing.
- Words that name a control of one system in a window of another one.

## Words

Short sentences without marketing. Buttons are verbs, with "…" when something more is asked. Say what happens, then what the user can do. Never blame the user, and never say "please wait" without saying for what.

## Pictures

A change that somebody can see needs pictures of the real program on every system. [The conventions](../../../screenshots/README.md) say how to take them and what the names are. Look at each one yourself, in light and in dark, beside the one from before. A passing build says nothing about a gap of six points.

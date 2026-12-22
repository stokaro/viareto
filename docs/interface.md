# The interface model

`crates/ui-model` describes what Viareto shows. This page is the contract between the application, which fills the descriptions, and a shell, which draws them. The types and their fields are documented in the crate.

The macOS shell draws the tray menu and the picker. The texts in the samples are drafts.

## Surfaces

| Surface | Described by |
| --- | --- |
| Tray menu | `Tray`: the icon, its label and menu entries |
| Browser picker | `Picker`: entries, the link, actions and what the held keys do |
| Settings, rule editor, script editor, welcome | `Form`: pages, sections and rows with a control |
| History, log | `Table`: columns, groups of records, and rows with search and filters above them |

A dialog stands in front of a window: an alert, a sheet with rows, or the panel for a file.

## What the application does

1. It keeps a `Screen` for each open surface and gives its `Frame` to the shell.
2. It passes every `Event` through `Screen::check` and applies only those that pass.
3. After a change it describes the surface again and calls `Screen::update`. When that returns a frame, the shell draws it.

Every text is in the user's language and ready to show, including texts that a control needs between two states, such as what a shortcut field says while it waits for keys. An option that the platform does not have is left out of the description.

## What a shell does

- It draws what the frame says and nothing else. It does not decide what a control does, and it adds no text.
- It keeps the controls whose keys stay the same, so that the focus, the scroll position and the cursor survive an update.
- It reports each action with the key of the control and the serial number of the frame the user saw.
- It uses the label of a control for the screen reader, also where the label is not visible.
- It resolves an `Icon`, a `Size`, a `Tone` and a `ButtonRole` the way the platform does. The model has no pixels and no colors.
- It owns what the platform owns: the focus, the size and position of a window, the order of the buttons in an alert, the way a shortcut is written.

A field that has the focus keeps what the user typed. When its text differs from the one in a new frame, the shell reports the text again with the new serial number. Otherwise a slow answer would take back the last letters.

## Shell and application

A shell implements the trait `Shell`: show a frame, hide a surface, ask the system for the default browser where only the application can, and end. It reports a `Signal`: it is ready, links arrived, a control was used, a surface is about to open, the user started the application again, the system wants it to end. No call in either direction waits for an answer.

When the system asks the application to end, the shell reports it and keeps running until the application calls `quit`, so that links on their way still open.

## The picker

No platform has a control for the picker, so each shell composes it.

- **macOS.** A borderless `NSPanel` that takes the keyboard without making Viareto the active app, with the material of a popover. Each entry is an `NSButton` in an `NSBox` that marks the focus. The panel reads the keys itself, because macOS gives the focus of the keyboard to buttons only when the user switched that on for the whole system. The digits work by the place of the key too, for keyboards that type them with Shift only. The panel appears below the pointer, or above it where there is no room, so that the second half of a double click hits nothing.

Return and Space choose the entry with the focus. The arrow keys, Tab and Control+Tab move it. Escape closes the window and opens nothing. A key that is held down chooses once. A question that arrives while the picker is open waits until the first one is answered.

## Late events

Every description gets a serial number that no other description of the running program has. `Screen::check` refuses an event with any other number, so a click on a window that has changed, or that was closed and opened again, does nothing. It also refuses an event for a disabled control, for a control behind a dialog, and one that the control cannot send.

## Checks

`audit` finds a control without a key or a label, a key that is used twice, a choice that is not in its list, and other descriptions that a shell could not draw. `samples` has one description per surface with every planned setting and command. `apps/viareto/tests/interface.rs` ties each record of the [feature ledger](parity.md) to its controls in the samples, or gives the reason why it needs none. Extend the samples and that map in the change that adds a feature.

To try a shell without the application behind it, enable the crate's feature `samples`.

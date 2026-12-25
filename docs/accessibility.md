# Accessibility

What each window does with the keyboard alone, with a screen reader, in the contrast settings, with large text, at 200 percent and with reduced motion.

## Rules for a shell

- The picker has the site in its title: "Choose a browser for example.com". NVDA and Orca say the title when the window opens, and not the link above the entries. The title does not have the site when the user hides the link, because others can see a title too.
- An entry of the picker is a button with the name of the browser. Its key is the access key on Windows, the help on macOS and the description on Linux.
- The help below an option, and the problem that takes its place, belong to the control: as its accessibility help on macOS, as its full description on Windows and as the subtitle of its row on Linux. In a row with several buttons the first one has it. The first button of a note has the title and the words of the note, because the note itself cannot have the keyboard.
- The sign of a note has a word: "OK", "Warning" or "Problem". A sign that only marks a note as information has none.
- A button that shows only a sign has a name that says what it belongs to, such as "Clear: Menu".
- Another page of the settings must not take the keyboard away. On macOS the first control of the new page gets it, as when a window opens, unless the user is in the toolbar. On Linux Tab goes from the list of the pages into the page, and the arrow keys go through the pages.
- A window that nobody sees needs a title too when it can have the keyboard, such as the one behind the menu on Windows.
- What happens without a change of the focus has to be said: a further link that waits, and the new place of a line that the user has moved. The application sends the words with `Shell::say`. On macOS they come from the application and not from the window, as the documentation of the system wants it. On Linux every question has a window of its own, because Orca does not know one that was hidden and comes back. NVDA passes over what a program in the background says, so for a picker without the keyboard Windows shows a message of the system, and only while a screen reader runs.
- A control that the user is on stays the same one when a link comes. A screen reader reads a new control again, and VoiceOver on macOS 15 then drops the words about the link.
- A width or a height that has text in it follows the text size of the system: `ui::text_scale` on Windows and `field::scaled` on Linux. A window is never larger than the screen, and scrolls then.
- The mark on the icon in the menu bar or the tray is in its name too: "Viareto, not the default browser". A notice of the system is read by the screen reader itself, and the page General says the same.
- A color is never the only sign. An error has words, a switch has a position, and the entry with the focus has a frame. In a contrast theme only the colors of the theme are used.

## The audit

The real application was tried from 23 to 25 December 2026, with the keys of the system. Nobody used it by hand, and these trials are not part of CI. "Fixed" names the issue of what the audit found. Some of the pictures with large text and more contrast are in `screenshots/accessibility`.

The columns:

- **Keyboard.** Every control was reached with keys, in the order on the screen, and the focus was visible.
- **Reader.** The screen reader said the name, the state and the help of what has the focus.
- **Contrast.** No text, border or state is lost.
- **Large text.** No text is cut, and nothing lies over something else.
- **200 percent.** The same, with a display at that scale.

### macOS

VoiceOver on macOS 15.8.3 and 26.7.3, read from its caption panel. For the contrast, "Increase contrast" and "Differentiate without color" were on, in light and in dark.

| Window | Keyboard | Reader | Contrast | 200 percent |
| --- | --- | --- | --- | --- |
| Menu | Passes | Passes | Passes | Passes |
| Picker | Passes | Passes | Passes | Passes |
| Waiting links in the picker | Passes | Fixed, [#197](https://github.com/stokaro/viareto/issues/197) | Passes | Passes |
| Waiting Links | Passes | Fixed, [#197](https://github.com/stokaro/viareto/issues/197) | Passes | Passes |
| Settings | Passes | Passes | Passes | Passes |
| Rule editor | Passes | Passes | Passes | Passes |
| Script editor | Passes | Passes | Passes | Passes |
| History and log | Passes | Passes | Passes | Passes |
| Welcome window | Passes | The title and the controls, but not the texts between them | Passes | Passes |
| Dialogs | Passes | Not tried | Passes | Passes |

There is no column for large text, because [macOS does not support Dynamic Type](https://developer.apple.com/design/human-interface-guidelines/typography). The text size in System Settings is for the sidebars, the desktop and [the apps in its list](https://support.apple.com/guide/mac-help/change-the-size-of-text-and-icons-mchld786f2cd/mac). Somebody who needs larger text takes a lower resolution or the zoom of the system.

Outside a list, Tab reaches buttons and menus only with "Keyboard navigation" on in System Settings, as in every app.

### Windows

NVDA 2026.3 on Windows Server 2025, read from its log. On Windows 11 ARM the start menu of the machine had the keyboard for a part of the trial, so only the picker, the settings, the menu and the history count there. The contrast themes were the black and the white one, and the text had 225 percent, the largest size, on screens of 1024 by 768 and 1920 by 1080 points.

| Window | Keyboard | Reader | Contrast | Large text | 200 percent |
| --- | --- | --- | --- | --- | --- |
| Menu | Passes | Passes | Passes | Passes | Passes |
| Picker | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Waiting links in the picker | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Waiting Links | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Settings | Passes | Fixed, [#194](https://github.com/stokaro/viareto/issues/194) | Fixed, [#193](https://github.com/stokaro/viareto/issues/193) | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) and [#195](https://github.com/stokaro/viareto/issues/195) | Passes |
| Rule editor | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Script editor | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| History and log | Passes | Passes | Passes | Passes | Passes |
| Welcome window | Passes | The title and the controls, but not the texts between them | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Dialogs | Passes | Not tried | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |

[Axe.Windows](https://github.com/microsoft/axe-windows) looks at every window and dialog but the menu, and finds nothing in them. `cargo xtask gui-capture` runs it with the pictures and fails when it finds something, so the workflow Captures does too. It has findings in the panels for files, which belong to Windows. It also found one that did not go away ([#196](https://github.com/stokaro/viareto/issues/196)).

### Linux

Orca on Debian 13, and 51.2 on Fedora 45, with GNOME under Wayland, read from its log. The contrast is "High Contrast" of GNOME, in light and in dark. The text had 200 percent.

| Window | Keyboard | Reader | Contrast | Large text | 200 percent |
| --- | --- | --- | --- | --- | --- |
| Menu | Passes | Passes | Not tried | Not tried | Not tried |
| Picker | Passes | Fixed, [#190](https://github.com/stokaro/viareto/issues/190) | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Waiting links in the picker | Passes | Fixed, [#190](https://github.com/stokaro/viareto/issues/190) | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Waiting Links | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Settings | Passes | Fixed, [#194](https://github.com/stokaro/viareto/issues/194) | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Rule editor | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Script editor | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| History and log | Passes | Passes | Passes | Passes | Passes |
| Welcome window | Passes | Passes | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |
| Dialogs | Passes | Not tried | Passes | Fixed, [#192](https://github.com/stokaro/viareto/issues/192) | Passes |

The menu is drawn by the panel of the desktop, or by GTK in the title bar of the settings.

### Motion

Viareto has no animations of its own. What moves belongs to the toolkits, such as a dialog that opens or a page that slides in on Linux, and AppKit, WinUI and GTK leave that out when the user has asked the system for less motion. This is what their makers say; it was not measured.

## What is said

| | VoiceOver | NVDA | Orca |
| --- | --- | --- | --- |
| Picker | The question with the site, the link, and each browser on the arrow keys | The question with the site, and each browser with its key on the arrow keys | As NVDA |
| A further link | "2 links are waiting" | As VoiceOver | As VoiceOver |
| [A link that nobody clicked](interface.md#a-link-that-nobody-clicked) | The question with the site, the link and the first browser, while the keyboard stays in the other window | "New notification from Viareto, A link is waiting". Windows+Shift+V and Return lead to the picker | "A link is waiting", then as for the picker |
| Menu | The number of entries, each entry with its key and its state | The name of the program, and the entry with its place | Each entry with its state |
| Settings | The page, and each control with its state and, after a pause, its help | Each control with its state and its help, and the warning about the default browser | As NVDA, without the warning before the user reaches it |
| Rules | A rule with its condition, its destination and its switch, then the buttons | A rule with its place in the list, its switch, then the buttons | As VoiceOver |
| A line that moves | Its name and its new place: "Work, 2 of 3" | As VoiceOver | As VoiceOver |
| Rule editor | Each control with its label and its value | As VoiceOver | As VoiceOver |
| Script editor | The field for the code and the buttons | As VoiceOver | As VoiceOver |
| History and log | A line as one sentence, then the buttons and the search | As VoiceOver, with the place in the list | As VoiceOver |
| Welcome window | The title and the controls, but not the texts between them | As VoiceOver | The texts and the controls |

A further link is said once, and the control with the focus is not read again. When it comes while VoiceOver still reads the window that has just opened, macOS 15 drops the words, and macOS 26 says them afterwards.

The Tab key types a tab in the field for the code. Control+Tab leaves it.

## Not tried

- Narrator, a braille display, and dragging with VoiceOver.
- Orca on X11 with a picker that has no keyboard. The trials were on Wayland: on GNOME, where the picker gets it, and on labwc, where it does not.
- Plasma with a screen reader, large text or a contrast scheme.
- The panels for files and apps, which belong to the system.
- Windows 10, and macOS 27 with VoiceOver.
- A person who uses one of these programs every day.
- Other languages and right-to-left text, which are the work of [#48](https://github.com/stokaro/viareto/issues/48).

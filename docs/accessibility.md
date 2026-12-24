# Accessibility

What a screen reader says in each window, and what the keyboard reaches. The whole audit, with contrast, text sizes and motion, is the work of [#44](https://github.com/stokaro/viareto/issues/44).

## Rules for a shell

- The picker has the site in its title: "Choose a browser for example.com". NVDA and Orca say the title when the window opens, and not the link above the entries. The title does not have the site when the user hides the link, because others can see a title too.
- The help below an option, and the problem that takes its place, belong to the control: as its accessibility help on macOS, as its full description on Windows and as the subtitle of its row on Linux. In a row with several buttons the first one has it.
- Another page of the settings must not take the keyboard away. On macOS the first control of the new page gets it, as when a window opens, unless the user is in the toolbar. On Linux Tab goes from the list of the pages into the page, and the arrow keys go through the pages.
- A window that nobody sees needs a title too when it can have the keyboard, such as the one behind the menu on Windows.

## Heard

The real application was tried on 23 and 24 December 2026, with the keys of the system and not by hand. These trials are not part of CI.

- **VoiceOver** on macOS 15.8.3 and 26.7.3, read from its caption panel.
- **NVDA 2026.3** on Windows Server 2025, read from its log. On Windows 11 ARM the start menu of the machine had the keyboard for a part of the trial, so only the picker, the settings, the menu and the history count there.
- **Orca** on Debian 13 with GNOME under Wayland, read from its log.

| | VoiceOver | NVDA | Orca |
| --- | --- | --- | --- |
| Picker | The question with the site, the link, and each browser on the arrow keys | The question with the site, and each browser on the arrow keys | As NVDA |
| Menu | The number of entries, each entry with its key and its state | The name of the program, and the entry with its place | Each entry with its state |
| Settings | The page, and each control with its state and, after a pause, its help | Each control with its state and its help, and the warning about the default browser | As NVDA, without the warning before the user reaches it |
| Rules | A rule with its condition, its destination and its switch, then the buttons | A rule with its place in the list, its switch, then the buttons | As VoiceOver |
| Rule editor | Each control with its label and its value | As VoiceOver | As VoiceOver |
| Script editor | The field for the code and the buttons | As VoiceOver | As VoiceOver |
| History and log | A line as one sentence, then the buttons and the search | As VoiceOver, with the place in the list | As VoiceOver |
| Welcome window | The title and the controls, but not the texts between them | As VoiceOver | The texts and the controls |

The Tab key types a tab in the field for the code. Control+Tab leaves it.

## Not tried

Narrator, a braille display, Plasma, the panels for files and apps, dragging with VoiceOver, and a person who uses one of these programs every day.

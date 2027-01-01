# The interface model

`crates/ui-model` describes what Viareto shows. This page is the contract between the application, which fills the descriptions, and a shell, which draws them. The types and their fields are documented in the crate.

Every shipping shell draws all surfaces. The samples use example text. The application gets the words of the interface from the [message files](translation.md). It supplies the search field and the other words that find each setting, the name a screen reader gives a sign beside a note, and the label for a press on a whole notice. Where the shell formats dates itself, the application supplies the names for today and yesterday.

With both Linux shells installed, the [launcher](development.md#trying-the-plasma-windows) prefers Kirigami on KDE Plasma 6 and GTK elsewhere. Set `VIARETO_SHELL=gtk` or `VIARETO_SHELL=plasma` in the environment of the process that starts Viareto to change the preference. An installation with one working shell uses that shell. A running instance keeps its windows and handles new links until you quit it.

The [Plasma build](development.md#trying-the-plasma-windows) draws Welcome, all ten pages of Settings, both editors, the picker, the form for opening each waiting link, History, the log and the tray menu. It opens Kirigami windows with Qt Quick Controls in the KDE desktop style. A search result opens the page and focuses the matching row. A redraw on that page keeps the field, its selection and the scroll position. If the user typed ahead of an answer from the application, the window sends that text again on the current frame.

In the Plasma build an update leaves the keyboard in the current window. Asking for an existing frame brings the window forward. A [Wayland activation token](reference/platforms.md#window-requests-on-plasma) goes only to that request. A quiet picker does not use it to take focus. The normal size of each form and table survives closing the window and restarting the program. Maximizing it leaves that size intact. At fractional scale on X11 a one-pixel difference on either axis counts as rounding. Menus and pickers still fit their contents. Qt Quick 6.8 and later can announce status changes to a screen reader.

A list can have controls in its rows. The handle moves an item by dragging. The buttons below the list move one item at a time. Shift selects a range and Control adds or removes an item. The menu button and a secondary click open the same commands. A time uses a spin box with the desktop's short time format. The shortcut field uses KDE's recorder. It reads a physical key only while that window has the keyboard and the record button is down.

Plasma draws the tray icon and its menu from a StatusNotifierItem. A shortcut opens the same commands in a Qt menu. When the icon is hidden or the session has no panel, the sidebar of Settings also offers that menu. A message from the tray opens in a separate dialog because it has no window to cover. A choice, Escape or another press of the shortcut dismisses the menu. Holding Alt in the shortcut menu shows the alternate browser commands. For a command from the panel, Qt can ask X11 which modifiers are down.

Plasma has no control for asking which browser should open a link. The picker uses Breeze item delegates in a row or a list. On X11 the Qt shell places the picker in the available part of the screen with the pointer. A secondary click can open the browser menu even while the second primary click of a double click would be ignored. On Wayland, [LayerShellQt](decisions/layer-shell.md#the-plasma-build) opens the window on the output with the pointer. The marked choice goes under the pointer. A quiet question opens beside it. Without a position the picker stays centered. Without the protocol or its Qt module the shell uses a frameless Qt tool window. A check box can make the choice apply to the site. Waiting links have check boxes of their own. The field for editing a link keeps the caret when a reply arrives late. Return waits for the entries that match the text on the screen. A quiet question leaves the keyboard alone until the user clicks or the application wakes it. Escape closes the QR popover first. The popover uses room below the controls in the same window, so the compositor need not grant another window a grab.

History and the log use a Qt Quick table with resizable columns. A group heading does not count as a record. Shift selects a range across groups. Control adds or removes a record. Typing in the table starts a search. A secondary click in History selects the record and opens its menu. Changing or removing that record closes the menu. The log follows new records at the bottom. When the reader scrolls away, the window remembers the first visible record by key even if older records expire.

Alerts and sheets stay over the window that asked for them. Files and folders use the Qt Quick dialogs. Choosing an application for a rule needs a desktop entry. The shell uses a searchable list of the installed applications, as in the GTK shell. It accepts no command to run. The tests send every answer through the original screen. Both [Linux packages](decisions/linux-packages.md) use the same service for links, notifications and regional dates. They also share the listener for system-wide shortcuts on X11.

A shell reports what the system did. It sends a reason such as `Taken::NoKey` or `ShellProblem::NoticesByPolicy` for the application to explain. A message supplied by the operating system passes through in its own words.

## Surfaces

| Surface | Described by |
| --- | --- |
| Tray menu | `Tray`: the icon, its label and menu entries |
| Browser picker | `Picker`: entries, the link or the list of the waiting links, actions and what the held keys do |
| Settings, rule editor, script editor, waiting links, welcome | `Form`: pages, sections and rows with a control |
| History, log | `Table`: columns, groups of records, and rows with search and filters above them |

A dialog stands in front of a window: an alert, a sheet with rows, or the panel for a file.

## What the application does

1. It keeps a `Screen` for each open surface and gives its `Frame` to the shell.
2. It passes every `Event` through `Screen::check` and applies only those that pass.
3. After a change it describes the surface again and calls `Screen::update`. When that returns a frame, the shell draws it.

Every text is in the user's language and ready to show, including texts that a control needs between two states, such as what a shortcut field says while it waits for keys. An option that the platform does not have is left out of the description.

## What a shell does

- It draws what the frame says and nothing else. It does not decide what a control does, and it adds no text.
- The desktop entry point sets `Frame::is_rtl` from the selected language. A shell uses the [reading direction](reference/platforms.md#reading-direction) for layout, including the side on which a label precedes its control. A key, link, application name or user value stays in its original order.
- It keeps the controls whose keys stay the same, so that the focus, the scroll position and the cursor survive an update.
- It reports each action with the key of the control and the serial number of the frame the user saw.
- It uses the label of a control for the screen reader, also where the label is not visible.
- It resolves an `Icon`, a `Size`, a `Tone` and a `ButtonRole` the way the platform does. The model has no pixels and no colors. Both Linux shells use the icon theme of the desktop. GTK also looks in Adwaita.
- It owns what the platform owns: the focus, the size and position of a window, the order of the buttons in an alert, the way a shortcut is written.

The application can show the frame again that the shell has already. The shell then puts every control back to what the frame says, because the application did not take a change, and brings the window to the front.

A field that has the focus keeps what the user typed. When its text differs from the one in a new frame, the shell reports the text again with the new serial number. Otherwise a slow answer would take back the last letters.

## Shell and application

A shell implements the trait `Shell`: show a frame, hide a surface, get a picker ready without showing it, take the sizes that the windows had last, ask the system for the default browser where only the application can, give the links to another browser in the same way, ask whether the system shows notices, show a notice or take it away, listen for shortcuts, open the menu, take no more links, and end. It reports a `Signal`: it is ready, links arrived, a control was used, a surface is about to open, the user started the application again, a window has another size, the desktop has a place for the icon or not, the user answered the question about the default browser, the system shows notices or says why not, the user pressed a notice, a shortcut was pressed or could not be taken, an app came to the front (only on macOS, where the system tells it to programs with a toolkit), the system wants it to end. No call in either direction waits for an answer. On Linux a signal can come with a token, which the application passes back before the frame that has to come [to the front](architecture.md#the-right-to-come-to-the-front).

When the system asks the application to end, the shell reports it and keeps running until the application calls `quit`, so that links on their way still open.

## The picker

No platform has a control for the picker, so each shell composes it.

- **macOS.** A borderless `NSPanel` takes the keyboard without making Viareto the active app. The corners follow a regular window. The panel uses one sheet of system glass on macOS 26 and later and the system HUD material on earlier versions. AppKit controls the translucency. Each entry is an `NSButton` without a border, with the icon and the texts on it, in an `NSBox` that gives the marked one the color of a chosen line in a menu. The panel reads the keys itself, because macOS gives the focus of the keyboard to buttons only when the user switched that on for the whole system. The digits work by the place of the key too, for keyboards that type them with Shift only. The menu can appear before AppKit builds the picker. Once Viareto knows the browsers, it prepares the panel out of sight. If a link starts Viareto, AppKit builds the panel while Viareto looks for browsers. The next question reuses matching buttons in the row, refreshes the site commands and opens a scrolling list at the top.
- **Linux, Plasma.** A frameless Qt Quick window with a `GridView` of Breeze delegates. It has a single column in list mode. Qt places the window on X11. On Wayland the shell asks LayerShellQt for the output and position as described above.
- **Linux, GTK.** An `AdwWindow` without a header bar, with a flat `GtkButton` for each entry. The marked one has the accent color of the desktop. The digits work by the place of the key there too. Under X11 the window appears at the pointer, stays above the other windows and is not in the task bar; GTK 4 can do none of that, so the shell asks the X server itself. On Wayland it is a surface of [layer-shell](decisions/layer-shell.md) with the same place and the same behavior, also above a window that fills the screen. Sway and COSMIC do not tell where the pointer is until it moves, and there the picker opens in the middle of the screen. The shell draws the round corners and the shadow itself, with the colors of the theme. When the screen with the picker is unplugged, the picker appears on another one. GNOME has no layer-shell. There the picker is a normal window: the compositor puts it in the middle of the screen, gives it the keyboard and shows it in the task switcher. GNOME lets a browser come to the front only while the window that the user clicked in has the keyboard. So the picker stays there after a choice, invisible, until the browser has the keyboard or 1.5 seconds have passed. [The page about the platforms](reference/platforms.md#picker-placement-on-wayland) has the behavior of each compositor. There is no button to share, because Linux has no share menu.
- **Windows.** A window without a title bar, with the material of a flyout and a subtle `Button` for each entry. The marked one has the look of the default button of a dialog. It stays above the other windows and is not in the task bar or in Alt+Tab, and opens at the pointer. The shell makes it at the start and only hides it after an answer, so that a question is there at once. The digits work by the place of the key there too, and on the number pad, and a letter of a non-Latin layout also by the Latin letter of its key. The button to share opens the dialog of Windows, and the question stays until the user answers it.

Below the entries stand the link, the buttons for it, and the check box for [a rule](#a-rule-from-a-choice). The buttons to [change the link](#changing-the-link) and to show it [as a code](#the-link-as-a-code) are before it, those to copy and to share it after it. Copying by button or shortcut leaves the picker open with the same links and any edit in place. The link has no `https://` there, and its tooltip has all of it. A link that is not encrypted has a line of its own with a sign and the words "Not encrypted". A page on this computer and a link that is no web page are marked in the same way. While a key such as Shift is held, this line says what the key does. On macOS, the icons in a row stay evenly spaced and centered when a new link changes the window width or the waiting links below need more room. An entry in the row has its keys above the icon and its name below. A name leaves out the maker, such as "Chrome" for "Google Chrome", and a screen reader says the whole one. Only a name that may not fit has a tooltip.

Return and Space use the current keyboard choice. The arrow keys, Tab and Control+Tab move the mark. Escape closes the window and opens nothing. A key that is held down chooses once. On macOS, Escape and the system cancel command do the same thing. When a link brings up the Mac picker, Viareto hides Settings even if the keyboard stays in another app. Reopening Viareto while the picker is on screen keeps the question in front. The Settings command still restores the same page. A sheet in progress stays open. If another window takes the keyboard, the panel steps aside. Even a single unanswered link stays in the menu under “Show 1 Waiting Link…”. The panel leaves the keyboard alone when a [background link](#a-link-that-nobody-clicked) arrives. An incoming [Share sheet](share-menu.md) can return the keyboard to its own app as it closes. Only in that case, with no click and the sender still in front, the panel tries once to regain the keyboard within two seconds of the share.

On macOS, the picker leaves eight points around its contents and four between sections. In a row, adjacent buttons meet at the edge of their click areas. A medium icon keeps its 64 points, and the name below it still has 74 points of space. The buttons for the link keep their system size.

The browsers and the list of waiting links determine the width of the Mac picker. A longer address or site name leaves the buttons in place. The picker shortens the middle of the address on screen. Hover over it to see the full address. Editing, copying, sharing and opening use the full link.

### Where it opens

On macOS, a fresh picker starts with no highlighted browser. The pointer sits in the empty margin at the rounded corner, six points inside each edge. The panel extends right and down if there is room. At a display edge it flips horizontally or vertically and stays in the usable area. A click at rest chooses nothing, even when a large panel fills the available space.

Pointing at a browser, navigating with the keyboard or typing a search highlights a choice. Moving out of the panel clears the highlight. Returning to the same entry restores it. A refresh alone leaves an unmarked panel unmarked. Return still opens the default choice before the first movement and the last keyboard choice after the pointer leaves.

The Mac panel fades in over 70 ms and out over 120 ms. It responds as soon as it appears and releases the keyboard and mouse as soon as it starts closing. An update keeps the panel in place without repeating the effect. A new question cancels the previous fade. If the main loop is busy, the panel skips missed frames. Reduce Motion skips both effects.

On Windows, X11 and Wayland with layer-shell, the marked entry opens under the pointer. Where the system does not report the pointer position, the window opens in the middle of the screen.

- **The second click of a double click** on a link chooses nothing. The time and the distance are the ones of the system. macOS tells only the time, and the distance there is four points.
- **The mark follows the pointer** once the user has moved it. The field and the check boxes keep the keyboard.
- **An open window** keeps its upper edge and its middle when its content changes, so no entry moves away from under the pointer.
- **A background link** uses the same corner on Mac and leaves the keyboard alone. On Windows and Linux the picker opens below, above or to the side of the pointer where space permits.

### A row or a list

The page Picker of the settings has the two layouts. The row is for a few browsers. The list has a line for each entry, with the icon, the name, the browser of a profile and the keys. It shows all entries as long as the screen has the room, which is more than fifteen on a common one, and scrolls beyond that. The three sizes of the icons count for both.

No platform has a list whose lines have a click, a key and a menu of their own and whose choice ends the question. So the list is made of the same buttons as the row, below each other in the scroll view of the platform.

### Finding a browser

Typing leaves only the entries whose name has the typed words: the browser, the profile, or both. The first find is marked and Return opens it. The digits count the entries that are left. The line below says "2 of 18 found", and a screen reader says that and what Return opens. The window keeps its size.

The picker uses `NSSearchField` on macOS, `AutoSuggestBox` on Windows, `GtkSearchEntry` with GTK and `Kirigami.SearchField` on Plasma. In the list it is always there. In the row it comes with the first letter, and goes when it is empty. Any key that types something goes into it from anywhere in the window. These keys mean something else:

| Key | While nothing is typed | With a text, or in the field |
| --- | --- | --- |
| A letter that the user gave to a browser | opens that browser | is a part of the text |
| A digit | opens the entry with that digit | the same |
| Space | opens the marked entry, or turns the check box | is a part of the text in the field |
| Left, Right | move the mark | move the mark in the row, and the cursor in the list |
| Escape | closes the window | empties the field |
| Control+F, or Command+F on macOS | goes into the field | the same |

So a letter of the user keeps its meaning, and somebody who wants to type a word with that letter first goes into the field, or begins with another letter. On a keyboard whose digit keys type letters without Shift, such as the Czech one, these keys choose only while nothing is typed.

Return during a search waits for the results and opens the first match. On macOS, clearing the search with Escape also cancels a pending Return.

### Changing the link

The pencil, or Control+L (Command+L on macOS), puts the link into an `NSTextField`, a `TextBox`, a `GtkEntry` or a Qt Quick `TextField`. The field gets the keyboard with the cursor behind the text. It is there for a single link.

- **Typing** changes the link. A digit, a letter of a browser and the space are a part of it, and nothing is filtered or chosen. Left and Right move the cursor.
- **On Mac**, the checkmark applies the edited address and the X cancels the edit. Both leave the picker open. If the address is invalid, only Cancel works. A second edit starts from the last address you applied. Cancel returns to that address. The edit belongs to this pending link in the running app. A new click on the original link keeps its original address, and the restart file keeps only the original.
- **Return** opens the changed link in the marked browser. Clicking a browser opens it there. No rule or script runs again. The history and the log also record the original address.
- **Escape** cancels the edit. A second Escape closes the picker. On Windows and Linux the pencil also cancels the edit.
- **A text that is no link** opens nowhere. The line below says why, a screen reader hears it, and the browsers are switched off until the text is a link again.
- **Copying, sharing and the code** take the changed link. Control+C in the field copies the selected text.
- **A link that arrives meanwhile** does not take the field away. It waits, the picker says so, and it is the next question.

"Always use my choice" stays with the site of the link that arrived, because the rule is for the next link of that kind.

### The link as a code

The button with the squares, or Control+Shift+C (Command+Shift+C on macOS), shows the link as a QR code for the camera of a phone, in an `NSPopover`, a `Flyout`, a `GtkPopover` or a Qt Quick `Popup`. Escape or a click elsewhere closes it, and the question stays. Viareto draws the code itself, and the link goes to no service. A screen reader reads the link. The code is black on white in a dark window too, because cameras expect that. It has the address in its ASCII form, so a phone reads the same page from it. A link with more than 1200 characters has too many squares for a small picture, and the button is switched off.

### A rule from a choice

"Always use my choice for example.com" makes a rule of the next choice. It says what a rule does with the site already, such as "A rule opens it in Firefox". Shift with a choice and the context menu of an entry do the same. [The page about the rules](rules.md#rules-made-from-a-choice) has what the rule is. Links to several sites have no such check box.

### The last choice

With "Mark the last choice for a site" on the page Picker, the picker marks the entry that the user chose last time for the site, and says so when that is not the usual one. It never opens by itself. The option is off by default, and then nothing is written down. A choice of a private window is never written down. The choices go when the option is turned off and when the history is cleared.

### Several links

Links can arrive while nobody is there, or while the picker already asks about another one. They stand in one list below the browsers, each with a check mark, the app that it came from and the time. A link that came several times stands there once and says so. A browser opens all checked links in one step, and the picker then asks about the rest. The line below the browsers says how many links a choice opens.

- **Keys.** Down goes from the browsers into the list. Tab goes to the list, then to the buttons below it, then back to the browsers. In the list Space sets or clears a check mark, and Control+A (Command+A on macOS) sets all of them. Return and the digits choose a browser from anywhere, and the browser that Return stands for is marked.
- **A new link** joins the list at its end, checked. The upper edge of the window stays, so no browser moves away from under the pointer. The window comes to the front again only when [the user has clicked that link](#a-link-that-nobody-clicked). A link that arrives in the moment of a choice was not on the screen yet, so it is not part of the choice and stays.
- **Escape** closes the window and loses none of several links. The menu then has "Show 3 Waiting Links…", and the icon shows while links wait, also when it is hidden otherwise. A single link is given up, as always.
- **"Discard 2 Links"** gives the checked links up. Its keys are Command+Backspace on macOS and Ctrl+Delete elsewhere. The history does not have these links.
- **"Choose for Each…"** opens a larger window for links that belong in different places. Each link has a browser, "Later" or "Discard" there, one choice sets all of them, and one button sends everything. What stays on "Later" is in the menu.

At most seven lines are in view, and fewer on a small screen, so the browsers and the buttons stay in reach. The rest scrolls. When Viareto ends, the links that still wait are [written down](settings.md#the-waiting-links), and it asks about them at the next start.

Each shell puts the list of links beside the browsers using its own controls. macOS has check boxes in an `NSScrollView`, Windows has `CheckBox` in a `ScrollViewer`, GTK has `GtkCheckButton` in a `GtkScrolledWindow` and Plasma has Qt Quick `CheckBox` in a `ScrollView`. A screen reader hears the number of links, and for each line the link, the app and the time.

### A link that nobody clicked

A script, an agent or an app that wakes up can open a link while the user is typing. A digit in their text must not choose a browser. The picker opens above the other windows and leaves the keyboard where it is. At first it marks no browser and says “Click here to use the keys”.

On macOS, a link on its own stays centered above the buttons. Moving the pointer over a browser or profile highlights it even while another app has the keyboard. In that case the highlight disappears when the pointer leaves the entry. The choice for Return stays the same. The link buttons and the buttons below waiting links also respond to the pointer with or without the keyboard. Moving the pointer alone never runs a button’s action.

- A click on a browser opens the link at once.
- A click beside the browsers gives the picker the keyboard. So do "Show 1 Waiting Link…" in the menu and a further link that the user has clicked. On a desktop without a place for the icon, starting Viareto once more does the same.
- On GNOME under Wayland a window cannot refuse the keyboard, and a new window gets it. The picker therefore takes no key there until nobody has typed for one second, or until a click. What the user types in that time chooses nothing, but it does not reach their own window either.
- On Windows a screen reader says nothing about a window in the background. While one runs, Viareto also shows a message of the system, "A link is waiting". Pressing it gives the picker the keyboard, and it goes away with the question.

No system says whether somebody clicked. Viareto takes these links for clicked ones:

| The link comes from | macOS | Windows | Linux |
| --- | --- | --- | --- |
| The app in front, or a helper that it started | yes | yes | with a token of the desktop, or where X11 or KWin names the window in front |
| A command in the terminal in front | when nobody has typed there since the command began | in the first three seconds of the command | in the first three seconds of the command |
| A part of the system that hides the app, such as a portal | | yes | with a token of the desktop |
| `viareto-cli open` | when a person sees its output | the same | the same |
| Anything else: a program in the background, an agent, a command that an agent runs | no | no | no |

Where this is wrong for a link that the user did click, they need one more click. [The page about the platforms](reference/platforms.md#who-waits-for-a-link) has what the systems say, and what was tried.

## The welcome window

It opens on the first start, once the system has been looked at, and later from the page Advanced of the settings. It says what Viareto does, leads to the default browser, and has the primary browser and the start at login. The browser that was the default one until then becomes the primary one. When another router was the default, nothing is chosen, and the first browser of the list stands in.

When Finicky, Browsers or Browser Picker is set up on the computer, a row offers [its rules](import.md). Viareto has looked only whether its file is there. The button reads the file and opens the settings with the rules in a sheet, where the user adds them or not. The page Rules has the same row.

"Make Default…" means something different on each system, and the row says which: macOS asks the user, Windows opens a page of its settings, and a Linux desktop changes it at once or needs a command, which the row then shows. While the settings or the welcome window say that Viareto is not the default browser, the application looks again every two seconds, so a change that the user makes elsewhere shows by itself.

## When another app takes the links

Another browser can become the default one, by a click of the user in its own question or with an update. Viareto then gets no links any more, and nothing on the screen says so. It notices the change a few seconds later while it runs, and otherwise at its next start.

```mermaid
flowchart LR
    C[the system<br/>reports a change] --> L{who gets http<br/>and https?}
    L -->|Viareto, as before| N[nothing]
    L -->|another app now| O[one notice,<br/>and the mark on the icon]
    O -->|Make Default…| A[the same way as<br/>in the settings]
    O -->|Do Not Warn Me| Q[the setting is off,<br/>no mark]
    L -->|Viareto again| W[the notice and<br/>the mark go]
```

- **One notice for a loss.** It names the browser that has the links now, or both when http and https go to different ones. It has the buttons "Make Default…" and "Do Not Warn Me", and a press on the notice itself opens the settings. Another change while Viareto is not the default browser brings no other notice.
- **The mark.** After that a dot on the icon in the menu bar or the tray is all that is left, and the name of the icon says it in words. A hidden icon comes back for that time. The dot on the sign of Viareto has the color of the sign, because a menu bar or a panel gives a sign one color. On the icon of a browser it is orange.
- **No change by itself.** Viareto never takes the links back without the user. "Warn when another app becomes the default browser" on the page General turns the notice and the mark off.
- **What the system allows.** The notices are those of the platform: the Notification Center, a toast of Windows, and the service for `org.freedesktop.Notifications` on Linux. macOS asks the user once, right after Viareto has become the default browser. When the system does not show the notices, the row of the setting says so. "Do not disturb" and a focus are no such case: the system keeps the notice in its list.

"Give the Links Back…" on the page Advanced is for the time before Viareto is removed. The browser from before gets each scheme back, and the primary browser when that one is gone. Linux changes it at once, macOS asks the user, and on Windows the dialog names the browser and says that Windows asks at the next link. The start at login goes off too.

## Where a link went

A rule that opens a link without asking is not seen while it is right, and hard to find when it is wrong. A notice says where the link went and why, and has the way to change it.

```mermaid
flowchart LR
    R[a link has opened,<br/>or could not] --> M[the last five<br/>in the menu]
    R --> W{wanted by the level<br/>and by the rule?}
    W -->|yes| G[one second,<br/>for links that<br/>come together]
    G --> N[a notice]
    N -->|Open Elsewhere…| P[the picker with<br/>the same link]
    N -->|Edit Rule…| E[the editor]
    M --> P
    M --> E
```

- **When it comes.** "Say where a link went" on the page General has four levels. The default is "When something failed": a destination could not be used and the link opened somewhere else, a profile was gone, or the link did not open at all. The next level adds the links that a rule or the page Apps opened, and the last one every link, also those from the picker. GNOME and Microsoft ask apps not to send notices for things that went as expected, so the default is not a notice for every rule. A rule can be left out in its editor.
- **Links that did not open.** A rule can [keep its links closed or copy them](rules.md#links-that-do-not-open). Such a link has a notice at every level but "Never", because otherwise it would look lost. The notice has the same two commands.
- **What it says.** The title names the browser or the app. The text has the host of the link, the rule, and what failed. Other people may see a notice, so the whole address is a choice of the user. A link that opened in a private window is "A link", with every setting.
- **Several links.** The notice comes one second after the first link and has every link of that time. A link that comes within three seconds after the last one belongs to it too, and a new notice then counts them all. When some of the links failed, the same notice says how many, and what failed. Two notices at once would not do: macOS shows only the last one, and Windows can show the second one 20 seconds late. A notice about a failure stays in the list of the system when later links open well.
- **Open Elsewhere…** shows the picker with the same links. They stay open where they are, and both the notice and the picker say so. Escape changes nothing, so such a link does not go to the waiting links and is not written to the disk. A link that has not opened anywhere waits like any other.
- **Edit Rule…** opens the rule. For links of different rules it is "Show Rules…", and for a link of a service "App Settings…". A link that no rule sent has only the first button.
- **The notice itself.** A press on it opens an alert with the same text and the same commands. The three systems show buttons in a notice, but macOS and GNOME only when the pointer is on it. On a Linux desktop whose service has no buttons nothing can be pressed, and the menu has the commands.
- **The menu** has the last five links under "Recent Links", each with its reason and both commands. It has them at every level, so it also helps where notices are off or silenced. The links are only in memory, whatever the history does, and a link from a private window is not among them.
- **No delay.** The browser has started before the application thinks about a notice. The service that shows it may be slow or missing, and no link waits for it.

The permission for notices is the same as for the default browser. macOS asks once: when Viareto becomes the default browser, when the user chooses a level, or with the first notice. When the system does not show them, the row of the setting says why.

## The menu

On Mac, click outside the menu, click the status icon again or press Escape to close it without choosing a command. Clicking back in the window you were using also closes the menu, even if that app kept focus. Viareto leaves the click with that app and sends no keystroke.

Viareto keeps the items in place while the menu is open. If the browser list changes, the next opening shows the latest list. A click still works during a refresh if its command remains enabled and unchanged. Switching to another app or opening the picker ends menu tracking.

On macOS 27 and later, Viareto asks AppKit to keep destination icons visible, including the alternate commands shown with Option. The menu has the icon of a place next to its name, and the icon of a profile has the picture or the initials of that profile, the same as in the picker. A container of Firefox has its first letter on the color of its tabs. The letter is black or white, whichever can be read on it. Several profiles of one browser would look the same otherwise. While the primary browser is [one of several](rules.md#one-of-several-browsers), an entry of its own at the top has the check mark, such as "Running Browser". Choosing a browser in the menu puts it in the place of the list. A switch in the settings takes the badges of the profiles away in both places. On macOS these icons are 24 points wide instead of the usual 16, because a badge on a smaller one cannot be read.

- **Linux.** The panel of the desktop draws the icon and the menu, over the D-Bus interfaces `StatusNotifierItem` and `com.canonical.dbusmenu`. The shell sends names from the icon theme, and a picture only where a profile needs a badge. The sign of Viareto is a symbolic icon, so the panel gives it its color. The protocol has no title for a part of a menu, so a title is an entry that cannot be chosen, and none for an entry with a second meaning while a key is held. Under Wayland no program learns which keys are held while its menu in the panel is open. So the entries have no second meaning there, and a submenu starts a browser. The entries show no shortcuts, because the protocol only passes them on for display and a press does nothing where it was tried. A [shortcut](#the-shortcuts) opens the menu as well, but no program can open it in the panel. Both shells show the same commands and handle their shortcuts. On X11 the menu opens at the pointer. On Wayland the compositor places it.
- **Linux, Plasma.** A Qt Quick `Menu` opens inside a frameless tool window. The window leaves room for a submenu. On X11 the [window mask](reference/platforms.md#plasma-on-x11) follows the visible menus, even without a compositor. A submenu opens to the left when space on the right is short. With the icon hidden, Settings has a menu button in its drawer.
- **Linux, GTK.** The shell shows a `GtkPopoverMenu`. GTK has no menu without a window, and this one belongs to a window of one point that nobody sees. Under X11 the menu is at the pointer. On Wayland the compositor chooses the place, which was the middle of the screen in GNOME and KWin. The menu closes there when its window loses the keyboard. In GNOME a click on the empty desktop does not take the keyboard away, so the menu stays until Escape, the same shortcut or a click in another window. GNOME has no tray without an extension. The settings have the same menu there, behind the usual button in the title bar, and also while the user hides the icon. That one has no icons, as the menus of GNOME apps have none. Without a tray the page General says so in place of the settings for the icon. The messages are an `AdwAlertDialog` in a window of its own, because a menu has no window to put them over.
- **Windows.** The icon is in the notification area. A click, a right click, and Space or Return on the icon open the menu. The sign of Viareto has the color that the task bar needs, light or dark, and is drawn again when that changes. The menu is a `MenuFlyout` of WinUI, because a menu of Win32 has neither the look of Windows 11 nor these icons. It opens at the icon, and without one at the pointer. Such a menu needs a window, so the shell has one that nobody sees. The shortcuts next to the entries work while the menu is open, and an entry with a second meaning changes its name while the key is held. The messages are task dialogs.

With [modes](modes.md) the menu has two more submenus: "For a While", and one that names the mode in force, such as "Mode: Work". A browser for a while stands there as a line of its own with the minutes that are left.

## The hidden icon

The user can hide the icon in the menu bar or the tray. Starting Viareto again then opens the settings, on every platform, and does not show the icon for a few seconds as the reference does: a window is easier to notice than an icon that goes away, and it has the switch that brings the icon back. A second copy of Viareto in another folder does the same: the settings of the copy that runs open, and the second one ends. When something goes wrong, the icon shows until the user has read the message.

## The settings window

The window has the pages General, Browsers, Picker, Links, Apps, Rules, Modes, Shortcuts, Diagnostics and Advanced. A change applies at once; there is no button to save. The application remembers the page that was open last, and the size of each window where the system does not: a shell reports it when the window closes or another one comes to the front, and gets it back at the next start. A row is there only when the ledger says that the platform can have the feature, and a setting without a row fails a test in `options.rs` unless it is listed there with the issue that adds it.

**Language** in General lists **System Default**, **English** and **Русский**. The language names stay in their own languages so that someone who chose the wrong one can get back. The setting changes the menu and the open settings window as soon as the file is saved. The syntax of a rule, the names a user gave it and text already recorded in the log stay as they were.

On Windows and Linux the window has a search, as the settings of these systems have one. It finds a row by the words of its label, of its section and of its page, and by other words that the description has for it. The text of the search stays in the shell: the application hears of nothing until the user chooses a row, which counts as the choice of its page. The shell then scrolls to the row and gives it the keyboard. A window with a toolbar of panes has no search on macOS, so there is none.

The primary and the alternative browser, and "Open in" in the editor for rules, end with "The running browser", "The browser used last" and "Ask with a short list". Rows for the browsers of this choice come below it: the list, in which they are moved and removed, "Add a browser", and "Otherwise". A change from one of these kinds to another keeps the list, and the browser from before becomes "Otherwise". A short list begins with the shown browsers.

"Launch Arguments…" below the list opens a dialog with the [arguments](rules.md#app-windows-and-launch-arguments) that the selected browser gets whenever Viareto starts it. The menu of the line has it too, and the line shows them. It is off for a browser that takes none.

A letter that is taken stays in its field with the reason below it, and the settings keep the old one. A browser that is not installed any more leaves the list and stays in the settings, so that its place and letter are there when it comes back. Below the list, each reason for missing profiles appears once with the affected browser names. On macOS 27, choose “Files & Folders…”, click ⓘ next to Viareto and allow the browsers whose profiles you want. Firefox and Firefox Developer Edition share one switch. Return to the Viareto window to refresh the list. You can still open links in these browsers without profile access. If the switches turn off again after replacing a development build, see [browser access after a Mac build change](development.md#browser-access-after-a-mac-build-change).

- **macOS.** An `NSWindow` with a toolbar of panes, as the settings of the system's own apps have it. The rows are an `NSGridView`. A setting that is on or off is a check box and not a switch: Apple's guidelines ask for check boxes in a window with a grid of labels, and for a switch only to turn on a group of settings. A list is an `NSTableView`. A dialog with rows is a sheet, and a question is an `NSAlert` in which Return never deletes anything.
- **Linux, Plasma.** A `Kirigami.ApplicationWindow` with a drawer for the pages and search results. The drawer follows the reading direction. The editor uses a Qt Quick `DialogButtonBox`. A form can show a question above its current page.
- **Linux, GTK.** An `AdwApplicationWindow` with a sidebar for the pages, an `AdwNavigationSplitView`, as the settings of GNOME have it. A button above the pages opens the search, and so do Control+F and a text that is typed beside the list; what it finds takes the place of the pages. In a narrow window the sidebar and the page take turns, and the buttons of a row stand below each other. The rows are those of `AdwPreferencesGroup`, with switches, and everything about a row stands below its label. The window of an editor has "Cancel" and the main button in its header bar in place of the buttons of the window; Escape stands for "Cancel". The welcome window keeps its close button and has its own button below the rows. A dialog with rows is an `AdwDialog`, and a question is an `AdwAlertDialog` in which Return never deletes anything.
- **Windows.** A WinUI window with a `NavigationView` for the pages, as the settings of Windows 11 have it. The search is an `AutoSuggestBox` above the pages, which Control+F reaches. In a narrow window the pages open over the rows, with a button in the title bar. WinUI has no control for a row, so a row is a card of the kind that the settings of Windows have, composed of the brushes and text styles of WinUI: the label and everything about the row at the left, the control at the right, and a field for several lines below. An editor has its buttons in a bar at the end of the window, the main one first and "Cancel" last. Escape stands for "Cancel", and Return in a field with one line for the main button. A question and a dialog with rows are a `ContentDialog`. Its main button is "Cancel" when another one deletes something. A `ContentDialog` has room for three buttons, and more of them stand above these. A note is an `InfoBar`. One where nothing is wrong has the color of a card, because a page of green bars would hide the one with a problem.

A list that comes after other rows has its label above it, and what explains it or is wrong with it. The title of the section or of the page speaks for a list that comes first, except in a group on Linux without a title. A label that says the same as the title is left out.

Plasma uses a Qt Quick `ListView` with an `ItemDelegate` for each editable line. GTK uses a `GtkListBox` in a group of its own because libadwaita has no list inside a group. Each line has a handle to drag it and a button for its menu, which a right click opens too. A line that can only be removed has a button for that instead. On Windows it is a `ListView` in a card with the same buttons, and a line is dragged at any place. A line with a text field has the reason for a wrong value below the whole line on both systems, because the field needs the room beside its label. libadwaita has no row for that, so the shell puts the row's own content and a label under each other.

Drag a row, use Option with an arrow key (Alt on Linux and Windows), or choose Move Up or Move Down from its context menu. On Mac, each browser, profile and private window has its own up and down buttons next to its letter field. The fields and buttons stay aligned even when a row shows launch arguments below the name. A click moves that row and selects it for the next keyboard move. The list stays in place until the moved row crosses an edge, then scrolls just far enough to show it. Other editable lists on Mac keep a pair of buttons below the list for the selected row. The first row cannot move up and the last cannot move down. Dropping on another row takes its place. Dropping between rows inserts at that gap. Space switches a line on or off, and Delete removes it where lines can be removed. In Plasma click a line to give it the keyboard after using its menu. Alt with an arrow moves the line. Space toggles its first enabled control if that control is a switch. Editors inside the line keep their own keys.

Viareto has no place in the Dock and so no visible menu bar on macOS. It has a main menu all the same, because the shortcuts of a window come from there: without it, Command+V would not paste. The menu is never on the screen.

A long page of the settings scrolls, and so does an editor that is taller than the screen. The buttons at the bottom do not, so they are always in reach. A shell keeps the place when rows come and go, and starts another page at its top. After "Run" in the script editor, the answer can be below the edge of the window. The description then names the rows of the answer in `reveal`, and the shell scrolls as little as it takes to show them. The keyboard stays where it is.

A setting that [an organization](managed-settings.md) has locked is off, with a lock and "Managed by Example Corp." below its label. A managed rule stands before the others in the list, and its line says the same. Its switch is off, it has no "Edit…", and its place cannot change. "Duplicate" makes a copy that belongs to the user. While the primary browser is locked, the entries for the browsers in the menu are off, and "Start a Browser" has them for a start without a link.

- **macOS.** The symbol `lock` before the words. The settings of the system say it in words only.
- **Linux.** The icon before the label is `changes-prevent-symbolic` in GTK and `object-locked` on Plasma.
- **Windows.** A lock from Segoe Fluent Icons before the words.

"Settings for several computers" on the page Advanced chooses [a folder](settings.md#several-computers) in the panel of the system. A slow reply belongs to that choice in that window. Closing the window or choosing again discards it, even for the same path. A folder that has settings already brings a question with "Use Them", "Use Them and Add My Rules" and "Cancel". From then on the row names the folder, says when it cannot be used, and has "Stop Using the Folder". What another computer has changed shows in the open windows without a word. A conflict between two computers is a message in the menu.

"Answer the browser extension" on the page Links is one half of two options. The other half is in the [extension](browser-extension.md#links-that-are-clicked-on-a-page), where the user names the sites and allows the containers of Firefox, because only the browser can ask for the permissions. The picker for such a link looks as always. When the browser of the page is chosen, the page opens in its tab.

### Free mode

The [Mac App Store edition](development.md#package-for-the-mac-app-store) and the [direct Mac download](../release/paddle/README.md) have the same free mode and separate trials and purchases. Development builds are unrestricted. The [tests](development.md#trying-free-mode-in-tests) exercise the Mac and Windows settings, menu and picker without a store account.

In the direct download, the trial begins only when the user presses "Start 14-Day Free Trial" in General. The app enables all features offline and shows the local end date and time. When the trial ends without a license, the two-choice limit returns. Custom rules stay saved and stop running.

"Buy Online…" opens the website, where the user sees the current price. "Paste License Key" reads the clipboard once and verifies the key on this Mac. Both buttons work before, during and after the trial. A failed activation leaves access unchanged. A valid key keeps all choices and custom rules available after the trial ends and across offline restarts.

The same edition has the section Updates at the end of General: a switch for the daily check, and the version with the time of the last check and "Check Now…". A version that a daily check has found is there too, with "Show Update…", and the menu of the icon has it as its first entry. A notice says it once. Each of these opens the window of [Sparkle](decisions/updates.md#the-direct-download-for-the-mac), which shows what is new and asks. AppKit has no control for an update, and this window is what Mac users know from other applications.

In the Mac App Store edition the offer is at the top of General. The first row is the trial. It appears when the store has given the price, because the terms name it: the 14 days, the features that will pause and what everything costs afterward. The second row is the full version with "Buy for …" and "Restore Purchase". While the store has not answered a request no button can be pressed. A canceled request returns to the offer. The row says what went wrong, that somebody has to approve the purchase first, or that the account has none to restore. Without a price it says why, and "Try Again" asks once more. After confirmation the row of the trial shows the local end date and time, and later which features are still available. A purchase hides the trial, and one line of thanks at the end of the page remains. There is no reminder during a click.

The Browsers page names the active choices above the saved list. A check mark means that a browser or profile is in that list. The first two different checked destinations that this computer can use appear in the menu and picker. Move a checked row up or uncheck one above it to change the pair. Profiles in the same browser count separately. An explicitly checked private window is a separate choice in this preview. With every row unchecked Viareto offers up to two ordinary destinations, skipping private windows. A missing profile uses no place.

The [Mac sandbox](development.md#try-the-macos-sandbox) cannot send browser arguments. Its note explains why a browser such as Firefox cannot take a profile. For [Chrome, Chromium, Brave and Vivaldi](decisions/mac-browser-profiles.md) it needs the user's permission to read their folder. The page Browsers has [a button for each folder](../screenshots/sandbox/macos-profiles-ask-en-light.png), such as "Allow Google Chrome…". It opens the panel of the system in that folder, so the user only has to confirm it. Browsers that share a folder share the button. After another folder an alert names the right one. When macOS still refuses the folder, the button for Files & Folders appears. For the profiles of other browsers, private windows and launch arguments the page offers [a script](decisions/mac-browser-profiles.md#the-script). The row says that the script gets the address of the link. "Add Script…" opens the panel of the system in the folder for scripts, and "Show in Finder" shows the file to somebody who wants to delete it. When the script was changed, the row says that Viareto does not use it and offers to replace it. No button offers to edit launch arguments if none of the listed browsers can take them. The Safari menu and denied permissions have their own explanations in the editions where they apply.

The Rules page explains what the one-time purchase enables. "Show Offer" there and on the page Browsers leads to General. The picker has no command to make a rule, including with Shift. If access changes while the editor is open, its draft stays open and can be saved when access returns. An import that finishes in free mode cannot install rules. A notification from an earlier click leads to the explanation on the Rules page. [Routing](rules.md#free-mode) uses the user's saved rules again when access returns.

A click can reach the picker before the menu has found any browsers. In that case the picker uses the browser list from the click. It checks access when the window opens, so a purchase or refund that arrived during the search takes effect on the first question.

A change of access or order while links wait updates the picker and the window for individual links. Each retains the links. A choice outside the pair no longer answers a question. Restoring access before the user answers brings back the original shortlist in order, even when the refund reached the application before the picker opened. A search or a list of running browsers can narrow the pair. If the running filter finds neither destination, the pair stays available.

### Profiles of Safari

Safari has its profiles and its private window only in its menu. A row below the list says so and has the button "Use Safari Menu…". Nothing happens before that: Viareto does not ask macOS for the permission, and does not look into the menu. The row then says what is missing. That is the permission, with the name that this version of macOS gives it, or the names of the profiles, which the menu shows only while Safari runs. When nothing is missing the row goes, and the list has the profiles and the private window.

A link opens in a tab of a window of the profile, also in a minimized one, and in a new window when there is none. A private link goes into a private window that Viareto has opened itself, or into a new one, because Safari does not say in the same way in every language which windows are private. Safari opens an ordinary link in its front window. After a private link Viareto therefore brings an ordinary window to the front first. In which profile that link opens is up to Safari, and a rule or the primary browser can name one. When a step fails, a link for a profile opens in Safari without it, and a link for a private window in the primary browser or the first one of the list. A message says why. [The decision](decisions/safari-profiles.md) has the reasons and what was tried.

## The diagnostics

"Show Report…" on the page Advanced opens a sheet with [a report](privacy.md#the-report) about the computer. The user reads it and copies it. "Privacy" opens the [Mac App Store notice](https://viareto.com/app-store/privacy) in that edition and the [general notice](https://viareto.com/privacy) in other builds. "Send Feedback" opens the page for a new issue in the browser, with nothing filled in. After a crash the menu has one message that leads to both.

The page answers why links do not arrive or profiles are missing. It has the same checks as `viareto-cli doctor`, and [architecture.md](architecture.md#the-checks) says what they look at. They run in the background each time the page opens, after a change of the default browser or of the start at login, and with "Check Again". An answer that is older than the last question is dropped.

A problem stands at the top with a sentence that says what is wrong and, where Viareto can lead the user there, a button for the way out. Without a button the sentence names the step. What passed, what the platform does not have and what the system did not answer stand below, under "Other Checks". A setting that the user may want as it is, such as no start at login, has a button there and does not count as a problem.

"Send Test Link" opens a link through the system, as another app does. It comes back to Viareto and opens nowhere, and the page then says which app the system named as its source. When Viareto is not the default browser, nothing is sent, because another browser would open the link.

The result of a button is said to a screen reader. The checks that run by themselves are silent.

## The shortcuts

Four commands can have a shortcut that works in every app: open the menu, open the copied link, open it in the alternative browser, and switch to the next [mode](modes.md). The last one is there once the user has a mode, and a notice says which mode it is now. None has a shortcut until the user records it. The keys of the shortcut itself do not count as held keys when the link opens.

A field takes the next keys after a click. Escape gives the old shortcut back, and Backspace removes it. While a field waits, no shortcut of Viareto works, so that its keys can be recorded again. The keys count when they are released, because the keyboard repeats keys that stay down, and the system would take that for a press.

A shortcut names its key by the place on the keyboard. It stays under the same fingers when the layout changes, and the field shows what the key types. On macOS that is what it types in the user's Latin layout, as in the menus of the system.

Keys are refused with the reason in the field, and the old shortcut keeps working:

- No other key is held, or only one that types something else, such as Shift, or Option on macOS.
- Apps have their own commands there: Command and one key on macOS, Ctrl or Alt and one key elsewhere.
- Another shortcut of Viareto has the keys.
- The system or another app has them. macOS does not say which command or app that is.

While the menu is open, its shortcut closes it, and another shortcut closes the menu and runs its command. The signal of a press says whether it has closed the menu.

The settings get a new shortcut only after the system has taken it. A shortcut that stops working later, because another program was faster, shows that in its field and once in the menu.

- **macOS.** AppKit has no control for this. The field is a push button with the keys as its title, and a small button beside it removes them. A combination that the system or another app has never reaches the window: its own command runs instead, and the recording ends when the window loses the keyboard.
- **Linux, X11.** libadwaita can show a shortcut and not record one, so the field is a push button there too. It shows the keys in the way of GTK, such as "Ctrl+Alt+O". The Plasma build uses KDE's key sequence control. The two Linux shells use the same listener, which releases the combinations during recording. The X server gives a combination to one program. It does not say which program has it, and the window manager counts as a program too.
- **Linux, Wayland.** No program can take keys there. Viareto tells the desktop its commands through the portal, and the user chooses the keys in a dialog of the desktop. The one for the modes is among them only when there are modes. The desktop asks again when the list changes, so Viareto sends the same list at each start until the user presses the button. So the page has no fields. It shows the keys that the desktop reports, and one button. The button is "Choose Keys…" until the user has answered, then "Change Keys…" where the portal can open the dialog again, and otherwise the page points to the settings of the desktop. Viareto asks nothing before the user presses the button. After an answer it takes the keys again at each start, without a dialog. GNOME and KDE have such a portal. Without one, as on Sway, the page gives the reason in place of the commands.
- **Windows.** WinUI has no control for this either, and the field is a push button as well. The Windows key comes first in the text: "Win+Ctrl+O". Windows knows the keys of a shortcut by what they are in a layout, so the shell asks for the key that is at the place in the user's layout at that moment. With another layout that has this key elsewhere, the shortcut moves there until Viareto starts again. Windows does not say whether an app or Windows itself has the keys that it refuses.

## The clipboard

The menu has a command for the copied link. It opens the first link in the copied text, like a clicked one: the rules apply, and the key for the alternative browser works. A link inside a text needs its scheme or `www.`. A text that is only an address may leave the scheme out, unless it can be something else: `example.com` is a link, `notes.txt`, `main.rs` and `10.0.0.1` are not. Without a link the command says so in the menu.

Three options on the page Links change what the user copies: they remove tracking parameters, take the address out of a `mailto:` link, and turn the link of a song or an album into one that works in every music service. All are off at first, and Viareto looks at the clipboard only while one is on.

- Only a text that is one link and nothing else changes.
- The other formats on the clipboard stay, in their order. A web address, HTML, RTF and the lists of links that browsers write get the new link in place of the old one.
- What a password manager marks as secret or as there for a moment is left alone, and so is what arrives from the user's other devices. Windows does not say where a content came from, so there the last part does not hold.
- On Windows a content with a picture that only the system can draw, such as the one that Word adds, stays as it is, because that picture would be lost.
- What was on the clipboard before the option was on stays as it is.
- On Linux the content belongs to the program that copied it. To change one format, Viareto takes over all of them and hands them out. A copied link is then gone when Viareto quits, unless a clipboard manager has it.
- A Wayland desktop has to let a program without a window see the clipboard. Sway and KDE Plasma have a protocol for that. GNOME has none, and Viareto uses XWayland there. On a desktop with neither of them, a line that says so stands in place of the switches.

The music services are Spotify, Apple Music, Tidal, Deezer and, for songs only, YouTube Music. The link for all of them is one to song.link or album.link, a site of another company. Viareto makes it from the link and asks nobody. The site learns about it when somebody opens the link.

## The Services menu on macOS

Two services stand in the Services menu of every app while text or a link is selected: "Open Links with Viareto" and "Open Links with Viareto Picker…". They open every link in the selection, each one once. The first one follows the rules, and the second one shows the picker. An address counts when it is written out with its scheme or `www.`, or when it is behind the words of formatted text. Links that are not for the web, such as `mailto:` and `file:`, are left out. When there is no link, nothing opens and a message says so.

The system draws the menu and reads the [names and explanations](translation.md#texts-that-macos-displays) in English or Russian from the application bundle. The user can switch the services off or give them keys in System Settings, under Keyboard, Keyboard Shortcuts, Services.

## The desktop apps

The page Apps has a row for every service that has an app on this platform, or that has none anywhere. The services with an installed app come first, then the ones without an app, then the ones whose app is missing. A row chooses the service's app, a browser, a profile, the picker, any other app, or no special treatment. When the app cannot open every link of the service, the row says so. A service whose app exists only on another platform is not on the page.

The Slack row lists signed-in workspaces when they are known. With an empty list it reports that the user is signed out. A missing reader, access denial or an unfamiliar file format leaves the list unknown. In that case [Diagnostics](../screenshots/translation) explains which client links can still open in Slack. The diagnostic includes no workspace names or identifiers. See [the routing rules](rules.md#workspaces-of-slack).

## The rules

In the [Windows development MSIX](development.md#msix-for-development) the [rule editor](../screenshots/share) offers “The share menu” for the way a link arrived. The same choice is available for a sample link. The installer and portable archive can display the saved choice from an imported rule, but the choice is disabled. The log shows “Shared” for each received address.

In the [sandboxed Mac build](development.md#try-the-macos-sandbox), the rule editor omits the shortcut destination for new rules. A [saved action](../screenshots/sandbox) stays visible as the existing selection, with a reason and no shortcut picker or retry button. The user can choose another destination. The standard build still offers shortcuts and allows another attempt when the list is temporarily unavailable.

Both Mac builds provide [actions for Shortcuts](shortcuts.md) and a Focus filter. In the sandboxed build the browser fields still omit profiles and private windows. The title for starting a browser and the descriptions for opening links and starting a browser reflect those choices. macOS draws these fields.

The page Rules has the list of all rules in their order, each with a switch, its destination's icon and one line that says when it applies and where the link goes. A rule whose destination cannot be used says so in the list, and so does one that never matches or that an earlier rule hides. "Add…" and "Edit…", a double click and Return open the editor. It is a window of its own, so that the user can look up another rule or copy a link while it is open.

The editor works on a copy, and nothing changes before "Save". Closing it with changes asks whether to save them. It refuses a rule without a name or without a condition, and a regular expression that is not valid has the reason below its field while the user types. The explanation below the conditions covers the types that the rule uses.

Each condition is a line with its type and its value. On macOS, the value field gives up some of its preferred width to keep the condition number visible when the list has a permanent scroll bar. The value is a text, or a choice for the held keys and for the way a link came. "Needed" chooses [how the conditions belong together](rules.md#how-conditions-belong-together). It is there as soon as the rule has two conditions, or a condition and an app. With "One of each kind", the hint explains that an address and a parameter are separate kinds. A rule with a domain and a parameter needs both.

The section Exceptions has lines of the same kind and apps. A type that this computer cannot tell, such as the held keys under Wayland, is not offered. When a rule from another computer has it, the reason is below its value. For the title of a window macOS wants a permission, and a note with the button "Allow…" is there while it is missing and the rule uses a title.

When the user has [modes](modes.md), the section Modes has a switch for each. All of them are on for a rule without a limit, and at least one has to be.

The test at the end shows with every letter whether the rule matches and by which condition. Beside the link it has a row for the app, the held keys, the way and the title, each only when the rule looks at it. They begin with the first value of the rule, so that at first the link alone decides.

The editor also looks for [rules that do not do what they should](rules.md#rules-that-do-not-do-what-they-should). A condition that no link can match has the reason below its field while the user types. A short text has it only after "Save", because every text is short at first. "Save" then asks: "Correct and Save" is there when Viareto knows the correction, "Save Anyway" keeps the rule as it is, and "Cancel" goes back to the window. When an earlier rule takes the same links, a note below the conditions names it, with "Move Above It". The note then says that the order changes with "Save", and "Keep the Order" takes it back.

An app comes from the system's own panel, as a destination and as the source of a click. The identity of a source app can be typed instead, for an app that is not installed here. A note names every app in the list that Viareto can only guess, such as a terminal in which a command opens a link, while the rule does not accept a guess. On Plasma most apps are a guess, so one note there speaks for all of them. GNOME and other desktops on Wayland do not say which window is in front, so there is no guess and no switch for it.

The destination can be an app made from a web page. The editor warns then that such an app takes only links of its own site. A shortcut on macOS and a program elsewhere has rows of its own: the list of the user's shortcuts, or a field for the program and one for its arguments. For one that came from a file there is a switch that [allows it to run](automation.md#who-may-add-one). "Copy the link" and "Do not open" are the last choices, and they have no options for a start. "Open as an app window" is there for the browsers that have such windows, and "Launch arguments" for those that take [more arguments](rules.md#app-windows-and-launch-arguments), with a switch for arguments that came from a file. The row "Order" decides whether the rule comes before the desktop apps of the services or after them. A script of the rule has [its own window](#the-script-editor). A link from AirDrop comes from no app, so a rule that needs both matches nothing, and a note says it. What a rule has and the editor has no row for stays as it is.

- **macOS.** The panels for a file, a folder and an app are `NSOpenPanel` and `NSSavePanel` as sheets. The one for an app starts in the folder Applications and lets the user choose applications only. The `Files` event passes [selected paths](../crates/ui-model/src/dialog.rs) to the application. In the sandbox the selection keeps temporary access through the requested work, including any question about settings found in a folder. Canceling the question also releases access.
- **Linux, Plasma.** The Qt Quick file and folder dialogs use the desktop chooser. A searchable list of installed applications lets the user choose a desktop entry.
- **Linux, GTK.** The panel for a file or a folder is a `GtkFileDialog`, which shows the one of the desktop. There is no panel for an app: GTK 4 only has one that chooses an app for a given file, and it is deprecated. The shell has a dialog with the installed apps in a boxed list and a search above them.
- **Windows.** The panel for a file or a folder is the file dialog of Windows. The one for an app is the same dialog. It opens in the folder of all apps, which has what the start menu shows, web apps and apps from the Store included. A program or a shortcut in another folder can be chosen too.

## The modes

The page Modes has the list of the user's [modes](modes.md), each with the icon of its browser and its times. Above it stand the mode in force, why it is this one, and "Follow the Schedule" while something else decides. Without a mode there is only the empty list, with a line that says what modes are for.

"Add…" and "Edit…" open a sheet with the name, the two browsers and the times. A time has a choice for its days, such as "Monday to Friday", and "Some days" adds a switch for each day. The sheet has "Use it during a focus session" only where Windows can tell of focus sessions.

A time of day is a control of its own in the model, and each platform writes it the way of the user:

- **macOS.** An `NSDatePicker` for hours and minutes, with a text field and a stepper.
- **Windows.** A `TimePicker`.
- **Linux, Plasma.** A Qt Quick `SpinBox` displays and accepts the short time of the desktop locale. It wraps at midnight.
- **Linux, GTK.** GTK and libadwaita have no control for a time. The shell uses a `GtkSpinButton` that counts the minutes of the day and shows them as a time. The buttons and the arrow keys change it by five minutes, Page Up and Page Down by an hour, and a time can be typed.

## The script editor

One window serves both kinds of scripts. For the script of every link, Save writes the settings. For the script of a rule, "Use Script" gives it back to the rule editor, and it is saved with the rule. The rule editor does not close over a script with changes: the question about them comes first. There is one script editor at a time, and one with changes stays until the user has decided about them.

A test runs beside the thread of the windows, and only the answer to the last run counts. When the script or the link has changed since then, the result stays, gray and with the label "Earlier result", because the user may still read an error in it.

The field for the code is a multi-line text control with a font of fixed widths and without corrections by the system. It has no syntax coloring and no line numbers; an error names its line.

- **macOS.** An `NSTextView` with automatic quotes, dashes, spelling, completion and links off.
- **Linux, Plasma.** A Qt Quick `TextArea` with plain text, a monospaced font and horizontal scrolling.
- **Linux, GTK.** A `GtkTextView` with the font for code. The Tab key types a tab there, and Control+Tab leaves the field.
- **Windows.** A `TextBox` for several lines in Cascadia Mono, or Consolas where that is missing, with the same meaning of Tab.

## The history

The window lists the last 100 links that Viareto opened, by day, with the time, the app that the click came from and the place where the link opened. The option for it is on the page Advanced and off by default, and the window says so and can turn it on. Links that open in a private window are never kept, and neither is a link that the user canceled in the picker. When the user turns the option off while links are there, the application asks whether to remove them.

"Open Again", a double click and Return send the link through the rules of today, in the form in which it arrived and with the app it came from. "Open In" opens the link as it was after all changes, in the place that the user chose, and changes nothing else about it. [settings.md](settings.md#the-history) has the format of the file.

## The log

The window shows each step of every link while it is open: one group of lines per link, with the time of its arrival. A line has the event, the link after it, and what is behind it: the link before a change and what was removed, the name of the rule, or the reason of a decision. Nobody records anything while the window is closed, and closing it forgets what it had. It holds 1000 lines, and a note says that until the user has read it.

"Copy as Text" copies the lines that the filter and the search leave, with a tab between the columns. The usual shortcut copies the selected ones.

## Windows with a list

A `Table` is the content of the history and the log. Its tools are a search and filters, its notes say something about the whole list, and its buttons are below. A column is as wide as an example or takes the space that is left, until the user changes that. Several lines can be selected. Return and a double click open a line, the usual shortcut copies the selected ones, and Delete removes them where the list allows that.

A list that `follows` gets lines while the user works in it. The newest line stays in view while the user is at the end, and otherwise the lines in view stay where they are.

- **macOS.** An `NSTableView` with group rows, in a window that the user can resize. The search is an `NSSearchToolbarItem`, which Command+F reaches, and a filter is a pop-up button beside it. The system keeps the widths of the columns.
- **Linux, Plasma.** A Qt Quick `TableView` and `HorizontalHeaderView` share a `QAbstractTableModel`. Each visible cell uses a Breeze delegate. A group heading cannot be selected. A right click selects the record before opening the menu.
- **Linux, GTK.** A `GtkColumnView` with section headers. The tools are in a bar below the title bar, a note is an `AdwBanner`, and the buttons are in a `GtkActionBar`. Control+F goes to the search, and so does a text that is typed in the list. A right click selects the line that its menu is for. The widths of the columns last until Viareto ends. A note has at most one button, because a banner has no room for more.
- **Windows.** WinUI has no table. This one is composed of a `ListView`, a line with the names of the columns above it, and a `Thumb` between two columns, which moves the line between them. The title of a group is a line that cannot be chosen. The tools and the notes are above the list, and the buttons are in a bar at the end of the window. Control+F goes to the search. A right click selects the line that its menu is for. The widths of the columns last until Viareto ends.

## Late events

Every description gets a serial number that no other description of the running program has. `Screen::check` refuses an event with any other number, so a click on a window that has changed, or that was closed and opened again, does nothing. The log is the exception, because its lines come at any time and would swallow clicks: an event for an earlier frame of the open window counts, since a key never gets another meaning there. `check` also refuses an event for a disabled control, for a control behind a dialog, and one that the control cannot send.

## Checks

`audit` finds a control without a key or a label, a key that is used twice, a choice that is not in its list, and other descriptions that a shell could not draw. `samples` has one description per surface with every planned setting and command. `apps/viareto/tests/interface.rs` ties each record of the [feature ledger](parity.md) to its controls in the samples, or gives the reason why it needs none. Extend the samples and that map in the change that adds a feature.

To try a shell without the application behind it, enable the crate's feature `samples`.

The tests read the names, the roles and the help that a shell gives its controls. What a screen reader makes of them is in [accessibility.md](accessibility.md).

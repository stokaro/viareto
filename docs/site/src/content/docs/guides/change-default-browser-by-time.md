---
title: Change the default browser by time of day or Focus
description: Use one browser at work and another in the evening, with a schedule or a Focus on the Mac.
---

You want your work browser from nine to five and your own one after that. macOS, Windows, and Linux keep one default browser until you change it by hand. Viareto stays the default browser and changes where it sends your links.

For that it has modes. A mode is a set of browsers for a part of your day. In the mode Work, for example, links open in your work profile. After work your usual browser is back.

## Make a mode

1. Open Settings and go to the page Modes.
2. Press **Add…** and type a name, such as Work.
3. Choose the primary browser of the mode. You can also choose another alternative browser.
4. Add the days and the times, such as Monday to Friday from 9:00 to 17:00.

![The page Modes on a Mac. The mode Work is in force by its schedule until 17:00.](../../../assets/modes.webp)

Outside these times the mode Default is in force. It has the browsers of the page Browsers. If the times of two modes overlap, the upper one in the list counts. A time that ends before it starts goes on until the next day.

## Switch by hand

The menu of Viareto names the mode in force and lists the others. Choose one there. Your choice stays until the schedule changes the mode the next time. **Follow the Schedule** ends it earlier.

You can also record keys for the next mode on the page Shortcuts.

## Use a rule only in some modes

When you have modes, the rule editor has a switch for each. Turn off the modes in which the rule should not apply.

## Another browser for a while

Sometimes you need another browser for half an hour, for example to test a site. Choose **For a While** in the menu, and then the browser and the time: 30 minutes or 2 hours. Your rules still apply. When the time is over, your usual browser is back. The menu shows the time left and has **End Now**.

**For a While** is in the menu once you have a mode.

## With a Focus

- **On a Mac,** a Focus can bring a mode or a browser. See [Use Shortcuts and Focus](/guides/shortcuts/#a-focus-with-its-own-browser).
- **On Windows 11,** a mode can have the switch **Use it during a focus session**.
- **On Linux,** a script can do the same with [`viareto-cli focus begin`](/reference/command-line/).

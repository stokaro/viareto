---
title: Use the same rules on several computers
description: Share settings and rules through a folder that you already sync, or move them once.
systems: [macOS, Windows, Linux]
---

You made your rules on one computer, and now you want them on the other one too. Viareto has no account and no server for that. Instead it keeps your settings in a folder that another tool syncs, such as iCloud Drive, Dropbox, Syncthing, or Git.

## Keep computers in step

1. Open Settings and go to the page Advanced.
2. Under **Settings for several computers**, choose a folder that your tool syncs.
3. Do the same on the other computer. Viareto finds the settings in the folder. Press **Use Them**, or press **Use Them and Add My Rules** if you want to keep the rules from this computer too.

When your tool has synced a change, it arrives within about 15 seconds. And while the folder can't be reached, links open by the last known settings.

To end it, press **Stop Using the Folder**. The settings stay on this computer and in the folder.

## What is shared

| | What |
| --- | --- |
| All computers share | Options, the names, conditions, scripts, and order of rules, and the names and times of modes |
| Each system has its own | Everything that names a browser or an app, and the keys |
| Only on this computer | The language, the history, the mode you switched to, and permission to run a program |

So one rule can open Safari on your Mac and Edge on your Windows computer. If a rule has no destination on this system yet, it says **No destination yet**. Choose one, and it works here too.

What if you change the same rule on two computers at the same time? The later change counts. The other one stays below it as a separate rule, switched off, and Viareto tells you.

:::caution
Whoever can read the folder can read your rules, and whoever can write to it can change them. At least a rule from the folder can't start a program before you've allowed it on this computer.
:::

## Move the settings once

The folder also helps when you get a new computer, or when you change between the two editions for the Mac:

1. On the old computer or in the old edition, choose an empty folder under **Settings for several computers**. Viareto puts your settings and rules there.
2. Bring the folder to the new computer, if it is another one.
3. In the new Viareto, choose the same folder and press **Use Them**.
4. Press **Stop Using the Folder** in both. Each keeps its settings.

The history and the language don't move. Between two systems the browsers have other names, so choose the destination of each rule once more.

You only want to take the rules with you? Use **Export…** on the page Rules. And with [`viareto-cli`](/reference/command-line/), `settings export` writes everything into one file, which `settings import` reads.

A purchase isn't part of these files. See [Free mode and the full version](/editions/free-mode/).

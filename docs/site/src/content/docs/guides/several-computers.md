---
title: Use the same rules on several computers
description: Share settings and rules through a folder that you already sync, or move them once.
---

## Keep computers in step

Viareto has no account and no server. Instead it can keep your settings in a folder that another tool syncs, such as iCloud Drive, Dropbox, Syncthing, or Git.

1. Open Settings and go to the page Advanced.
2. Under **Settings for several computers**, choose a folder that your tool syncs.
3. Do the same on the other computer. Viareto finds the settings in the folder. Press **Use Them**, or **Use Them and Add My Rules** to put your rules from this computer behind them.

Changes arrive within about 15 seconds after your tool has synced the file. While the folder cannot be reached, links open by the last known settings.

## What is shared

| Shared by all computers | Separate for each system | Only on this computer |
| --- | --- | --- |
| Options, the names, conditions, scripts, and order of rules, and the names and times of modes | Everything that names a browser or an app, and the keys | The language, the history, the mode you switched to, and permission to run a program |

So one rule can open Safari on your Mac and Edge on your Windows computer. A rule that has no destination on this system yet says **No destination yet**. Choose one, and it works here too.

If you change the same rule on two computers at the same time, the later change counts. The other one stays below it as a separate rule, switched off, and Viareto tells you.

:::caution
Whoever can read the folder can read your rules. Whoever can write to it can change them. A rule from the folder cannot start a program before you have allowed it on this computer.
:::

To end it, press **Stop Using the Folder**. The settings stay on this computer and in the folder.

## Move the settings once

The folder also helps when you get a new computer, or when you change between the two editions for the Mac:

1. On the old computer or in the old edition, choose an empty folder under **Settings for several computers**. Viareto puts your settings and rules there.
2. Bring the folder to the new computer, if it is another one.
3. In the new Viareto, choose the same folder and press **Use Them**.
4. Press **Stop Using the Folder** in both. Each keeps its settings.

The history and the language do not move. On another system the browsers have other names, so choose the destination of each rule there once.

With [`viareto-cli`](/reference/command-line/) you can also write everything into one file with `settings export` and read it with `settings import`. To take only the rules with you, use **Export…** on the page Rules.

A purchase is not part of these files. See [Free mode and the full version](/editions/free-mode/).

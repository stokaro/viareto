---
name: viareto-trials
description: "Find out how macOS, Windows, a Linux desktop or a browser really behaves for Viareto, or show that a native feature works: containers, virtual screens, runners of GitHub Actions, real input. Use before a decision that rests on such a fact."
---

# Try it on the real thing

A document says what should happen, and a build says that the code compiles. The default browser, the picker, the tray, focus, profiles and the app of a click need a run. [The development page](../../../docs/development.md#trying-a-linux-desktop-without-a-monitor) has the recipes.

## Do not touch somebody's computer

- Never change the default browser, the login items, the real profiles, the clipboard or the settings of the person whose machine it is. Set `VIARETO_DATA_DIR`, and use a home folder, a container or a runner for the rest.
- A machine of GitHub Actions is new each time and nobody works there. It is the place for the default browser of macOS and Windows, for policies and for real keys.
- Remove what you have started, by its name. Never clean up a shared Docker host as a whole.

## Make the trial say something

1. Write down the question and the answer that would change the decision.
2. Take the way of the user: a click through the system, a key that the window system delivers, a file at the place where the management tool puts it. A call into our own code does not count.
3. Look at the result from outside: what the fake browser got, a picture of the whole screen, the registry, the process list.
4. Run it once without the change. A trial that passes both times has the wrong question.
5. Try the unpleasant cases: the browser runs already, runs as another user, has never run, is a second copy; the network is gone; the desktop has no tray.

## Input

Under X11 `xdotool` is real enough. Under Wayland a compositor closes a popup that nobody has clicked for, and `wtype` or `wlrctl` take their device away when they end. Keep one virtual device open for the whole trial. On Windows use the keyboard and the pointer of the system, and close the first setup of a new machine before.

## Write it down

A fact goes into [platforms.md](../../../docs/reference/platforms.md) with the version, the day and the source, also when the answer was no. Say what was not tried. "Not verified" is a good sentence, and "should work" is none.

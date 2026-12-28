# Decision: the picker on Wayland is a surface of layer-shell

Status: decided on 25 December 2026 for [#155](https://github.com/stokaro/viareto/issues/155), after trials on six compositors. [The page about the platforms](../reference/platforms.md#picker-placement-on-wayland) has what they do.

## Requirement

A normal window of Wayland cannot choose its place, cannot leave the keyboard to another window, and stays behind a fullscreen window on some compositors. The picker needs all three. The protocol `wlr-layer-shell-unstable-v1` gives them to a surface that belongs to no window. KWin, Sway, niri, labwc, COSMIC and Hyprland have it. Mutter, the compositor of GNOME, does not.

GTK 4 has no support for this protocol. [gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell) adds it. That library stands between GTK and `libwayland-client`: it has two functions with the names of libwayland's, `wl_proxy_marshal_array_flags` and `wl_proxy_destroy`, and turns the requests for a window into requests for a surface of a layer. It works only when the dynamic linker finds its functions before those of libwayland. So the question is how the library gets into the program.

## Decision

The shell contains gtk4-layer-shell 1.3.0. `crates/platform-linux/vendor` has its source without changes, and the build script compiles it into the program. The linker exports the two functions, and the dynamic linker looks in the program first, before any library. No start-up trick is necessary, and nothing can be missing at run time.

Viareto asks the compositor at the start whether it has layer-shell. Where it does not, as on GNOME, the picker is a normal window as before. Under X11 the shell asks the X server for the place, also as before.

| Way | Why not |
| --- | --- |
| The library of the distribution, as a dependency of the package | Debian 13 has version 1.0.4, Fedora 45 and Ubuntu 26.04 have 1.3.0, and Ubuntu 24.04 has none, so the package could not be installed there. A program that is linked with it does not start without it |
| Loading the library at run time, where it exists | Too late: GTK has found the functions of libwayland by then. The program would have to start itself again with `LD_PRELOAD`. That takes time for each link, and the variable must not reach the browsers that Viareto starts |
| The same library as a file beside the program | It has to be updated with Viareto as well, and it is one more file that can be missing |
| The protocol without the library | GTK draws only into surfaces that it has made as windows. All of the picker would have to be drawn by hand |
| An extension for GNOME Shell | Not for this. A normal window is good enough there |

## Consequences

- A new version of the library comes with a new version of Viareto, not with an update of the distribution. To update it, replace the files in `vendor/gtk4-layer-shell`, change the version in `crates/platform-linux/build.rs`, and look at the license texts.
- The library has a copy of the private structure `wl_proxy` of libwayland, because it makes such objects itself. A libwayland that changes this structure would break it. The structure has only grown at its end so far. All requests of the program go through the two functions, also on GNOME, where the library passes them on. `GDK_BACKEND=x11` is the way out for a user, through XWayland.
- The build needs `wayland-scanner` and `wayland-protocols`. The development packages of GTK 4 bring both.
- Calls into the library are unsafe. They are in one private module, `crates/platform-linux/src/native.rs`, and the rest of the crate forbids such code.
- A test starts the program under a Sway without a screen and reads the requests that it sends. Without the right order of the functions it fails.

## How the picker uses it

- The surface is in the layer `overlay`, above fullscreen windows. Its name is `viareto-picker`, for the rules of a compositor.
- Nobody may ask Wayland where the pointer is. A surface learns it when the pointer enters it. So a surface called `viareto-pointer` covers every output until the compositor tells, but not longer than 40 ms after it has been drawn. It has no color that anybody could see.
- After a click the picker asks for the keyboard with the mode `exclusive`, and changes to `on-demand` as soon as it has it, so that the user can leave it for another window. Sway, niri, labwc and Hyprland take the keyboard away at that moment. There the picker asks again and keeps it until the answer. For a link that nobody clicked it asks for none.
- The surface closes when its output goes. The question then appears on another output, or waits until there is one.
- A link that opens by a rule shows no surface. Viareto could learn the held keys from one that takes the keyboard for a moment. The window that the user works in would lose the focus for that moment with each link: menus close, and some apps save or hide. So the key for the alternative browser still does nothing on Wayland.

## The Plasma build

The Qt shell uses the system's [LayerShellQt](https://invent.kde.org/plasma/layer-shell-qt) module on Wayland. Its attached properties give just the picker and its short-lived pointer covers a layer. Other windows keep their ordinary roles. The module is loaded only if the compositor offers the [protocol](https://wayland.app/protocols/wlr-layer-shell-unstable-v1). If either is missing, the ordinary Qt picker can still answer the link.

The cover on each output has no keyboard. The search ends when a pointer enters, 40 ms after all covers have drawn, or after 250 ms in total. The model's `Opening` uses coordinates in logical pixels relative to the output. A press at the initiating position within the desktop's double-click interval cannot choose a browser. Without a position the picker stays centered and accepts the first press. A closed output ends the surface, and the same question can appear on the next output. See the [Plasma run](../reference/platforms.md#layershellqt-on-plasma-6).

## Sources

- The library, its order of linking and its license: <https://github.com/wmww/gtk4-layer-shell>, <https://github.com/wmww/gtk4-layer-shell/blob/main/linking.md>
- The protocol and who has it: <https://wayland.app/protocols/wlr-layer-shell-unstable-v1>
- The search of the dynamic linker, with the program first: <https://man7.org/linux/man-pages/man8/ld.so.8.html>
- The packages: <https://packages.debian.org/search?keywords=gtk4-layer-shell>, <https://packages.ubuntu.com/search?keywords=gtk4-layer-shell>, <https://packages.fedoraproject.org/pkgs/gtk4-layer-shell/>

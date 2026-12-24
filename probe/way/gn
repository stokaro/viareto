#!/usr/bin/env python3
"""Drives GNOME Shell in unsafe mode: gn.py shot FILE | click X Y [left|right] | keys NAME... | windows | eval JS"""
import json, subprocess, sys, time

def call(path, iface, method, *args):
    out = subprocess.run(["gdbus", "call", "--session", "--dest", "org.gnome.Shell", "--object-path", path,
                          "--method", f"{iface}.{method}", *args], capture_output=True, text=True)
    if out.returncode: print(out.stderr.strip(), file=sys.stderr)
    return out.stdout.strip()

def ev(js): return call("/org/gnome/Shell", "org.gnome.Shell", "Eval", js)

DEVICE = """
const {Clutter} = imports.gi;
const seat = global.stage.context.get_backend().get_default_seat();
global._vp ??= seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
global._vk ??= seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
const now = () => imports.gi.GLib.get_monotonic_time();
"""
what, *rest = sys.argv[1:]
if what == "shot":
    call("/org/gnome/Shell/Screenshot", "org.gnome.Shell.Screenshot", "Screenshot", "false", "false", rest[0])
elif what == "click":
    x, y = rest[:2]; button = {"left": 1, "right": 3}[rest[2] if len(rest) > 2 else "left"]
    ev(DEVICE + f"global._vp.notify_absolute_motion(now(), {x}, {y});"); time.sleep(0.15)
    ev(DEVICE + f"global._vp.notify_button(now(), {button}, Clutter.ButtonState.PRESSED);"); time.sleep(0.06)
    ev(DEVICE + f"global._vp.notify_button(now(), {button}, Clutter.ButtonState.RELEASED);")
elif what == "keys":
    for name in rest:
        parts = name.split("+")
        for state, order in (("PRESSED", parts), ("RELEASED", parts[::-1])):
            for part in order:
                ev(DEVICE + f"global._vk.notify_keyval(now(), Clutter.KEY_{part}, Clutter.KeyState.{state});"); time.sleep(0.03)
        time.sleep(0.1)
elif what in ("hold", "release"):
    ev(DEVICE + f"global._vk.notify_keyval(now(), Clutter.KEY_{rest[0]}, Clutter.KeyState.{'PRESSED' if what == 'hold' else 'RELEASED'});")
elif what == "scroll":
    ev(DEVICE + f"global._vp.notify_absolute_motion(now(), {rest[0]}, {rest[1]});"); time.sleep(0.1)
    for _ in range(int(rest[2])):
        ev(DEVICE + "global._vp.notify_discrete_scroll(now(), Clutter.ScrollDirection.DOWN, Clutter.ScrollSource.WHEEL);"); time.sleep(0.05)
elif what == "windows":
    print(ev("JSON.stringify(global.get_window_actors().map(a => (a.meta_window.has_focus() ? '* ' : '  ') + a.meta_window.title))"))
elif what == "eval":
    print(ev(rest[0]))

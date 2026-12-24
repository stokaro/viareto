#!/usr/bin/env python3
"""gnclick.py X Y KEY|-: clicks in GNOME Shell while a key is down."""
import importlib.util, subprocess, sys, time
def ev(js):
    out = subprocess.run(["gdbus", "call", "--session", "--dest", "org.gnome.Shell", "--object-path", "/org/gnome/Shell", "--method", "org.gnome.Shell.Eval", js], capture_output=True, text=True)
    if "false" in out.stdout[:8] or out.returncode: print(out.stdout.strip()[:200], out.stderr.strip()[:200])
DEVICE = """
const {Clutter} = imports.gi;
const seat = (global.stage.context ? global.stage.context.get_backend() : Clutter.get_default_backend()).get_default_seat();
global._vp ??= seat.create_virtual_device(Clutter.InputDeviceType.POINTER_DEVICE);
global._vk ??= seat.create_virtual_device(Clutter.InputDeviceType.KEYBOARD_DEVICE);
const now = () => imports.gi.GLib.get_monotonic_time();
"""
x, y, key = sys.argv[1:4]
code = {"ctrl": "Control_L", "shift": "Shift_L", "alt": "Alt_L"}.get(key)
ev(DEVICE + f"global._vp.notify_absolute_motion(now(), {int(x) - 6}, {y});"); time.sleep(0.3)
if code: ev(DEVICE + f"global._vk.notify_keyval(now(), Clutter.KEY_{code}, Clutter.KeyState.PRESSED);"); time.sleep(0.2)
ev(DEVICE + f"global._vp.notify_absolute_motion(now(), {x}, {y});"); time.sleep(0.4)
ev(DEVICE + "global._vp.notify_button(now(), 1, Clutter.ButtonState.PRESSED);"); time.sleep(0.07)
ev(DEVICE + "global._vp.notify_button(now(), 1, Clutter.ButtonState.RELEASED);"); time.sleep(0.6)
if code: ev(DEVICE + f"global._vk.notify_keyval(now(), Clutter.KEY_{code}, Clutter.KeyState.RELEASED);")

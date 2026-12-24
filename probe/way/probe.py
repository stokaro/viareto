#!/usr/bin/env python3
"""probe.py sender|window|layer|browser [LINK]: one window that says what happens to it."""
import ctypes, os, sys, time
role = sys.argv[1]; T = os.environ.get("T", "/tmp")
environ = open("/proc/self/environ", "rb").read().split(b"\0")
token = next((e.split(b"=", 1)[1].decode() for e in environ if e.startswith(b"XDG_ACTIVATION_TOKEN=")), "")
start = time.monotonic()
def say(text):
    with open(T + "/probe.log", "a") as f: f.write(f"{role} {(time.monotonic() - start) * 1000:5.0f} ms: {text}\n")
if role == "layer": layer = ctypes.CDLL("libgtk4-layer-shell.so.0", mode=ctypes.RTLD_GLOBAL)
import gi
gi.require_version("Gtk", "4.0"); gi.require_version("Gdk", "4.0")
from gi.repository import Gtk, Gdk, Gio, GLib
if token: os.environ["XDG_ACTIVATION_TOKEN"] = token
COLORS = {"sender": "#f4e3b0", "window": "#b0d8f4", "layer": "#d3b0f4", "browser": "#b6f0b0"}
def held():
    k = Gdk.Display.get_default().get_default_seat().get_keyboard()
    return str(k.get_modifier_state()) if k else "no keyboard"
class App(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="test." + role, flags=Gio.ApplicationFlags.HANDLES_OPEN if role == "browser" else Gio.ApplicationFlags.NON_UNIQUE)
        self.window = None
    def do_open(self, files, n, hint):
        say("link " + files[0].get_uri()); self.do_activate()
    def do_activate(self):
        if self.window: say("present again"); self.window.present(); return
        w = self.window = Gtk.ApplicationWindow(application=self, title="The " + role, default_width=700, default_height=420)
        css = Gtk.CssProvider(); css.load_from_string(f"window {{ background: {COLORS[role]}; color: black; font-size: 40px; }}")
        Gtk.StyleContext.add_provider_for_display(w.get_display(), css, 900)
        label = Gtk.Label(label="The " + role); w.set_child(label)
        w.connect("notify::is-active", lambda *_: say(f"active={w.is_active()} keys={held()}"))
        w.connect("map", lambda *_: say("mapped, token " + ("yes" if token else "no")))
        keys = Gtk.EventControllerKey(); keys.connect("key-pressed", lambda c, v, code, s: say(f"key {Gdk.keyval_name(v)} with {s!s}") or True); w.add_controller(keys)
        if role == "sender":
            click = Gtk.GestureClick()
            def clicked(g, n, x, y):
                say(f"clicked with {g.get_current_event_state()!s}"); Gtk.UriLauncher(uri=sys.argv[2]).launch(w, None, None)
            click.connect("released", clicked); w.add_controller(click); os.environ.get("NOFULL") or w.fullscreen()
        if role == "layer":
            p = ctypes.c_void_p(hash(w)); layer.gtk_layer_is_supported.restype = ctypes.c_int
            say(f"supported={layer.gtk_layer_is_supported()}")
            layer.gtk_layer_init_for_window(p); layer.gtk_layer_set_layer(p, 3); layer.gtk_layer_set_keyboard_mode(p, 1); layer.gtk_layer_set_namespace(p, b"viareto")
            motion = Gtk.EventControllerMotion(); motion.connect("enter", lambda c, x, y: say(f"pointer at {x:.0f} {y:.0f}")); w.add_controller(motion)
            if len(sys.argv) > 2: [layer.gtk_layer_set_anchor(p, e, 1) for e in range(4)]; w.set_opacity(0.02)
        w.present()
        if role == "window" and len(sys.argv) > 2:
            def more():
                if w.is_active(): say("has the keyboard"); return
                say("asks for the whole screen, suspended=" + str(w.is_suspended())); w.set_decorated(False); w.fullscreen()
            GLib.timeout_add(500, more)
        if role in ("window", "layer"): GLib.timeout_add(3500, self.quit)
App().run(sys.argv[:1] + (sys.argv[2:] if role == "browser" else []))

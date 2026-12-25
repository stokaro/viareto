#!/usr/bin/env python3
# korder.py: the windows of KWin from the bottom to the top, through a script in it.
import dbus, dbus.service, sys, os, tempfile
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib
DBusGMainLoop(set_as_default=True); bus = dbus.SessionBus(); loop = GLib.MainLoop()
class O(dbus.service.Object):
    @dbus.service.method("test.Order", in_signature="s")
    def tell(self, text): print("     ", text); loop.quit()
name = "test.order%d" % os.getpid(); own = dbus.service.BusName(name, bus); o = O(bus, "/")
f = tempfile.NamedTemporaryFile("w", suffix=".js", delete=False)
f.write('callDBus("%s", "/", "test.Order", "tell", workspace.stackingOrder.map(w => w.caption + "|" + w.resourceClass + "|layer " + w.layer + (w.active ? "|active" : "") + (w.fullScreen ? "|full" : "") + (w.keepAbove ? "|above" : "") + "|" + w.frameGeometry.x + "," + w.frameGeometry.y + " " + w.frameGeometry.width + "x" + w.frameGeometry.height).join("  <  "));' % name); f.close()
k = bus.get_object("org.kde.KWin", "/Scripting"); i = k.loadScript(f.name, name, dbus_interface="org.kde.kwin.Scripting", signature="ss")
bus.get_object("org.kde.KWin", "/Scripting/Script%d" % i).run(dbus_interface="org.kde.kwin.Script"); GLib.timeout_add(3000, loop.quit); loop.run()

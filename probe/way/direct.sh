#!/bin/bash
# A rule sends the link to a browser that runs behind a fullscreen window: does it come to the front, without and with the token?
A=$HOME/.local/share/applications; mkdir -p $A $T/pics; export VIARETO_DATA_DIR=$T/data; mkdir -p $VIARETO_DATA_DIR; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
B=org.mozilla.firefox; [ -e /usr/share/applications/$B.desktop ] || B=chromium
echo '{"schema_version":1,"primary":{"type":"browser","browser":"'$B'"},"links":{"expand":false}}' > $VIARETO_DATA_DIR/settings.json; V=/opt/viareto/viareto
[ $KIND = gnome ] || (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -s 200000 >/dev/null 2>&1 &); sleep 1; $V --resident >$T/v.log 2>&1 & VP=$!; sleep 3; [ $KIND = gnome ] && gn keys Escape
$V --open-link https://a.example/zero; sleep 9; hand.sh click 1200 900; $V-cli default-browser set >/dev/null
for bus in yes no; do for token in no yes; do
  E=$A/com.stokaro.viareto.desktop; [ $bus = yes ] && dbus-update-activation-environment --all; [ $bus = no ] && dbus-update-activation-environment WAYLAND_DISPLAY= DISPLAY= ; $V-cli default-browser remove >/dev/null; XDG_CURRENT_DESKTOP=other $V-cli default-browser set >/dev/null; dbus-update-activation-environment --all
  [ $token = no ] && sed -i '/^StartupNotify/d' $E; update-desktop-database $A
  : > $T/probe.log; probe.py sender https://a.example/$bus-$token >/dev/null 2>&1 & S=$!; sleep 4; hand.sh click 700 500; sleep 3; hand.sh shot $T/pics/$bus-$token.png
  W=$(tail -1 $T/probe.log | grep -c 'active=False'); echo "  $KIND: bus $(grep -c DBus $E), token $(grep -c Startup $E): $([ $W = 1 ] && echo the browser is in front || echo the browser stays behind)"; kill $S; sleep 1.5
done; done; kill $VP

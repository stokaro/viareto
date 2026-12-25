#!/bin/bash
# The picker as a surface of a layer. Runs in in.sh.
A=$HOME/.local/share/applications; P=$T/pics; mkdir -p $A $P; export VIARETO_DATA_DIR=$T/data; mkdir -p $VIARETO_DATA_DIR; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
printf '[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/usr/local/bin/probe.py browser %%u\nStartupNotify=true\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' > $A/test.browser.desktop
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > $VIARETO_DATA_DIR/settings.json
dbus-update-activation-environment --all; V=/opt/viareto/viareto; $V-cli default-browser set >/dev/null 2>&1
L=$T/probe.log; touch $L; N=0
state() { case $KIND in kde63|kde) korder.py;; sway) swaymsg -t get_tree | python3 -c 'import json,sys
def walk(n):
    if n.get("pid"): print("      window:", n.get("app_id"), n.get("name"), "visible" if n.get("visible") else "HIDDEN", "focused" if n.get("focused") else "", "full" if n.get("fullscreen_mode") else "")
    for c in n.get("nodes", []) + n.get("floating_nodes", []): walk(c)
walk(json.load(sys.stdin))'; swaymsg -t get_outputs -r | python3 -c 'import json,sys
for o in json.load(sys.stdin):
    for l in o.get("layer_shell_surfaces", []): print("      layer:", l["namespace"], l["layer"], l["extent"], l["effects"] if l.get("effects") else "")';; niri) niri msg windows | grep 'Title\|Window ID' | tr -s ' \n' ' '; echo; niri msg layers | tr -s ' \n' ' '; echo;; hyprland) hyprctl clients | grep 'class:\|hidden\|fullscreen:\|focusHistory' | tr -s '\t\n' ' '; echo; hyprctl layers | grep namespace;; esac; }
new() { state; tail -n +$((N + 1)) $L | grep -v 'key Control_L' | sed 's/^/    /'; N=$(wc -l < $L); }
sender() { setsid probe.py sender https://a.example/$1 >$T/s.log 2>&1 & S=$!; sleep 3; }
[ $KIND = gnome ] || (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -s 400000 >/dev/null 2>&1 &) ; sleep 1
WAYLAND_DEBUG=$DEBUG $V --resident >$T/v.log 2>&1 & VP=$!; sleep 4
D=${DIGIT:-1}
echo "== a click, a cold browser"; sender one; hand.sh click 700 500; sleep 2; hand.sh shot $P/1-picker.png; state; hand.sh digit $D; sleep 6; hand.sh shot $P/2-browser.png; new
echo "== a click near the corner, a running browser"; kill $S; sleep 1; sender two; hand.sh click 1390 990; sleep 2; hand.sh shot $P/3-picker.png; hand.sh digit $D; sleep 4; hand.sh shot $P/4-browser.png; new
echo "== no token"; kill $S; sleep 1; sender three; env -u XDG_ACTIVATION_TOKEN $V --open-link https://a.example/three; sleep 2; hand.sh shot $P/5-picker.png; state
echo "== a click on the quiet picker"; env -u XDG_ACTIVATION_TOKEN $V --open-link https://a.example/four; sleep 1; hand.sh shot $P/6-two.png; hand.sh digit Escape; sleep 1; state; 
kill $S $VP; pkill -f 'probe.p[y] browser'; grep -v '^$' $T/v.log | tail -${TAIL:-5}

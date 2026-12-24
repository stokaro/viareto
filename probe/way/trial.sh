#!/bin/bash
# The picker and the browser on one compositor. Runs in in.sh.
A=$HOME/.local/share/applications; P=$T/pics; mkdir -p $A $P $HOME/.local/share/dbus-1/services; export VIARETO_DATA_DIR=$T/data; mkdir -p $VIARETO_DATA_DIR; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
printf '[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/usr/local/bin/probe.py browser %%u\nStartupNotify=true\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' > $A/test.browser.desktop
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > $VIARETO_DATA_DIR/settings.json
dbus-update-activation-environment --all; V=/opt/viareto/viareto; $V-cli default-browser set; $V-cli browsers 2>/dev/null | head -8; grep -c DBusActivatable $A/com.stokaro.viareto.desktop
L=$T/probe.log; touch $L; N=0
state() { case $KIND in sway) swaymsg -t get_tree | python3 -c 'import json,sys
def walk(n):
    if n.get("pid"): print("      window:", n.get("app_id"), "visible" if n.get("visible") else "HIDDEN", "focused" if n.get("focused") else "")
    for c in n.get("nodes", []) + n.get("floating_nodes", []): walk(c)
walk(json.load(sys.stdin))';; niri) niri msg windows | grep 'Title\|Window ID' | tr -s ' \n' ' '; echo;; hyprland) hyprctl clients | grep 'class:\|hidden\|fullscreen:\|focusHistory' | tr -s '\t\n' ' '; echo;; gnome) gn windows;; esac; }
new() { state; tail -n +$((N + 1)) $L | grep -v 'key Control_L' | sed 's/^/    /'; N=$(wc -l < $L); }
sender() { setsid probe.py sender https://a.example/$1 >$T/s.log 2>&1 & S=$!; sleep 3; }
[ $KIND = gnome ] || (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -s 400000 >/dev/null 2>&1 &) ; sleep 1
$V --resident >$T/v.log 2>&1 & VP=$!; sleep 4
echo "== a click, a cold browser"; sender one; hand.sh click 700 500; sleep 2; hand.sh shot $P/1-picker.png; state; hand.sh digit ${DIGIT:-1}; sleep 6; hand.sh shot $P/2-browser.png; new
echo "== a click, a running browser"; kill $S; sleep 1; sender two; hand.sh click 700 500; sleep 2; hand.sh shot $P/3-picker.png; hand.sh digit ${DIGIT:-1}; sleep 4; hand.sh shot $P/4-browser.png; new
echo "== no token"; kill $S; sleep 1; sender three; env -u XDG_ACTIVATION_TOKEN $V --open-link https://a.example/three; sleep 2; hand.sh shot $P/5-picker.png; hand.sh digit ${DIGIT:-1}; sleep 4; hand.sh shot $P/6-browser.png; new
echo "== a window without a token, a key held"; hand.sh click 700 500 >/dev/null; kill $S; sender four; hand.sh hold Control_L; probe.py window & sleep 2; hand.sh shot $P/7-window.png; sleep 3; new
echo "== layer-shell, a key held"; hand.sh hold Control_L; probe.py layer 2>&1 | head -3 & sleep 2; hand.sh shot $P/8-layer.png; sleep 3; new
echo "== layer-shell over the whole screen"; probe.py layer all 2>&1 | head -3 & sleep 2; hand.sh shot $P/9-all.png; sleep 3; new
kill $S $VP; pkill -f 'probe.p[y] browser'; tail -3 $T/v.log

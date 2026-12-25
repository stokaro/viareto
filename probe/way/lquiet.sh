#!/bin/bash
# A quiet picker: typing goes to the sender, a click gives the picker the keyboard, an answer gives it back.
A=$HOME/.local/share/applications; mkdir -p $A; export VIARETO_DATA_DIR=$T/data; mkdir -p $VIARETO_DATA_DIR $T/pics; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
printf '[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/usr/local/bin/probe.py browser %%u\nStartupNotify=true\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' > $A/test.browser.desktop
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > $VIARETO_DATA_DIR/settings.json
dbus-update-activation-environment --all; V=/opt/viareto/viareto; [ $KIND = gnome ] || (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -s 400000 >/dev/null 2>&1 &) ; sleep 1
$V --resident >$T/v.log 2>&1 & VP=$!; sleep 4; [ $KIND = gnome ] || hand.sh ${FIRST:-click} 700 300; probe.py sender https://a.example/ >/dev/null 2>&1 & SP=$!; sleep 3
$V --open-link https://a.example/one; sleep 2; echo "typed at the quiet picker:"; hand.sh digit 2; sleep 1; hand.sh shot $T/pics/1.png; cat $T/probe.log | tail -n +3; N=$(wc -l < $T/probe.log)
echo "a click on its edge, then $DIGIT:"; hand.sh click ${AT:-700 320}; sleep 1; hand.sh shot $T/pics/2.png; hand.sh digit $DIGIT; sleep 4; hand.sh shot $T/pics/3.png
tail -n +$((N + 1)) $T/probe.log; kill $VP $SP; pkill -f 'probe.p[y] browser'; grep -v '^$' $T/v.log | tail -4

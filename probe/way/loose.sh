#!/bin/bash
# Who has the keyboard: a clicked link, then a click on the sender, then on the picker. A quiet one with a click. Then a menu.
A=$HOME/.local/share/applications; P=$T/pics; mkdir -p $A $P; [ $KIND = labwc2 ] && { export OUTER=$WAYLAND_DISPLAY; wlr-randr --output HEADLESS-2 --off --output HEADLESS-1 --custom-mode 1400x1000; }
[ $KIND = hyprland ] && { export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); O=$(hyprctl monitors | awk '/^Monitor/{print $2; exit}'); wlr-randr --output $O --scale 1; sleep 1; }
printf '[Desktop Entry]\nType=Application\nName=Test Browser\nExec=/usr/local/bin/probe.py browser %%u\nStartupNotify=true\nMimeType=x-scheme-handler/http;x-scheme-handler/https;text/html;\nCategories=WebBrowser;\n' > $A/test.browser.desktop
export VIARETO_DATA_DIR=$T/data3; mkdir -p $VIARETO_DATA_DIR; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > $VIARETO_DATA_DIR/settings.json; dbus-update-activation-environment --all; V=/opt/viareto/viareto; $V-cli default-browser set >/dev/null 2>&1; L=$T/probe.log; : > $L
part() { grep -v mapped $L | sed 's/^/      /'; : > $L; N=$(grep -a 'keyboard_interactivity\|wl_keyboard#[0-9]*.\(enter\|leave\)' $T/v3.log | tail -n +$((M + 1)) | sed 's/{Default Queue}//; s/^\[ *[0-9:.]*\]/        /' | cut -c1-90); echo "$N"; M=$(grep -a -c 'keyboard_interactivity\|wl_keyboard#[0-9]*.\(enter\|leave\)' $T/v3.log); }
[ $KIND = hyprland ] || (WAYLAND_DISPLAY=${OUTER:-wayland-1} wtype -s 400000 >/dev/null 2>&1 &) ; sleep 1; WAYLAND_DEBUG=1 $V --resident >$T/v3.log 2>&1 & VP=$!; sleep 4; M=0
echo "== a clicked link"; NOBROWSER=1 probe.py sender https://a.example/1 >/dev/null 2>&1 & SP=$!; sleep 3; hand.sh click 700 300; sleep 2; hand.sh shot $P/1.png; part
echo "== the pointer moves over the sender"; hand.sh move 100 100; hand.sh move 120 120; sleep 1; part
[ -n "$LEAVE" ] && { echo "== a click beside the picker, which asks once more"; hand.sh click 100 700; sleep 2; hand.sh shot $P/2.png; part; }
echo "== the digit"; hand.sh digit $DIGIT; sleep 3; part; kill $SP; pkill -f 'probe.p[y] browser'; sleep 1
echo "== a quiet link"; probe.py sender https://a.example/ >/dev/null 2>&1 & SP=$!; sleep 3; hand.sh move 700 300; $V --open-link https://a.example/q; sleep 2; hand.sh digit 2; sleep 0.5; hand.sh shot $P/3.png; part
echo "== a click on its line"; hand.sh click 700 ${LINE:-480}; sleep 1.5; hand.sh shot $P/4.png; part
echo "== the digit"; hand.sh digit $DIGIT; sleep 3; hand.sh shot $P/5.png; part; kill $SP $VP; pkill -f 'probe.p[y] browser'

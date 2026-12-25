#!/bin/bash
# Hyprland with a scale of 1: a clicked link and a quiet one, with room below the pointer.
export HYPRLAND_INSTANCE_SIGNATURE=$(ls $XDG_RUNTIME_DIR/hypr | head -1); O=$(hyprctl monitors | awk '/^Monitor/{print $2; exit}'); wlr-randr --output $O --scale 1; sleep 1; hyprctl monitors | grep -A1 '^Monitor\|scale'
A=$HOME/.local/share/applications; P=$T/pics; mkdir -p $A $P; export VIARETO_DATA_DIR=$T/data2; mkdir -p $VIARETO_DATA_DIR; echo '{"welcomed":true}' > $VIARETO_DATA_DIR/memory.json
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > $VIARETO_DATA_DIR/settings.json; V=/opt/viareto/viareto; L=$T/probe.log; : > $L
state() { hyprctl clients | grep 'class:\|fullscreen:\|focusHistory' | tr -s '\t\n' ' '; echo; hyprctl layers | grep namespace; }
part() { echo "   log:"; sed 's/^/      /' $L; : > $L; }
WAYLAND_DEBUG=1 $V --resident >$T/v2.log 2>&1 & VP=$!; sleep 4
for n in 1 2; do echo "== clicked link $n"; probe.py sender https://a.example/$n >/dev/null 2>&1 & SP=$!; sleep 3; hand.sh click 700 300; sleep 2; state; hand.sh shot $P/h$n.png; hand.sh digit $DIGIT; sleep 3; state; part; kill $SP; sleep 1; done
echo "== quiet"; probe.py sender https://a.example/ >/dev/null 2>&1 & SP=$!; sleep 3; hand.sh move 700 300; $V --open-link https://a.example/q; sleep 2; hand.sh digit 2; sleep 0.5; state; hand.sh shot $P/h3.png; part
echo "== a click on the line"; hand.sh click 700 ${LINE:-536}; sleep 1.5; hand.sh shot $P/h4.png; part; echo "== the digit"; hand.sh digit $DIGIT; sleep 3; hand.sh shot $P/h5.png; state; part; kill $SP $VP
grep -a 'keyboard_interactivity\|wl_keyboard#[0-9]*.\(enter\|leave\)' $T/v2.log | sed 's/{Default Queue}//' | cut -c1-130

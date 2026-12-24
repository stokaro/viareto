#!/bin/bash
# Which keys and which place of the pointer a new surface learns. Runs in in.sh.
mkdir -p $T/pics; L=$T/probe.log; (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -s 90000 >/dev/null 2>&1 &); sleep 1; hand.sh click 700 500
hold() { (WAYLAND_DISPLAY=$([ "$HOW" = drm ] && echo $WAYLAND_DISPLAY || echo wayland-1) wtype -M ctrl -s 2500 -m ctrl >/dev/null 2>&1 &); sleep 0.6; }
probe.py sender https://a.example/a >/dev/null 2>&1 & S=$!; sleep 4
for what in "window" "layer" "layer all"; do echo "== $what"; : > $L; hold; probe.py $what >/dev/null 2>&1 & sleep 1.8; hand.sh shot "$T/pics/${what// /-}.png"; hand.sh click 640 420 >/dev/null; sleep 3.4; grep -v 'key Control\|supported' $L; done; kill $S

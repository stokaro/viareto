#!/bin/bash
# The windows of Viareto with the real settings of the system for more contrast and less motion.
sw_vers -productVersion; mkdir -p pics; export VIARETO_TEST_SCREEN=1
cat > ask.swift <<'E'
import AppKit
let w = NSWorkspace.shared
print("contrast \(w.accessibilityDisplayShouldIncreaseContrast) motion \(w.accessibilityDisplayShouldReduceMotion) transparency \(w.accessibilityDisplayShouldReduceTransparency) color \(w.accessibilityDisplayShouldDifferentiateWithoutColor)")
E
swift ask.swift
for k in increaseContrast reduceMotion reduceTransparency differentiateWithoutColor; do defaults write com.apple.universalaccess $k -bool true; sudo defaults write /Library/Preferences/com.apple.universalaccess $k -bool true; done
killall cfprefsd; sleep 3; swift ask.swift
defaults read com.apple.universalaccess 2>&1 | head -20
cargo xtask gui-capture 2>&1 | tail -4; cp -r target/gui-capture pics/contrast
exit 0

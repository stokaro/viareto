#!/bin/bash
# The Tab key after a change of the page, with both settings of the system for the keyboard.
sw_vers -productVersion; mkdir -p pics; export VIARETO_TEST_SCREEN=1
cargo test -q -p viareto-platform-macos --all-features --test shell --no-run 2>&1 | grep '^error' -A9
for mode in 0 2; do defaults write -g AppleKeyboardUIMode -int $mode; echo "== keyboard mode $mode"; cargo test -q -p viareto-platform-macos --all-features --test shell 2>&1 | grep -E 'initial|after|root|tab |before|^error|panicked|tab_goes|skipped' -A1 | grep -v '^--' ; done
exit 0

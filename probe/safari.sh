#!/bin/bash
# What Safari's menus look like to a program, without and with profiles.
sw_vers; mkdir -p pics; swiftc -O probe/saf.swift -o saf 2>&1 | grep error; csrutil status
defaults read /Applications/Safari.app/Contents/Info CFBundleShortVersionString
pic() { screencapture -x pics/$1.png; }
open -a Safari https://example.com/start; sleep 12; pic 1-start
echo "== windows"; ./saf wins
echo "== File menu"; ./saf menu 2
echo "== settings"; osascript -e 'tell application "System Events" to tell process "Safari" to keystroke "," using command down'; sleep 4; pic 2-settings; ./saf tree 5
./saf press Profiles; sleep 3; pic 3-profiles; ./saf tree 9 | head -120
./saf press "Start Using Profiles"; sleep 3; pic 4-started; ./saf tree 12 | head -160
exit 0

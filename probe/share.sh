#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
swiftc -o share probe/share.swift 2>&1 | grep error
mkdir -p Sharer.app/Contents/MacOS; cp share Sharer.app/Contents/MacOS/share; printf '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>CFBundleExecutable</key><string>share</string><key>CFBundleIdentifier</key><string>com.example.sharer</string><key>CFBundleName</key><string>Sharer</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' > Sharer.app/Contents/Info.plist; codesign --force --sign - Sharer.app; SH=$PWD/Sharer.app/Contents/MacOS/share
log=$PWD/links.txt; fake="/Applications/Viareto Test Browser.app"; register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
printf 'on open location link\n do shell script "echo " & quoted form of link & " >> %s"\nend open location\n' "'$log'" > fake.applescript
osacompile -s -o "$fake" fake.applescript; plutil -replace CFBundleIdentifier -string com.example.fake "$fake/Contents/Info.plist"; plutil -replace LSUIElement -bool true "$fake/Contents/Info.plist"; plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$fake/Contents/Info.plist"; codesign --force --sign - "$fake"; "$register" -f "$fake"
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; echo '{"welcomed":true}' > "$D/memory.json"
echo '{"schema_version":1,"primary":{"type":"app","app":"com.example.fake"},"links":{"expand":false},"history":{"keep":true}}' > "$D/settings.json"
ditto target/bundle/Viareto.app /Applications/Viareto.app; "$register" -f /Applications/Viareto.app
/Applications/Viareto.app/Contents/MacOS/viareto-cli primary set --app com.example.fake; /Applications/Viareto.app/Contents/MacOS/viareto-cli primary
A=/Applications/Viareto.app/Contents/PlugIns/ViaretoShare.appex
see() { echo "-- $1"; pluginkit -m -v -i com.stokaro.viareto.share; pluginkit -m -v -i com.stokaro.viareto.safari; }
open -g /Applications/Viareto.app; sleep 5; see "started"; pkill -x viareto; sleep 1
echo "== list"; $SH list https://a.example/ | grep -i viareto; pluginkit -e use -i com.stokaro.viareto.share; sleep 2; echo "== list, turned on"; $SH list https://a.example/ | grep -i viareto
sudo log stream --style compact --predicate 'process == "viareto-share" OR (process == "pkd" AND eventMessage CONTAINS "viareto") OR (subsystem == "com.apple.sharing" AND eventMessage CONTAINS[c] "viareto")' > pics/system.log 2>&1 & STREAM=$!
sleep 2; echo "== share while Viareto does not run"; $SH send 'https://a.example/one?x=1&y=+#part' & P=$!; for i in $(seq 10 16); do screencapture -x pics/s$i.png; done; wait $P; sleep 6; cat "$log"; pgrep -fl viareto
echo "== share two"; $SH send https://a.example/two https://b.example/three; sleep 5; cat "$log"
echo "== history"; cat "$D/history.json" | head -c 1500; echo; /Applications/Viareto.app/Contents/MacOS/viareto-cli history 2>/dev/null | head
$SH menu https://a.example/ & P=$!; sleep 5; screencapture -x pics/menu.png; wait $P
sudo kill $STREAM; grep -v 'share\[.*CoreUI\|AppKit:' pics/system.log | cut -c1-260 | head -60
ls ~/Library/Logs/DiagnosticReports | head; cp ~/Library/Logs/DiagnosticReports/* pics/ 2>/dev/null
echo "== Safari"; mkdir -p web; echo '<title>Gold page</title><h1>A page</h1>' > web/gold.html; (cd web && exec python3 -m http.server 8125 >/dev/null 2>&1) & W=$!
Y=383; [ "$(sw_vers -productVersion | cut -d. -f1)" = 26 ] && Y=433
: > "$log"
open -a Safari http://localhost:8125/gold.html; sleep 12
lim 40 osascript -e 'tell application "System Events" to tell process "Safari"' -e 'set frontmost to true' -e 'click menu item "Share…" of menu 1 of menu bar item "File" of menu bar 1' -e 'end tell' & P=$!; sleep 5; lim 20 screencapture -x pics/safari.png; $SH click 449 $Y; sleep 0.4; screencapture -x pics/safari1.png; sleep 0.6; screencapture -x pics/safari2.png; sleep 5; screencapture -x pics/safari3.png; kill $P 2>/dev/null; cat "$log"; : > "$log"
echo "== Chrome"; open -a "Google Chrome" --args --use-mock-keychain --password-store=basic --no-first-run --no-default-browser-check http://localhost:8125/gold.html?chrome=1; sleep 12; screencapture -x pics/chrome.png
lim 40 osascript -e 'tell application "System Events" to tell process "Google Chrome"' -e 'set frontmost to true' -e 'click menu item "Share" of menu 1 of menu bar item "File" of menu bar 1' -e 'delay 2' -e 'get name of menu items of menu 1 of menu item "Share" of menu 1 of menu bar item "File" of menu bar 1' -e 'end tell'
screencapture -x pics/chrome1.png
lim 40 osascript -e 'tell application "System Events" to tell process "Google Chrome" to click menu item "Viareto" of menu 1 of menu item "Share" of menu 1 of menu bar item "File" of menu bar 1'; sleep 6; screencapture -x pics/chrome2.png; cat "$log"
plutil -p "$D/history.json" 2>/dev/null | head -5; head -c 1300 "$D/history.json"
kill $W
find ~/Library -iname '*viareto*' -prune 2>/dev/null
true

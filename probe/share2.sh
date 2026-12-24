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
pluginkit -e use -i com.stokaro.viareto.share; sleep 2
cat > a.js <<'J'
function run([link, how]) {
    ObjC.import("AppKit");
    const app = $.NSApplication.sharedApplication;
    if (how === "window") app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
    const service = $.NSSharingService.sharingServiceNamed("com.stokaro.viareto.share");
    if (service.isNil()) throw new Error("the share menu does not have it");
    const items = $.NSArray.arrayWithObject($.NSURL.URLWithString(link));
    if (how === "timer") { delay(1); }
    service.performWithItems(items);
    if (how === "app") { $.NSTimer.scheduledTimerWithTimeIntervalRepeatsBlock(8, false, () => app.terminate(null)); app.run; }
    else $.NSRunLoop.currentRunLoop.runUntilDate($.NSDate.dateWithTimeIntervalSinceNow(8));
    return "done " + service.canPerformWithItems(items);
}
J
for how in loop window timer app; do echo "== $how"; lim 30 osascript -l JavaScript a.js https://a.example/$how $how; sleep 2; cat "$log"; : > "$log"; done
V=/Applications/Viareto.app/Contents/MacOS/viareto-cli
echo "== the picker"; $V primary set --prompt; $SH send https://a.example/ask & P=$!; sleep 6; lim 20 screencapture -x pics/ask.png; lim 20 osascript -e 'tell application "System Events" to keystroke "1"'; sleep 4; lim 20 screencapture -x pics/ask1.png; wait $P; cat "$log"; : > "$log"; $V primary set --app com.example.fake
mkdir -p web; echo '<title>Gold page</title><h1>A page</h1>' > web/gold.html; (cd web && exec python3 -m http.server 8125 >/dev/null 2>&1) & W=$!
echo "== Chrome"; "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --use-mock-keychain --password-store=basic --no-first-run --no-default-browser-check --user-data-dir=$PWD/chrome http://localhost:8125/gold.html?chrome=1 >/dev/null 2>&1 & C=$!; sleep 15; lim 20 screencapture -x pics/chrome.png
lim 40 osascript -e 'tell application "System Events" to tell process "Google Chrome"' -e 'set frontmost to true' -e 'click menu bar item "File" of menu bar 1' -e 'delay 1' -e 'click menu item "Share" of menu 1 of menu bar item "File" of menu bar 1' -e 'delay 2' -e 'get name of menu items of menu 1 of menu item "Share" of menu 1 of menu bar item "File" of menu bar 1' -e 'end tell'
lim 20 screencapture -x pics/chrome1.png
lim 40 osascript -e 'tell application "System Events" to tell process "Google Chrome" to click menu item "Viareto" of menu 1 of menu item "Share" of menu 1 of menu bar item "File" of menu bar 1'; sleep 6; lim 20 screencapture -x pics/chrome2.png; cat "$log"
kill $C $W; head -c 700 "$D/history.json"
true

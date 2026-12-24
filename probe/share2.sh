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
V=/Applications/Viareto.app/Contents/MacOS/viareto-cli; export HOLD=1
sed -i '' 's/"rules":\[\]//' "$D/settings.json"
$V primary set --prompt; open -g /Applications/Viareto.app; sleep 4
F=/Applications/Firefox.app; ask() { echo "== $1"; $SH $2 "$3" & P=$!; sleep 7; lim 20 screencapture -x pics/$1.png; lim 20 osascript -e 'tell application "System Events" to get name of first process whose frontmost is true' -e 'tell application "System Events" to keystroke "5"'; sleep 6; lim 20 screencapture -x pics/$1-after.png; wait $P; grep -o '"link": .*\|"browser": .*' "$D/history.json" | head -2; pkill -x Safari; sleep 2; }
ask click front https://a.example/click
ask share send https://a.example/share
ask share-again send https://a.example/again
ask click-again front https://a.example/click-again
true

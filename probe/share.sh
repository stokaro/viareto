#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; sw_vers -productVersion
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
swiftc -o share probe/share.swift 2>&1 | grep error
log=$PWD/links.txt; fake="/Applications/Viareto Test Browser.app"; register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
printf 'on open location link\n do shell script "echo " & quoted form of link & " >> %s"\nend open location\n' "'$log'" > fake.applescript
osacompile -s -o "$fake" fake.applescript; plutil -replace CFBundleIdentifier -string com.example.fake "$fake/Contents/Info.plist"; plutil -replace LSUIElement -bool true "$fake/Contents/Info.plist"; plutil -replace CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$fake/Contents/Info.plist"; codesign --force --sign - "$fake"; "$register" -f "$fake"
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; echo '{"welcomed":true}' > "$D/memory.json"
echo '{"schema_version":1,"primary":{"type":"app","app":"com.example.fake"},"links":{"expand":false},"history":{"keep":true}}' > "$D/settings.json"
ditto target/bundle/Viareto.app /Applications/Viareto.app; "$register" -f /Applications/Viareto.app
/Applications/Viareto.app/Contents/MacOS/viareto-cli primary set --app com.example.fake; /Applications/Viareto.app/Contents/MacOS/viareto-cli primary
for i in 1 2 3 4 5 6; do pluginkit -m -v -i com.stokaro.viareto.share | grep . && break; sleep 3; done; pluginkit -m -v -p com.apple.share-services | head -20
echo "== list"; ./share list https://a.example/; pluginkit -e use -i com.stokaro.viareto.share; sleep 2; echo "== list, turned on"; ./share list https://a.example/
sudo log stream --style compact --predicate 'process == "viareto-share" OR (process == "pkd" AND eventMessage CONTAINS "viareto") OR (subsystem == "com.apple.sharing" AND eventMessage CONTAINS[c] "viareto") OR (process == "share")' > pics/system.log 2>&1 & STREAM=$!
sleep 2; echo "== share while Viareto does not run"; ./share send 'https://a.example/one?x=1&y=+#part' & P=$!; sleep 5; screencapture -x pics/sending.png; wait $P; sleep 6; cat "$log"; pgrep -fl viareto
echo "== share two"; ./share send https://a.example/two https://b.example/three; sleep 5; cat "$log"
echo "== history"; cat "$D/history.json" | head -c 1500; echo; /Applications/Viareto.app/Contents/MacOS/viareto-cli history 2>/dev/null | head
./share menu https://a.example/ & P=$!; sleep 5; screencapture -x pics/menu.png; wait $P
sudo kill $STREAM; grep -v 'share\[.*CoreUI\|AppKit:' pics/system.log | cut -c1-260 | head -60
ls ~/Library/Logs/DiagnosticReports | head; cp ~/Library/Logs/DiagnosticReports/* pics/ 2>/dev/null
find ~/Library -iname '*viareto*' -prune 2>/dev/null
true

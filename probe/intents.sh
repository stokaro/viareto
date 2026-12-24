#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion; xcodebuild -version; ls -d /Applications/Xcode*; echo "variant $VARIANT"
n=0; shot() { n=$((n+1)); lim 20 screencapture -x pics/$(printf %02d $n)-$1.png; }
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
mkdir -p int; cp probe/intents.Try.swift int/Try.swift; cp probe/intents.protocols.json int/protocols.json; cp probe/intents.build.sh int/build.sh
cat > sbpl.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/>
<key>com.apple.security.temporary-exception.sbpl</key><array><string>(allow network-outbound (home-subpath "/Library/Application Support/Viareto/run"))</string></array>
</dict></plist>
P
cat > both.plist <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>com.apple.security.app-sandbox</key><true/>
<key>com.apple.security.temporary-exception.sbpl</key><array><string>(allow network-outbound (home-subpath "/Library/Application Support/Viareto/run"))</string></array>
<key>com.apple.security.temporary-exception.files.home-relative-path.read-write</key><array><string>/Library/Application Support/Viareto/run/</string></array>
</dict></plist>
P
R=$PWD/$VARIANT.plist
bash int/build.sh $PWD/ViaretoShortcuts.appex $R 2>&1 | tail -12 || exit 1
APP=/Applications/Viareto.app; ditto target/bundle/Viareto.app $APP; mkdir -p $APP/Contents/Extensions; ditto ViaretoShortcuts.appex $APP/Contents/Extensions/ViaretoShortcuts.appex
codesign --force --sign - $APP; codesign --verify --deep --strict -v $APP 2>&1 | tail -3
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D/run"; echo '{"welcomed":true}' > "$D/memory.json"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
"$register" -f $APP; open -g $APP; sleep 6; ls "$D" "$D/run"
"$register" -dump | grep -B2 -A12 'viareto.shortcuts' | head -40; pluginkit -m -v -A 2>/dev/null | grep -i viareto
cat > serve.py <<'P'
import os, socket, sys
p = os.path.expanduser("~/Library/Application Support/Viareto/run/try.sock")
s = socket.socket(socket.AF_UNIX); s.bind(p); s.listen(5)
while True:
    c, _ = s.accept(); print("got", c.recv(1000), flush=True); c.sendall(b"Safari from the socket"); c.close()
P
python3 serve.py > served.txt 2>&1 & V=$!
sudo log stream --style compact --predicate 'eventMessage CONTAINS[c] "viareto" AND NOT process == "runningboardd"' > pics/system.log 2>&1 & L=$!
open "shortcuts://create-shortcut"; sleep 12; shot create
lim 30 osascript -e 'tell application "System Events" to tell process "Shortcuts" to get {role, description, value} of every text field of entire contents of window 1' 2>&1 | cut -c1-600
lim 20 osascript -e 'tell application "System Events" to tell process "Shortcuts" to set frontmost to true' -e 'delay 1' -e 'tell application "System Events" to keystroke "f" using {command down}'; sleep 2; shot find
lim 20 osascript -e 'tell application "System Events" to keystroke "Viareto"'; sleep 5; shot search
lim 20 osascript -e 'tell application "System Events" to keystroke return'; sleep 3; shot added
lim 20 osascript -e 'tell application "Shortcuts" to quit'; sleep 5
cat > fill.py <<'P'
import json, os, plistlib, sqlite3, sys, uuid
db = os.path.expanduser("~/Library/Shortcuts/Shortcuts.sqlite"); c = sqlite3.connect(db, timeout=20)
def own(name, **more): return {"WFWorkflowActionIdentifier": "com.stokaro.viareto." + name, "WFWorkflowActionParameters": {"AppIntentDescriptor": {"AppIntentIdentifier": name, "BundleIdentifier": "com.stokaro.viareto", "Name": "Viareto", "TeamIdentifier": "0000000000"}, "UUID": str(uuid.uuid4()).upper(), **more}}
def out(action, name): return {"Value": {"string": "\ufffc", "attachmentsByRange": {"{0, 1}": {"OutputUUID": action["WFWorkflowActionParameters"]["UUID"], "Type": "ActionOutput", "OutputName": name}}}, "WFSerializationType": "WFTextTokenString"}
def stop(action, name): return {"WFWorkflowActionIdentifier": "is.workflow.actions.output", "WFWorkflowActionParameters": {"WFOutput": out(action, name)}}
def entity(id, name): return {"identifier": id, "title": {"key": name}, "subtitle": {"key": ""}}
what = sys.argv[1]
if what == "get": a = own("GetPrimary"); actions = [a, stop(a, "Result")]
if what == "open": actions = [own("OpenLinks", links=["https://a.example/one", "https://a.example/two"], browser=entity("com.apple.Safari", "Safari"), background=True)]
if what == "filter": actions = [own("PrimaryDuringFocus", browser=entity("com.google.Chrome", "Google Chrome"))]
if what in ("on", "off"): actions = [{"WFWorkflowActionIdentifier": "is.workflow.actions.dnd.set", "WFWorkflowActionParameters": {"Enabled": int(what == "on"), "UUID": str(uuid.uuid4()).upper(), "FocusModes": {"DisplayString": "Do Not Disturb", "Identifier": "com.apple.donotdisturb.mode.default"}, "AssertionType": "Turned Off"}}]
pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
c.execute("update ZSHORTCUT set ZACTIONCOUNT=? where Z_PK=?", (len(actions), pk))
c.execute("update ZSHORTCUTACTIONS set ZDATA=? where ZSHORTCUT=?", (plistlib.dumps(actions, fmt=plistlib.FMT_BINARY), pk)); c.commit()
P
NAME=$(shortcuts list | head -1)
cat > click.swift <<'SW'
import CoreGraphics
import Foundation
let b = CGDisplayBounds(CGMainDisplayID()); let a = CommandLine.arguments.dropFirst().compactMap { Double($0) }
let at = CGPoint(x: b.width * a[0], y: b.height * a[1]); print("click \(at) of \(b.size)")
for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap); usleep(150000) }
SW
swiftc -o click click.swift 2>&1 | grep error
case $(sw_vers -productVersion) in 15*) AT="0.653 0.33";; *) AT="0.60 0.305";; esac
go() { python3 fill.py $1; echo "== $1"; rm -f out.txt; lim 60 shortcuts run "$NAME" --output-path out.txt & P=$!; for i in 1 2 3 4 5; do sleep 4; kill -0 $P 2>/dev/null || break; shot $1-asks; ./click $AT; [ $1 = filter ] && { sleep 1; ./click ${AT% *} 0.328; }; done; wait $P; echo "exit $?"; [ -e out.txt ] && { cat out.txt; echo; }; }
go get; echo "served: $(cat served.txt)"
kill $V; rm -f "$D/run/try.sock"; pkill -x viareto; sleep 2; go get; sleep 3; pgrep -lx viareto
go open; go filter; go on; sleep 4; shot on; go off; sleep 4
kill $L; grep -a 'viareto-shortcuts: ' pics/system.log | cut -c1-300
cp ~/Library/Logs/DiagnosticReports/*hortcuts* pics/ 2>/dev/null; ls pics | grep ips; echo "== refused"; grep -a -i 'deny\|must be sandboxed\|not sandboxed\|violat' pics/system.log | cut -c1-300 | head
true

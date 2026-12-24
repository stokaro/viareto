#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1; set -- full
mkdir -p pics; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion; xcodebuild -version
n=0; shot() { n=$((n+1)); lim 20 screencapture -x pics/$(printf %02d $n)-$1.png; }
defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false; killall WindowManager 2>/dev/null
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
APP=/Applications/Viareto.app; ditto target/bundle/Viareto.app $APP; CLI=$APP/Contents/MacOS/viareto-cli
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; echo '{"welcomed":true,"settings_page":"browsers"}' > "$D/memory.json"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
log=$PWD/links.txt; : > "$log"; fake="/Applications/Viareto Test Browser.app"
printf 'on run\n do shell script "echo started >> %s"\nend run\non open location link\n do shell script "echo " & quoted form of link & " >> %s"\nend open location\n' "'$log'" "'$log'" > fake.applescript
osacompile -s -o "$fake" fake.applescript; plutil -replace CFBundleIdentifier -string com.example.fake "$fake/Contents/Info.plist"; plutil -replace LSUIElement -bool true "$fake/Contents/Info.plist"
plutil -insert CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$fake/Contents/Info.plist"
plutil -insert CFBundleDocumentTypes -json '[{"CFBundleTypeName":"Page","CFBundleTypeRole":"Viewer","LSItemContentTypes":["public.html"]}]' "$fake/Contents/Info.plist"
codesign --force --sign - "$fake" 2>&1; "$register" -f "$fake" $APP
echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.example.fake"},"links":{"expand":false},"history":{"keep":true}}' > "$D/settings.json"
open -g $APP; sleep 5; $CLI browsers --json | python3 -c 'import json,sys; [print(c["shown"], c["name"], c["target"]) for c in json.load(sys.stdin)["choices"]]'
sudo log stream --style compact --predicate 'eventMessage CONTAINS[c] "viareto" AND NOT process == "runningboardd"' > pics/system.log 2>&1 & L=$!
front() { lim 20 osascript -e "tell application \"System Events\" to tell process \"$1\" to set frontmost to true"; sleep 1; }
open "shortcuts://create-shortcut"; sleep 12; front Shortcuts; lim 20 osascript -e 'tell application "System Events" to keystroke "f" using {command down}'; sleep 1
lim 20 osascript -e 'tell application "System Events" to keystroke "Viareto"'; sleep 5; shot list
lim 20 osascript -e 'tell application "System Events" to keystroke return'; sleep 3; lim 20 osascript -e 'tell application "Shortcuts" to quit'; sleep 5
cat > fill.py <<'P'
import os, plistlib, sqlite3, sys, uuid
db = os.path.expanduser("~/Library/Shortcuts/Shortcuts.sqlite"); c = sqlite3.connect(db, timeout=20)
new = lambda: str(uuid.uuid4()).upper()
def own(name, **more): return {"WFWorkflowActionIdentifier": "com.stokaro.viareto." + name, "WFWorkflowActionParameters": {"AppIntentDescriptor": {"AppIntentIdentifier": name, "BundleIdentifier": "com.stokaro.viareto", "Name": "Viareto", "TeamIdentifier": "0000000000"}, "UUID": new(), **more}}
def one(action, name, part=None):
    v = {"OutputUUID": action["WFWorkflowActionParameters"]["UUID"], "Type": "ActionOutput", "OutputName": name}
    if part: v["Aggrandizements"] = [{"Type": "WFPropertyVariableAggrandizement", "PropertyName": part}]
    return v
def value(v): return {"Value": v, "WFSerializationType": "WFTextTokenAttachment"}
def stop(*values):
    text = "\n".join("\ufffc" for _ in values)
    return {"WFWorkflowActionIdentifier": "is.workflow.actions.output", "WFWorkflowActionParameters": {"WFOutput": {"Value": {"string": text, "attachmentsByRange": {"{%d, 1}" % (2 * i): v for i, v in enumerate(values)}}, "WFSerializationType": "WFTextTokenString"}}}
def entity(id):
    try: known = plistlib.load(open("entity.plist", "rb"))
    except FileNotFoundError: return id
    def put(v):
        if isinstance(v, dict): return {k: put(x) for k, x in v.items()}
        if isinstance(v, list): return [put(x) for x in v]
        if v in ("org.mozilla.firefox", "Firefox"): return id
        return v.replace("org.mozilla.firefox", id) if isinstance(v, str) else v
    return put(known)
def dnd(on): return {"WFWorkflowActionIdentifier": "is.workflow.actions.dnd.set", "WFWorkflowActionParameters": {"Enabled": int(on), "UUID": new(), "FocusModes": {"DisplayString": "Do Not Disturb", "Identifier": "com.apple.donotdisturb.mode.default"}, "AssertionType": "Turned Off"}}
if sys.argv[1] == "browser":
    pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
    v = plistlib.loads(c.execute("select ZDATA from ZSHORTCUTACTIONS where ZSHORTCUT=?", (pk,)).fetchone()[0])
    print("chain", v)
    v[-1]["WFWorkflowActionParameters"]["browser"] = "com.example.fake"
    c.execute("update ZSHORTCUTACTIONS set ZDATA=? where ZSHORTCUT=?", (plistlib.dumps(v, fmt=plistlib.FMT_BINARY), pk)); c.commit(); sys.exit()
if sys.argv[1] == "learn":
    pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
    v = plistlib.loads(c.execute("select ZDATA from ZSHORTCUTACTIONS where ZSHORTCUT=?", (pk,)).fetchone()[0])[0]["WFWorkflowActionParameters"].get("browser")
    print("learned", v)
    print("whole", plistlib.loads(c.execute("select ZDATA from ZSHORTCUTACTIONS where ZSHORTCUT=?", (pk,)).fetchone()[0]))
    if "firefox" in str(v): plistlib.dump(v, open("entity.plist", "wb"))
    sys.exit()
what, *rest = sys.argv[1:]; links = ["https://a.example/one?x=1&utm_source=mail", "https://a.example/two"]
def with_answer(a, *parts): return [a, stop(*([one(a, "Result", p) for p in parts] or [one(a, "Result")]))]
actions = {
 "get": lambda: with_answer(own("GetPrimaryBrowser"), "name", "identifier"),
 "get2": lambda: with_answer(own("GetAlternativeBrowser")),
 "set": lambda: [own("SetPrimaryBrowser", browser=entity(rest[0]))],
 "set2": lambda: [own("SetAlternativeBrowser", browser=entity(rest[0]))],
 "open": lambda: [own("OpenLinks", links=links, browser=entity(rest[0]), background=len(rest) > 1)],
 "openprimary": lambda: (lambda a: [a, own("OpenLinks", links=links, browser={"Value": {"string": "\ufffc", "attachmentsByRange": {"{0, 1}": one(a, "Browser")}}, "WFSerializationType": "WFTextTokenString"})])(own("GetPrimaryBrowser")),
 "start": lambda: [own("StartPrimaryBrowser")], "start2": lambda: [own("StartAlternativeBrowser")],
 "startthis": lambda: [own("StartBrowser", browser=entity(rest[0]))],
 "clean": lambda: (lambda a: [a, own("OpenLinks", links=[value(one(a, "Links"))], browser=entity("com.example.fake"))])(own("CleanLinks", links=links)),
 "clean1": lambda: (lambda a: [a, own("OpenLinks", links=value(one(a, "Links")), browser=entity("com.example.fake"))])(own("CleanLinks", links=links)),
 "cleanonly": lambda: [own("CleanLinks", links=links)],
 "url": lambda: (lambda u: [u, own("OpenLinks", links=value(one(u, "URL")), browser="com.example.fake")])({"WFWorkflowActionIdentifier": "is.workflow.actions.url", "WFWorkflowActionParameters": {"UUID": new(), "WFURLActionURL": links}}),
 "text": lambda: (lambda u: [u, own("OpenLinks", links=value(one(u, "Text")), browser="com.example.fake")])({"WFWorkflowActionIdentifier": "is.workflow.actions.gettext", "WFWorkflowActionParameters": {"UUID": new(), "WFTextActionText": " https://a.example/x \n\nhttps://a.example/y"}}),
 "wa": lambda: [own("OpenLinks", links=["https://b.example/?text=Hi%0Ahttps://a.example/z"], browser="com.example.fake")],
 "input": lambda: [own("OpenLinks", links=value({"Type": "ExtensionInput"}), browser="com.example.fake")],
 "contextlink": lambda: (lambda a: [a, own("OpenLinks", links=value(one(a, "Link from a Rule", "link")), browser=entity("com.example.fake"))])(own("ReadContext", file=value({"Type": "ExtensionInput"}))),
 "context": lambda: with_answer(own("ReadContext", file={"Value": {"Type": "ExtensionInput"}, "WFSerializationType": "WFTextTokenAttachment"}), "app", "keys", "rule", "opened", "channel", "background"),
 "filter": lambda: [own("PrimaryBrowserInFocus", browser=entity(rest[0]))],
 "on": lambda: [dnd(True)], "off": lambda: [dnd(False)],
}[what]()
pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
c.execute("update ZSHORTCUT set ZACTIONCOUNT=?, ZHASSHORTCUTINPUTVARIABLES=? where Z_PK=?", (len(actions), int(what.startswith("context") or what == "input"), pk))
c.execute("update ZSHORTCUTACTIONS set ZDATA=? where ZSHORTCUT=?", (plistlib.dumps(actions, fmt=plistlib.FMT_BINARY), pk)); c.commit()
P
cat > click.swift <<'SW'
import CoreGraphics
import Foundation
let b = CGDisplayBounds(CGMainDisplayID()); let a = CommandLine.arguments.dropFirst().compactMap { Double($0) }
let at = CGPoint(x: b.width * a[0], y: b.height * a[1])
for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap); usleep(150000) }
SW
swiftc -o click click.swift 2>&1 | grep error
case $(sw_vers -productVersion) in 15*) AT="0.653:0.33 0.653:0.353 0.697:0.335 0.637:0.627 0.80:0.565 0.638:0.528 0.638:0.528 0.705:0.543"; TOKEN="0.32 0.177"; ROW="0.226 0.34";; *) AT="0.60:0.305 0.60:0.328 0.631:0.625 0.631:0.592 0.631:0.493 0.631:0.723"; TOKEN="0.184 0.195"; ROW="0.097 0.319";; esac
key() { lim 20 osascript -e "tell application \"System Events\" to key code $1"; sleep 1; }
echo "== learn"; python3 fill.py open com.example.fake; open "shortcuts://open-shortcut?name=New%20Shortcut"; sleep 8; front Shortcuts; ./click $TOKEN; sleep 4; shot learn; lim 20 osascript -e 'tell application "System Events" to keystroke "Firefox"'; sleep 2; shot learn; key 36; sleep 2; shot learn; lim 20 osascript -e 'tell application "Shortcuts" to quit'; sleep 5; python3 fill.py learn
NAME=$(shortcuts list | head -1)
go() { [ $1 = as-it-is ] || python3 fill.py "$@"; echo "== $* $(date +%T)"; rm -rf out*; : > "$log"; lim 40 shortcuts run "$NAME" $INPUT --output-path out.txt & P=$!; for i in 1 2 3 4 5; do for s in 1 2 3; do sleep 1; kill -0 $P 2>/dev/null || break 2; done; shot $1-asks; for at in $AT; do ./click ${at%:*} ${at#*:}; done; done; wait $P; echo "exit $?"; for o in out*; do [ -e "$o" ] && { echo "[$o]"; cat "$o"; echo; }; done; rm -rf out*; sleep 2; cat "$log"; }
primary() { $CLI primary; }
if [ $1 = short ]; then sudo log config --mode "level:debug" --subsystem com.apple.appintents; sudo log config --mode "level:debug" --subsystem com.apple.shortcuts; go get; log stream --level debug --style compact --predicate 'process IN {"BackgroundShortcutRunner","linkd","viareto-shortcuts"} OR subsystem == "com.stokaro.viareto"' > pics/detail.log 2>&1 & M=$!; sleep 2; go set com.google.Chrome; primary; kill $M; go startthis com.example.fake; go clean; go clean1; go openprimary; INPUT="--input-path context.json"; echo '{"schema_version":1,"opened":1798128282505,"link":"https://a.example/x","arrived":"https://a.example/x?utm_source=1","channel":"click","source":null,"keys":[],"rule":{"id":"a","name":"Read later"},"background":true}' > context.json; go contextlink; kill $L; exit 0; fi
chain() { python3 fill.py $1; open "shortcuts://open-shortcut?name=New%20Shortcut"; sleep 8; front Shortcuts; lim 20 osascript -e 'tell application "System Events" to keystroke "f" using {command down}'; sleep 1; lim 20 osascript -e 'tell application "System Events" to keystroke "Open Links in a Browser"'; sleep 5; shot chain; key 36; sleep 3; shot chain; lim 20 osascript -e 'tell application "Shortcuts" to quit'; sleep 5; python3 fill.py browser; go as-it-is; }
echo "== chain"; chain cleanonly; go clean1; go url; go text; go wa
/usr/libexec/PlistBuddy -c 'Add :URL string https://a.example/from-file' page.webloc; INPUT="--input-path page.webloc"; go input; INPUT=
printf 'https://a.example/t1\nhttps://a.example/t2\n' > two.txt; INPUT="--input-path two.txt"; go input; INPUT=; exit 0
go get; go set com.google.Chrome; primary; go set private:com.google.Chrome; primary; go set picker; primary; go set com.example.fake; primary
go set2 com.apple.Safari; $CLI alternative; go get2
go open com.example.fake; go open com.example.fake background; go clean; go clean1; go openprimary; go open "Viareto Test Browser"
echo "== nothing runs"; pkill -x viareto; sleep 1; go get; pgrep -lx viareto; shot after-start
$CLI alternative set --app com.example.fake > /dev/null; pkill -f 'Viareto Test Browser'; go start; pkill -f 'Viareto Test Browser'; go start2; pkill -f 'Viareto Test Browser'; go startthis com.example.fake
lim 25 true; go open com.example.gone
echo '{"schema_version":1,"opened":1798128282505,"link":"https://a.example/x","arrived":"https://a.example/x?utm_source=1","channel":"click","source":{"id":"com.apple.mail","name":"Mail","confidence":"certain"},"keys":["shift","fn"],"rule":{"id":"a","name":"Read later"},"background":true}' > context.json
$CLI context context.json > /dev/null || echo "the file is wrong"; INPUT="--input-path context.json"; go context; go contextlink; INPUT=
echo '{}' > bad.json; INPUT="--input-path bad.json"; go context; INPUT=; shot bad
echo "== the Focus"; go filter com.google.Chrome; primary; go on; sleep 5; primary; grep -A9 '"focus"' "$D/settings.json"; shot focus-on; lim 20 osascript -e 'tell application "System Events" to tell process "viareto" to click menu bar item 1 of menu bar 2' & sleep 2; lim 20 osascript -e 'tell application "System Events" to tell process "viareto" to click (first menu item of menu 1 of menu bar item 1 of menu bar 2 whose name starts with "Settings")'; sleep 5; shot focus-window; lim 20 osascript -e 'tell application "System Events" to keystroke "w" using {command down}'
pkill -x viareto; sleep 1; open -g $APP; sleep 4; primary; go off; sleep 5; primary; grep -c '"focus"' "$D/settings.json"
go on; sleep 5; primary; pkill -x viareto; sleep 1; go off; sleep 12; primary; pgrep -lx viareto
python3 fill.py open com.example.fake; open "shortcuts://open-shortcut?name=New%20Shortcut"; sleep 6; front Shortcuts; shot editor; lim 20 osascript -e 'tell application "Shortcuts" to quit'
open "x-apple.systempreferences:com.apple.Focus-Settings.extension"; sleep 8; front "System Settings"
lim 40 osascript -e 'tell application "System Events" to tell process "System Settings" to get {role, name, description} of every UI element of entire contents of window 1' 2>&1 | cut -c1-500
shot settings; ./click 0.60 0.16; sleep 4; shot settings1; ./click 0.60 0.82; sleep 5; shot filter; ./click 0.595 0.38; sleep 3; shot filter-list; for i in 1 2 3 4 5 6 7 8; do lim 5 osascript -e 'tell application "System Events" to key code 121'; done; sleep 1; shot settings2
kill $L; grep -a 'viareto-shortcuts\[' pics/system.log | grep -i 'fail\|error\|deny' | cut -c1-300 | head
true

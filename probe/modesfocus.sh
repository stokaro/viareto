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
echo '{"schema_version":2,"primary":{"type":"browser","browser":"com.example.fake"},"links":{"expand":false},"history":{"keep":true},"modes":[{"id":"w","name":"Work","primary":{"type":"browser","browser":"com.google.Chrome"}},{"id":"h","name":"Home","primary":{"type":"browser","browser":"com.apple.Safari"}}],"rules":[{"id":"r","name":"At work","modes":["w"],"matchers":[{"type":"domain","values":["rule.example"]}],"target":{"type":"prompt"}}]}' > "$D/settings.json"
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
 "blank": lambda: [own("OpenLinks", links=[" "], browser="com.example.fake")],
 "blankclean": lambda: [own("CleanLinks", links=[" "])],
 "clean1": lambda: (lambda a: [a, own("OpenLinks", links=value(one(a, "Links")), browser=entity("com.example.fake"))])(own("CleanLinks", links=links)),
 "contextlink": lambda: (lambda a: [a, own("OpenLinks", links=value(one(a, "Link from a Rule", "link")), browser=entity("com.example.fake"))])(own("ReadContext", file=value({"Type": "ExtensionInput"}))),
 "context": lambda: with_answer(own("ReadContext", file={"Value": {"Type": "ExtensionInput"}, "WFSerializationType": "WFTextTokenAttachment"}), "app", "keys", "rule", "opened", "channel", "background"),
 "filter": lambda: [own("PrimaryBrowserInFocus", **dict(x.split("=", 1) for x in rest))],
 "on": lambda: [dnd(True)], "off": lambda: [dnd(False)],
}[what]()
pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
c.execute("update ZSHORTCUT set ZACTIONCOUNT=?, ZHASSHORTCUTINPUTVARIABLES=? where Z_PK=?", (len(actions), int(what.startswith("context")), pk))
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
state() { echo "  state:"; $CLI mode | sed 's/^/    /'; $CLI primary | sed 's/^/    /'; }
where() { : > "$log"; echo "  a link:"; open "https://a.example/$1"; sleep 4; sed 's/^/    /' "$log"; $CLI route --offline https://rule.example/ | tail -2 | sed 's/^/    /'; }
menu() { lim 20 osascript -e 'tell application "System Events" to tell process "viareto" to click menu bar item 1 of menu bar 2' & sleep 2; shot $1; key 53; }
$CLI default-browser | sed 's/^/  /'
echo "== before"; state; menu menu-before
echo "== the Focus with a mode"; go filter mode=w; state; go on; sleep 5; state; grep -A5 '"focus"' "$D/settings.json"; $CLI route --offline https://rule.example/ | tail -3; menu menu-focus
echo "== Viareto starts again"; pkill -x viareto; sleep 1; open -g $APP; sleep 4; state
echo "== the Focus ends"; go off; sleep 5; state; grep -c '"focus"' "$D/settings.json"
echo "== the user switches during it"; go on; sleep 5; $CLI mode set home; go off; sleep 5; state; $CLI mode reset > /dev/null
echo "== a mode and a browser"; go filter mode=h browser=com.google.Chrome; go on; sleep 5; state; go off; sleep 5; state
echo "== a mode that is gone"; go filter mode=gone; go on; sleep 5; state; go off; sleep 5; state
echo "== System Settings"; open "x-apple.systempreferences:com.apple.Focus-Settings.extension"; sleep 8; front "System Settings"; shot settings
./click 0.60 0.16; sleep 4; shot settings1; ./click 0.60 0.82; sleep 5; shot filter; ./click 0.595 0.38; sleep 3; shot filter-list; key 53; ./click 0.595 0.42; sleep 3; shot filter-list2; key 53; ./click 0.595 0.46; sleep 3; shot filter-list3; lim 9 osascript -e 'tell application "System Events" to keystroke "Work"'; sleep 1; key 36; sleep 3; shot filter-chosen
kill $L; grep -a 'viareto-shortcuts\[' pics/system.log | grep -i 'fail\|error\|deny' | cut -c1-300 | head
true

#!/bin/bash
# A rule that runs a real shortcut of the Shortcuts app.
sw_vers -productVersion; mkdir -p pics try; rm -f pics/none; T="$PWD/try"
cargo build -q -p viareto-cli 2>&1 | tail -3; CLI="$PWD/target/debug/viareto-cli"
n=0; shot() { n=$((n+1)); screencapture -x pics/$(printf %02d $n)-$1.png; }
echo "== list at the start"; time shortcuts list; echo "exit $?"
python3 - "$T/save.plist" <<'PY'
import plistlib, sys
def out(uuid, name): return {"Value": {"OutputUUID": uuid, "Type": "ActionOutput", "OutputName": name}, "WFSerializationType": "WFTextTokenAttachment"}
A, B = "11111111-1111-4111-8111-111111111111", "22222222-2222-4222-8222-222222222222"
plistlib.dump({
 "WFWorkflowClientVersion": "2302.0.4", "WFWorkflowMinimumClientVersion": 900, "WFWorkflowMinimumClientVersionString": "900",
 "WFWorkflowHasShortcutInputVariables": True, "WFWorkflowImportQuestions": [], "WFWorkflowTypes": [], "WFQuickActionSurfaces": [],
 "WFWorkflowIcon": {"WFWorkflowIconStartColor": 4282601983, "WFWorkflowIconGlyphNumber": 59511},
 "WFWorkflowInputContentItemClasses": ["WFGenericFileContentItem", "WFStringContentItem", "WFURLContentItem"], "WFWorkflowOutputContentItemClasses": [],
 "WFWorkflowActions": [
  {"WFWorkflowActionIdentifier": "is.workflow.actions.detect.dictionary", "WFWorkflowActionParameters": {"UUID": A, "WFInput": {"Value": {"Type": "ExtensionInput"}, "WFSerializationType": "WFTextTokenAttachment"}}},
  {"WFWorkflowActionIdentifier": "is.workflow.actions.getvalueforkey", "WFWorkflowActionParameters": {"UUID": B, "WFDictionaryKey": "link", "WFInput": out(A, "Dictionary")}},
  {"WFWorkflowActionIdentifier": "is.workflow.actions.setclipboard", "WFWorkflowActionParameters": {"WFInput": out(B, "Dictionary Value")}},
 ]}, open(sys.argv[1], "wb"), fmt=plistlib.FMT_BINARY)
PY
echo "== an empty shortcut"; open "shortcuts://create-shortcut"; sleep 15; shot create; shortcuts list
osascript -e 'tell application "Shortcuts" to quit'; sleep 5; shortcuts list
cat > "$T/fill.py" <<'PY'
import glob, os, plistlib, sqlite3, sys
db = os.path.expanduser("~/Library/Shortcuts/Shortcuts.sqlite"); print(glob.glob(os.path.dirname(db) + "/*"))
c = sqlite3.connect(db, timeout=20)
for t in ("ZSHORTCUT", "ZSHORTCUTACTIONS"): print(t, [r[1] for r in c.execute(f"pragma table_info({t})")])
for row in c.execute("select * from ZSHORTCUT"): print([x if not isinstance(x, bytes) else len(x) for x in row])
for row in c.execute("select * from ZSHORTCUTACTIONS"): print([x if not isinstance(x, bytes) else x[:60] for x in row])
actions = plistlib.dumps(plistlib.load(open(sys.argv[1], "rb"))["WFWorkflowActions"], fmt=plistlib.FMT_BINARY)
names = [r[1] for r in c.execute("pragma table_info(ZSHORTCUT)")]
pk, = c.execute("select max(Z_PK) from ZSHORTCUT where ZNAME is not null").fetchone()
sets = {"ZNAME": "Read Later", "ZACTIONCOUNT": 3, "ZHASSHORTCUTINPUTVARIABLES": 1, "ZWANTEDENCRYPTEDSCHEMAVERSION": None}
for k, v in sets.items():
    if k in names and v is not None: c.execute(f"update ZSHORTCUT set {k}=? where Z_PK=?", (v, pk))
c.execute("update ZSHORTCUTACTIONS set ZDATA=? where ZSHORTCUT=?", (actions, pk)); c.commit(); print("changed", c.total_changes)
PY
python3 "$T/fill.py" "$T/save.plist"; sleep 2; shortcuts list; echo "exit $?"
settings() { cat > "$T/settings.json" <<JSON
{"schema_version":1,"primary":{"type":"browser","browser":"com.apple.Safari"},"links":{"expand":false},"history":{"keep":true},"rules":[{"id":"a","name":"Save","matchers":[{"type":"domain","values":["save.example"]}],"target":{"type":"automation","run":"$1","confirmed":true}}]}
JSON
}
export VIARETO_DATA_DIR="$T"
echo before | pbcopy
NAME=$(shortcuts list | head -1); echo "== rule with the shortcut '$NAME'"; settings "$NAME"
try() { echo "-- $1"; shift; "$@" > "$T/said.txt" 2>&1 & P=$!; for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do sleep 1; kill -0 $P 2>/dev/null || break; done; if kill -0 $P 2>/dev/null; then echo "   waits"; shot waits; osascript -e 'tell application "System Events" to get {name, role description, value of every static text} of every window of (every process whose visible is true or background only is true)' 2>&1 | cut -c1-600; kill $P; wait $P 2>/dev/null; else wait $P; echo "   exit $? after about $i s"; fi; echo "   said: $(head -c 400 "$T/said.txt")"; echo "   clipboard: $(pbpaste)"; }
echo '{"link":"https://hand.example/"}' > "$T/hand.json"
cat > "$T/allow.applescript" <<'AS'
tell application "System Events"
  set said to ""
  repeat with p in (every process)
    if name of p contains "Shortcut" then
      repeat with w in (every window of p)
        repeat with e in (entire contents of w)
          try
            if role of e is "AXButton" then
              set said to said & (name of p) & ": " & (name of e) & linefeed
              if (name of e is "Always Allow") or (name of e is "Allow") then
                click e
                return said & "clicked"
              end if
            end if
          end try
        end repeat
      end repeat
    end if
  end repeat
  return said & "nothing"
end tell
AS
echo "-- the first run asks"; shortcuts run --input-path "$T/hand.json" -- "$NAME" > "$T/said.txt" 2>&1 & P=$!; for i in 1 2 3 4; do sleep 4; kill -0 $P 2>/dev/null || break; osascript "$T/allow.applescript"; done; sleep 2; kill -0 $P 2>/dev/null && { echo "   waits"; shot waits; kill $P; }; wait $P; echo "   exit $?; clipboard: $(pbpaste)"
try "again" shortcuts run --input-path "$T/hand.json" -- "$NAME"
try "no such" shortcuts run "No such shortcut"
time "$CLI" open 'https://save.example/$(touch%20x)?a=`id`&b=%22;1' ; echo "exit $?"; echo "clipboard: $(pbpaste)"
ls -la "${TMPDIR:-/tmp}" | grep viareto- ; shot ran
echo "== a shortcut that is not there"; settings "No such shortcut"; time "$CLI" open 'https://save.example/two' --json; echo "exit $?"
sleep 4; shot safari
echo "== a name like an option"; settings "--help"; "$CLI" open 'https://save.example/three'; echo "exit $?"
echo "== shortcuts run by hand"; shortcuts run "No such shortcut"; echo "exit $?"
exit 0

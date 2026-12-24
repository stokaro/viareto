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
cp "$T/save.plist" "$T/unsigned.shortcut"
for mode in anyone people-who-know-me; do echo "== sign $mode"; shortcuts sign --mode $mode --input "$T/unsigned.shortcut" --output "$T/Read Later.shortcut" 2>&1 | tail -4; [ -s "$T/Read Later.shortcut" ] && break; done
ls -la "$T"
echo "== import"; F="$T/Read Later.shortcut"; [ -s "$F" ] || F="$T/unsigned.shortcut"
open "$F"; sleep 15; shot import
osascript -e 'tell application "System Events" to get name of every window of (every process whose visible is true)' 2>&1 | cut -c1-300
osascript -e 'tell application "System Events" to key code 36'; sleep 5; shot after-return
osascript -e 'tell application "System Events" to tell process "Shortcuts" to get entire contents of window 1' 2>&1 | tr ',' '\n' | grep -i button | head -20
echo "== list"; shortcuts list; echo "exit $?"
osascript -e 'quit app "Shortcuts"'; sleep 2
settings() { cat > "$T/settings.json" <<JSON
{"schema_version":1,"primary":{"type":"browser","app":"com.apple.Safari"},"links":{"expand":false},"history":{"keep":true},"rules":[{"id":"a","name":"Save","matchers":[{"type":"domain","values":["save.example"]}],"target":{"type":"automation","run":"$1","confirmed":true}}]}
JSON
}
export VIARETO_DATA_DIR="$T"
echo before | pbcopy
NAME=$(shortcuts list | head -1); echo "== rule with the shortcut '$NAME'"; settings "$NAME"
time "$CLI" open 'https://save.example/$(touch%20x)?a=`id`&b=%22;1' ; echo "exit $?"; echo "clipboard: $(pbpaste)"
ls -la "${TMPDIR:-/tmp}" | grep viareto- ; shot ran
echo "== a shortcut that is not there"; settings "No such shortcut"; time "$CLI" open 'https://save.example/two' --json; echo "exit $?"
sleep 4; shot safari
echo "== a name like an option"; settings "--help"; "$CLI" open 'https://save.example/three'; echo "exit $?"
echo "== shortcuts run by hand"; shortcuts run "No such shortcut"; echo "exit $?"
exit 0

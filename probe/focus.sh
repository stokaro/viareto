#!/bin/bash
# Who has the keyboard after Escape in the picker.
sw_vers -productVersion; mkdir -p pics speed; cargo xtask bundle > /dev/null 2>&1 || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false}}' > speed/settings.json; echo '{"welcomed":true}' > speed/memory.json
/usr/bin/open -g --stderr "$PWD/speed/err.txt" --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
echo > speed/note.txt; /usr/bin/open -a TextEdit speed/note.txt; sleep 5
front() { osascript -e 'tell application "System Events" to name of first process whose frontmost is true'; }
windows() { osascript -e 'tell application "System Events" to count windows of process "Viareto"' 2>&1; }
note() { osascript -e 'tell application "System Events" to get value of text area 1 of scroll area 1 of window 1 of process "TextEdit"' 2>&1; }
key() { osascript -e "tell application \"System Events\" to $1"; sleep 0.8; }
key 'set frontmost of process "TextEdit" to true'; echo "  text at first: '$(note)'"
for n in 1 2 3; do
  /usr/bin/open -g -a "$PWD/target/bundle/Viareto.app" "https://a.example/$n"; sleep 2
  echo "  round $n: pickers $(windows), in front: $(front)"; [ $n = 1 ] && screencapture -x pics/focus.png
  key 'keystroke "7"'; echo "    a key without a meaning: text '$(note)', pickers $(windows)"
  key 'key code 53'; echo "    after Escape: pickers $(windows), in front: $(front)"
  key 'keystroke "x"'; echo "    typed: '$(note)'"
done
cat speed/err.txt; exit 0

#!/bin/bash
# Who has the keyboard after Escape in the picker.
sw_vers -productVersion; mkdir -p pics speed; cargo xtask bundle > /dev/null 2>&1 || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false}}' > speed/settings.json; echo '{"welcomed":true}' > speed/memory.json
/usr/bin/open -g --stderr "$PWD/speed/err.txt" --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
echo > speed/note.txt; /usr/bin/open -a TextEdit speed/note.txt; sleep 5
front() { osascript -e 'tell application "System Events" to name of first process whose frontmost is true'; }
windows() { osascript -e 'tell application "System Events" to count windows of process "Viareto"' 2>&1; }
for n in 1 2 3; do
  osascript -e 'tell application "TextEdit" to activate' -e 'tell application "TextEdit" to set text of document 1 to ""'; sleep 1
  /usr/bin/open -g -a "$PWD/target/bundle/Viareto.app" "https://a.example/$n"; sleep 2
  echo "  round $n: pickers $(windows), in front: $(front)"; [ $n = 1 ] && screencapture -x pics/focus.png
  osascript -e 'tell application "System Events" to keystroke "a"'; sleep 0.5; echo "    typed while it asks: '$(osascript -e 'tell application "TextEdit" to get text of document 1')', pickers $(windows)"
  osascript -e 'tell application "System Events" to key code 53'; sleep 1
  osascript -e 'tell application "System Events" to keystroke "x"'; sleep 1
  echo "    after Escape: pickers $(windows), in front: $(front), text: '$(osascript -e 'tell application "TextEdit" to get text of document 1')'"
done
cat speed/err.txt; exit 0

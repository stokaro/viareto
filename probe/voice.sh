#!/bin/bash
# What VoiceOver says in the windows of Viareto, from the pictures of its caption panel.
sw_vers -productVersion; mkdir -p pics speed; cargo xtask bundle > /dev/null 2>&1 || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > speed/settings.json; echo '{"welcomed":true}' > speed/memory.json
key() { osascript -e "tell application \"System Events\" to $1"; sleep ${2:-1.2}; }
n=0; shot() { n=$((n+1)); screencapture -x pics/$(printf %02d $n)-$1.png; }
/usr/bin/open -g --stderr "$PWD/speed/err.txt" --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter; sleep 8; shot start
ps -axo comm | grep -i voiceover | head -4
osascript -e 'tell application "System Events" to get name of every window of process "VoiceOver"'
key 'key code 9' 3; shot after-v
/usr/bin/open -g -a "$PWD/target/bundle/Viareto.app" "https://news.example/today"; sleep 3; shot picker
key 'key code 124'; shot picker-right; key 'key code 124'; shot picker-right; key 'key code 53'; shot picker-escape
/usr/bin/open -a "$PWD/target/bundle/Viareto.app"; sleep 3; shot settings
for i in 1 2 3 4 5 6; do key 'key code 48'; shot settings-tab; done
cat speed/err.txt; exit 0

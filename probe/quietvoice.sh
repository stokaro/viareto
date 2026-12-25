#!/bin/bash
# What VoiceOver says when a program opens a link while the user is in another app.
sw_vers -productVersion; mkdir -p pics speed; cargo xtask bundle > /dev/null 2>&1 || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true}}' > speed/settings.json; echo '{"welcomed":true}' > speed/memory.json
key() { osascript -e "tell application \"System Events\" to $1"; sleep ${2:-1.2}; }
n=0; shot() { n=$((n+1)); screencapture -x pics/$(printf %02d $n)-$1.png; }
burst() { for i in 1 2 3 4 5 6 7 8 9 10; do screencapture -x -R 0,560,1024,140 pics/$1-$(printf %02d $i).png; sleep 0.4; done; }
/usr/bin/open -g --stderr "$PWD/speed/err.txt" --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
/usr/bin/open -a TextEdit; sleep 4; osascript -e 'tell application "System Events" to tell process "TextEdit" to keystroke "n" using command down'; sleep 2
/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter; sleep 8; key 'key code 9' 3; shot start
osascript -e 'tell application "System Events" to set frontmost of process "TextEdit" to true'; sleep 3; shot text
agent() { python3 - "$PWD/target/bundle/Viareto.app" "$1" <<'P'
import subprocess, sys
subprocess.Popen(["/usr/bin/open", "-a", *sys.argv[1:]], start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
P
}
front() { osascript -e 'tell application "System Events" to get name of first process whose frontmost is true'; }
agent "https://video.example/one"; burst one; shot one; front
sleep 6; agent "https://video.example/two"; burst two; shot two; front
osascript -e 'tell application "System Events" to tell process "Viareto" to click menu bar item 1 of menu bar 2' > /dev/null 2>&1 & sleep 3; shot menu
key 'key code 125'; shot menu-down; key 'key code 36' 0; burst shown; shot shown; front
key 'key code 53'; front; screencapture -x pics/end.png; cat speed/err.txt
exit 0

#!/bin/bash
# What VoiceOver says in the windows of Viareto, from the pictures of its caption panel.
sw_vers -productVersion; mkdir -p pics speed; cargo xtask bundle > /dev/null 2>&1 || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true},"rules":[{"id":"a","name":"Work","target":{"type":"browser","browser":"com.apple.Safari"},"matchers":[{"type":"domain","values":["example.com"]}]},{"id":"b","name":"Ask for videos","target":{"type":"prompt"},"matchers":[{"type":"domain","values":["video.example"]}]}]}' > speed/settings.json; N=$(date +%s); echo '{"links":[{"id":2,"opened":'$((N - 60))'000,"link":"https://news.example/today","target":{"type":"browser","browser":"com.apple.Safari"},"name":"Safari"},{"id":1,"opened":'$((N - 90000))'000,"link":"https://docs.example/start","target":{"type":"browser","browser":"com.apple.Safari"},"name":"Safari"}]}' > speed/history.json; echo '{"welcomed":true}' > speed/memory.json
key() { osascript -e "tell application \"System Events\" to $1"; sleep ${2:-1.2}; }
n=0; shot() { n=$((n+1)); screencapture -x pics/$(printf %02d $n)-$1.png; }
/usr/bin/open -g --stderr "$PWD/speed/err.txt" --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter; sleep 8; shot start
ps -axo comm | grep -i voiceover | head -4
osascript -e 'tell application "System Events" to get name of every window of process "VoiceOver"'
key 'key code 9' 3; shot after-v
ui() { osascript -e "tell application \"System Events\" to tell process \"Viareto\" to $1" 2>&1 | head -2; }
menu() { (ui 'click menu bar item 1 of menu bar 2' > /dev/null &); sleep 2.5; }
downs() { for i in $(seq 1 $1); do key 'key code 125' ${3:-1.1}; [ -n "$2" ] && shot "$2-down"; done; }
tabs() { for i in $(seq 1 $1); do key 'key code 48'; shot "$2-tab"; done; }
burst() { for i in 1 2 3 4 5 6 7 8; do screencapture -x -R 0,560,1024,140 pics/$1-$(printf %02d $i).png; sleep 0.4; done; }
/usr/bin/open -a "$PWD/target/bundle/Viareto.app"; sleep 3; ui 'click button "Rules" of toolbar 1 of window 1'; sleep 2; ui 'set focused of table 1 of scroll area 1 of scroll area 1 of window 1 to true'; sleep 2; shot rules
key 'key code 125 using option down' 0; burst down; shot after-down; key 'key code 126 using option down' 0; burst up; shot after-up
key 'keystroke "w" using command down'; key 'key code 53'
link() { /usr/bin/open -g -a "$PWD/target/bundle/Viareto.app" "$1"; sleep ${2:-1}; }
link "https://video.example/one" 3; shot picker
link "https://video.example/two" 0; burst two
link "https://video.example/three" 0; burst three
key 'key code 125'; shot down; key 'key code 49'; shot space
ui 'get name of every button of window 1'
osascript -e 'tell application "System Events" to tell process "Viareto"
repeat with part in (get entire contents of window 1)
try
if class of part is button and name of part starts with "Choose for Each" then
click part
exit repeat
end if
end try
end repeat
end tell' 2>&1 | head -2; sleep 3; shot each; 
sleep 9; link "https://video.example/four" 0; burst four; tabs 2 each; sleep 9; link "https://video.example/five" 0; burst five
key 'key code 53'; screencapture -x pics/end.png; cat speed/err.txt
exit 0

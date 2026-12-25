#!/bin/bash
# The notices about links, on a disposable Mac of GitHub Actions. ANSWER is what the user says to the permission.
. probe/setup.sh
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; CLI=/Applications/Viareto.app/Contents/MacOS/viareto-cli
R='"rules":[{"id":"w","name":"Work","matchers":[{"type":"domain","values":["work.example"]}],"target":{"type":"browser","browser":"com.example.two"}},{"id":"g","name":"Old browser","matchers":[{"type":"domain","values":["old.example"]}],"target":{"type":"browser","browser":"com.example.gone","label":"Old Browser"}}]'
set_to() { echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.example.one"},"links":{"expand":false},"notices":{"links":"'$1'"},'$R'}' > "$D/settings.json"; }
set_to rules; echo '{"welcomed":true}' > "$D/memory.json"
swiftc -O -o t/ax probe/ax.swift 2>&1 | grep error
NC=com.apple.notificationcenterui; U=gui/$(id -u)
launchctl enable $U/com.apple.notificationcenterui.agent; launchctl enable $U/com.apple.notificationcenterui; launchctl bootstrap $U /System/Library/LaunchAgents/com.apple.notificationcenterui.plist; sleep 8
bar() { screencapture -x pics/$1.png; }
key() { osascript -e "tell application \"System Events\" to $1" 2>&1 | cut -c1-120; }
nc() { t/ax $NC list 2>/dev/null; }
clear_all() { for n in 1 2 3 4 5 6; do nc | grep -q "Name:Close" || break; t/ax $NC act "Name:Close" > /dev/null; sleep 1.2; done; }
now() { perl -MTime::HiRes=time -e 'printf "%d", time*1000'; }
link() { local a=$(now) g=$(wc -l < $GOT); for l in "$@"; do /usr/bin/open -g -a /Applications/Viareto.app "$l"; done; for i in $(seq 100); do [ $(wc -l < $GOT) -ge $((g + $#)) ] && { echo "    the browser after $(($(now) - a)) ms"; break; }; sleep 0.05; done; }
seen() { local a=$(now); for i in $(seq 1 30); do nc | grep -q "$1" && { echo "    '$1' is there after $(($(now) - a)) ms more"; break; }; [ $((i % 6)) = 0 ] && nc | grep "AXGroup.*Viareto" | cut -c1-300; sleep 0.2; done; nc | grep "AXGroup.*Viareto" | cut -c1-420; }
front() { osascript -e 'tell application "System Events" to get name of first process whose frontmost is true'; }
/usr/bin/open -g --stderr /tmp/viareto-err.txt /Applications/Viareto.app; sleep 6; echo "    in front: $(front)"
echo "== the first link of a rule brings the question of macOS"; link "https://www.work.example/a?secret=1"
for n in $(seq 1 20); do nc | grep -q "Name:Allow" && { echo "    the question came after about $n s"; break; }; sleep 1; done; bar asks; nc | head -12 | cut -c1-300; echo "    in front: $(front)"
if [ "$ANSWER" = no ]; then t/ax $NC act "Name:Options" ; sleep 1; bar options; nc | head -12 | cut -c1-300; t/ax $NC act "Don’t Allow" || t/ax $NC act "Name:Don"; t/ax $NC press "Don’t Allow"; sleep 2; bar declined
else t/ax $NC act "Name:Allow"; sleep 1; bar allowing; t/ax $NC act "Name:Allow"; sleep 2; fi
echo "== the notice of a rule"; sleep 3; bar first; clear_all; link "https://www.work.example/a?secret=1"; seen "Opened in Test two"; bar rule; echo "    in front: $(front)"
if [ "$ANSWER" != no ]; then
echo "== open elsewhere"; t/ax $NC act "Name:Open Elsewhere"; sleep 3; bar elsewhere; t/ax Viareto list | head -20 | cut -c1-200; echo "    in front: $(front)"; key 'keystroke "6"'; sleep 2; bar elsewhere-after; cat $GOT
echo "== escape"; link "https://work.example/esc"; seen "Opened in Test two"; t/ax $NC act "Name:Open Elsewhere"; sleep 3; key 'key code 53'; sleep 1; bar escaped; t/hand windows Viareto; tail -2 $GOT
echo "== edit the rule"; sleep 3; link "https://work.example/b"; seen "Opened in Test two"; t/ax $NC act "Name:Edit Rule"; sleep 3; bar edit; echo "    in front: $(front)"; t/ax Viareto list | grep "AXWindow\|AXTextField" | head -5 | cut -c1-200; key 'key code 53'; sleep 2; t/hand windows Viareto
echo "== a browser that is gone"; clear_all; link "https://old.example/c"; seen "instead"; bar gone
echo "== five at once"; sleep 4; clear_all; link https://work.example/1 https://work.example/2 https://work.example/3 https://old.example/4 https://work.example/5; seen "links opened"; bar many; sleep 1; bar many2
echo "== the notice itself"; sleep 4; clear_all; link "https://work.example/d"; seen "Opened in Test two"; N=$(nc | grep -o "Viareto, Opened in Test two, [^']*" | head -1); t/ax $NC press "$N"; sleep 3; bar alert; echo "    in front: $(front)"; t/ax Viareto list | grep "AXButton\|AXStaticText" | head | cut -c1-240; t/ax Viareto press "Open Elsewhere…"; sleep 2; bar alert-elsewhere; key 'keystroke "6"'; sleep 2; tail -2 $GOT
echo "== do not disturb"; sleep 3; clear_all
osascript -e 'tell application "System Events" to tell process "ControlCenter" to get description of every menu bar item of menu bar 1' 2>&1 | cut -c1-300
osascript -e 'tell application "System Events" to tell process "ControlCenter" to click (first menu bar item of menu bar 1 whose description contains "Control Center")' 2>&1 | cut -c1-200; sleep 2; bar center; t/ax com.apple.controlcenter list | cut -c1-200 | head -60
t/ax com.apple.controlcenter press "Focus"; sleep 2; bar focus; t/ax com.apple.controlcenter list | grep -i "focus\|disturb" | cut -c1-200; t/ax com.apple.controlcenter press "Do Not Disturb"; sleep 1; bar disturb; key 'key code 53'; sleep 1
link "https://work.example/quiet"; sleep 3; bar quiet; nc | grep -c "Opened in"; tail -1 $GOT
fi
echo "== the menu"; osascript -e 'tell application "System Events" to tell process "Viareto" to click menu bar item 1 of menu bar 2' > /dev/null 2>&1 & sleep 3
osascript -e 'tell application "System Events" to tell process "Viareto" to get name of every menu item of menu 1 of menu bar item 1 of menu bar 2' 2>&1 | cut -c1-500; osascript -e 'tell application "System Events" to tell process "Viareto" to click menu item "Recent Links" of menu 1 of menu bar item 1 of menu bar 2' > /dev/null 2>&1; sleep 1; bar menu
osascript -e 'tell application "System Events" to tell process "Viareto" to get name of every menu item of menu 1 of menu item "Recent Links" of menu 1 of menu bar item 1 of menu bar 2' 2>&1 | cut -c1-500
key 'key code 53'; key 'key code 53'; sleep 1
echo "== the settings"; /usr/bin/open /Applications/Viareto.app; sleep 4; bar settings; t/ax Viareto list | grep -i "notice\|where a link\|whole address\|not allow\|allow" | cut -c1-300 | head
ls "$D"; grep -l "work.example" "$D"/*; echo "== what it said"; cat /tmp/viareto-err.txt

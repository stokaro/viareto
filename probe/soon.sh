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
watch() { local a=$(now) last=x n; for i in $(seq $1); do n=$(nc | grep -o "Viareto, [^']*" | sort | tr '\n' '|' | cut -c1-230); [ "$n" != "$last" ] && { echo "    $(($(now) - a)) ms: ${n:-nothing}"; last=$n; }; sleep 0.1; done; }
echo "== three, 2.5 s apart, without taking the old ones away"; sleep 8; link https://work.example/1; sleep 2.5; link https://work.example/2; sleep 2.5; link https://www.work.example/3; watch 60; bar three
echo "== one more after ten seconds"; sleep 8; watch 3; link https://work.example/4; watch 60; bar four
echo "== opened and failed at once"; sleep 8; link https://work.example/5 https://old.example/6; watch 90; bar both
echo "== the same once more"; sleep 10; link https://work.example/7 https://old.example/8; watch 90; bar both2

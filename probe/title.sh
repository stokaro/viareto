#!/bin/bash
# Conditions of a rule that look at the click, on a disposable Mac of GitHub Actions.
. probe/setup.sh
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; V=/Applications/Viareto.app; CLI=$V/Contents/MacOS/viareto-cli
cat > t/sender.swift <<'S'
import AppKit
// sender URL TITLE...: opens a window for each title, the last one in front, and then the link.
let words = Array(CommandLine.arguments.dropFirst())
let app = NSApplication.shared; app.setActivationPolicy(.regular)
var windows: [NSWindow] = []
for (n, title) in words.dropFirst().enumerated() {
  let w = NSWindow(contentRect: NSRect(x: 200 + n * 60, y: 300 + n * 60, width: 500, height: 200), styleMask: [.titled, .closable], backing: .buffered, defer: false)
  w.title = title; w.makeKeyAndOrderFront(nil); windows.append(w)
}
app.activate(ignoringOtherApps: true)
DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
  NSWorkspace.shared.open([URL(string: words[0])!], withApplicationAt: URL(fileURLWithPath: "/Applications/Viareto.app"), configuration: NSWorkspace.OpenConfiguration()) { _, error in if let error { print(error) } }
  DispatchQueue.main.asyncAfter(deadline: .now() + 3) { exit(0) }
}
app.run()
S
cat > t/hold.swift <<'S'
import AppKit
// hold SECONDS KEY...
let flags: [String: (CGKeyCode, CGEventFlags)] = ["shift": (56, .maskShift), "ctrl": (59, .maskControl), "alt": (58, .maskAlternate), "cmd": (55, .maskCommand)]
let words = Array(CommandLine.arguments.dropFirst()); let source = CGEventSource(stateID: .hidSystemState); var held = CGEventFlags()
func key(_ name: String, _ down: Bool) { let (code, flag) = flags[name]!; if down { held.insert(flag) } else { held.remove(flag) }
  let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!; e.type = .flagsChanged; e.flags = held; e.post(tap: .cghidEventTap); usleep(60_000) }
for k in words.dropFirst() { key(k, true) }; usleep(UInt32(Double(words[0])! * 1e6)); for k in words.dropFirst().reversed() { key(k, false) }
S
swiftc -O -o t/sender t/sender.swift 2>&1 | grep error; swiftc -O -o t/hold t/hold.swift 2>&1 | grep error
B=/Applications/Sender.app/Contents; sudo mkdir -p $B/MacOS; sudo cp t/sender $B/MacOS/sender
sudo tee $B/Info.plist > /dev/null <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.sender</string><key>CFBundleName</key><string>Sender</string><key>CFBundleExecutable</key><string>sender</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>
P
sudo codesign --force -s - /Applications/Sender.app 2>/dev/null; $R -f /Applications/Sender.app
two='"target":{"type":"browser","browser":"com.example.two"}'
cat > "$D/settings.json" <<J
{"schema_version":1,"primary":{"type":"browser","browser":"com.example.one"},"links":{"expand":false},"rules":[
{"id":"t","name":"Title","matchers":[{"type":"domain","values":["title.example"]},{"type":"window-title","values":["acme"]}],$two},
{"id":"k","name":"Keys","matchers":[{"type":"domain","values":["keys.example"]},{"type":"keys","values":["shift+alt"]}],$two},
{"id":"n","name":"No keys","matchers":[{"type":"domain","values":["none.example"]},{"type":"keys","values":["none"]}],$two},
{"id":"w","name":"Way","matchers":[{"type":"domain","values":["way.example"]},{"type":"channel","values":["click"]}],$two},
{"id":"e","name":"Except","matchers":[{"type":"domain","values":["except.example"]}],"except":{"matchers":[{"type":"window-title","values":["private"]}]},$two}]}
J
echo '{"welcomed":true}' > "$D/memory.json"
got() { for i in $(seq 100); do [ $(wc -l < $GOT) -gt $1 ] && break; sleep 0.05; done; tail -n +$(($1 + 1)) $GOT | sed 's/^/    /'; }
from() { local g=$(wc -l < $GOT); /usr/bin/open -n -a /Applications/Sender.app --args "$@"; sleep 3; got $g; sleep 2; }
held() { local g=$(wc -l < $GOT) l=$1; shift; t/hold 2 "$@" & sleep 0.5; /usr/bin/open -g -a $V "$l"; got $g; wait; }
stop() { pkill -x viareto; sleep 2; }
echo "== without the permission"; /usr/bin/open -g --stderr /tmp/viareto-err.txt $V; sleep 6
echo "  want one, the title is not known"; from https://title.example/1 "Team Acme"
echo "  want one, only a certain title leaves out"; from https://except.example/1 "Private"
sleep 2; screencapture -x pics/without.png; cat /tmp/viareto-err.txt
echo "  the settings"; /usr/bin/open $V; sleep 4; t/ax 2>/dev/null; screencapture -x pics/settings.png; stop
echo "== with the permission of the shell"; ($V/Contents/MacOS/viareto > /tmp/viareto-err2.txt 2>&1 &); sleep 5
echo "  want two"; from https://title.example/2 "Team Acme"
echo "  want one"; from https://title.example/3 "Home"
echo "  want two, the last window has the focus"; from https://title.example/4 "Home" "Team Acme"
echo "  want one, the last window has the focus"; from https://title.example/5 "Team Acme" "Home"
echo "  want two"; from https://except.example/2 "Home"
echo "  want one"; from https://except.example/3 "Private things"
echo "  want one, no window at all"; from https://title.example/6
echo "== keys"; echo "  want two"; held https://keys.example/1 shift alt; echo "  want one"; held https://keys.example/2 shift; echo "  want one"; held https://keys.example/3 shift alt cmd
echo "  want one"; held https://none.example/1 cmd; echo "  want two"; g=$(wc -l < $GOT); /usr/bin/open -g -a $V https://none.example/2; got $g
echo "== the way"; echo "  want two"; g=$(wc -l < $GOT); /usr/bin/open -g -a $V https://way.example/1; got $g; echo "  want one"; g=$(wc -l < $GOT); $CLI open https://way.example/2 > /dev/null; got $g
echo "== a real app"; mkdir -p "$HOME/Documents"; echo '<p style="font-size:60pt"><a href="https://title.example/textedit">'$(printf 'link %.0s' $(seq 60))'</a></p>' > t/note.html
t/hand default $V & sleep 4; screencapture -x pics/default.png; osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-200; wait %1; t/hand is
for n in "Team Acme" Home; do textutil -convert rtf t/note.html -output "$HOME/Documents/$n.rtf"; g=$(wc -l < $GOT); /usr/bin/open -a TextEdit "$HOME/Documents/$n.rtf"; sleep 5; t/hand in TextEdit 0.4 0.5 - 1; echo "  $n:"; got $g; screencapture -x "pics/textedit-$n.png"; done
stop; cat /tmp/viareto-err2.txt
echo "== how long it takes"; cat > t/time.sh <<'T'
for i in 1 2 3; do perl -MTime::HiRes=time -e '$a=time; system(@ARGV); printf "    %d ms\n", (time-$a)*1000' "$@" > /dev/null; done
T
$CLI doctor | grep -i -A2 title
cd "$W"; echo "== the editor asks"; /usr/bin/open -g --stderr /tmp/viareto-err3.txt $V; sleep 4; /usr/bin/open $V; sleep 4; swiftc -O -o t/ax probe/ax.swift 2>&1 | grep error; t/ax Viareto press "Rules"; sleep 1; screencapture -x pics/rules.png; t/ax Viareto list | grep -i "title\|permission" | cut -c1-300 | head
t/ax Viareto press "Diagnostics"; sleep 3; screencapture -x pics/diagnostics.png; t/ax Viareto list | grep -i "title\|Allow" | cut -c1-300 | head; t/ax Viareto press "Allow…"; sleep 3; screencapture -x pics/asked.png
osascript -e 'tell application "System Events" to get name of every window of every process whose visible is true' 2>&1 | cut -c1-400; stop; cat /tmp/viareto-err3.txt; ls "$D"; grep -il acme "$D"/*

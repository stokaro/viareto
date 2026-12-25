#!/bin/bash
# Who gets the keys when a program opens a link while the user types in another app.
echo "== macOS $(sw_vers -productVersion)"; mkdir -p pics t d; W=$PWD; GOT=/tmp/viareto-got.txt; : > $GOT
cargo xtask bundle > t/bundle.log 2>&1 || { tail t/bundle.log; exit 1; }
sudo cp -R target/bundle/Viareto.app /Applications/
cat > t/browser.swift <<'S'
import AppKit
// A browser that writes down what it gets.
class Delegate: NSObject, NSApplicationDelegate {
  func application(_ application: NSApplication, open urls: [URL]) {
    let file = fopen("/tmp/viareto-got.txt", "a")!
    for url in urls { fputs("\(Bundle.main.bundleIdentifier!.split(separator: ".").last!) \(url.absoluteString)\n", file) }
    fclose(file)
  }
}
let delegate = Delegate(); NSApplication.shared.delegate = delegate; NSApplication.shared.setActivationPolicy(.accessory); NSApplication.shared.run()
S
cat > t/hand.swift <<'S'
import AppKit
import PDFKit
let words = Array(CommandLine.arguments.dropFirst())
let flags: [String: (CGKeyCode, CGEventFlags)] = ["fn": (63, .maskSecondaryFn), "shift": (56, .maskShift), "ctrl": (59, .maskControl), "alt": (58, .maskAlternate), "cmd": (55, .maskCommand)]
func windows(_ owner: String) -> [CGRect] {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  return all.compactMap { w in
    guard (w[kCGWindowOwnerName as String] as? String) == owner, (w[kCGWindowLayer as String] as? Int) == 0, let b = w[kCGWindowBounds as String] as? NSDictionary, let r = CGRect(dictionaryRepresentation: b), r.width > 200, r.height > 120 else { return nil }
    return r
  }
}
func click(_ at: CGPoint, _ keys: [String], _ count: Int) {
  let source = CGEventSource(stateID: .hidSystemState); var held = CGEventFlags()
  func key(_ name: String, _ down: Bool) {
    let (code, flag) = flags[name]!; if down { held.insert(flag) } else { held.remove(flag) }
    let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down)!; e.type = .flagsChanged; e.flags = held; e.post(tap: .cghidEventTap); usleep(80_000)
  }
  for k in keys { key(k, true) }
  let move = CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: at, mouseButton: .left)!; move.flags = held; move.post(tap: .cghidEventTap); usleep(400_000)
  for n in 1...count { for type in [CGEventType.leftMouseDown, .leftMouseUp] {
    let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left)!; e.flags = held; e.setIntegerValueField(.mouseEventClickState, value: Int64(n)); e.post(tap: .cghidEventTap); usleep(60_000) } }
  usleep(900_000); for k in keys.reversed() { key(k, false) }
}
func list(_ s: String) -> [String] { s == "-" ? [] : s.split(separator: ",").map(String.init) }
switch words[0] {
case "default":
  NSWorkspace.shared.setDefaultApplication(at: URL(fileURLWithPath: words[1]), toOpenURLsWithScheme: "http") { error in print("  answer: \(error.map { "\($0)" } ?? "none")"); exit(0) }
  RunLoop.main.run(until: Date(timeIntervalSinceNow: 40)); print("  no answer")
case "is": for s in ["http", "https"] { print("  \(s): \(NSWorkspace.shared.urlForApplication(toOpen: URL(string: s + "://a.example")!)?.lastPathComponent ?? "-")") }
case "windows": for r in windows(words[1]) { print("  \(words[1]) \(r)") }
case "in":
  guard let r = windows(words[1]).first else { print("  \(words[1]) has no window"); exit(1) }
  click(CGPoint(x: r.minX + r.width * CGFloat(Double(words[2])!), y: r.minY + r.height * CGFloat(Double(words[3])!)), list(words[4]), Int(words[5])!)
case "open": NSWorkspace.shared.open(URL(string: words[1])!); RunLoop.main.run(until: Date(timeIntervalSinceNow: 1))
case "pdf":
  let page = PDFPage(); let a = PDFAnnotation(bounds: page.bounds(for: .mediaBox), forType: .link, withProperties: nil); a.url = URL(string: words[1])!; page.addAnnotation(a)
  let text = PDFAnnotation(bounds: CGRect(x: 80, y: 300, width: 400, height: 80), forType: .freeText, withProperties: nil); text.contents = "The whole page is a link"; page.addAnnotation(text)
  let d = PDFDocument(); d.insert(page, at: 0); d.write(toFile: words[2])
case "type":  // LETTERS MILLISECONDS: types them one by one
  let source = CGEventSource(stateID: .hidSystemState)
  for letter in words[1] { for down in [true, false] {
    let e = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down)!; var units = Array(String(letter).utf16); e.keyboardSetUnicodeString(stringLength: units.count, unicodeString: &units); e.post(tap: .cghidEventTap) }
    usleep(UInt32(words[2])! * 1000) }
case "at": click(CGPoint(x: Double(words[1])!, y: Double(words[2])!), [], 1)
case "front": print("  in front: \(NSWorkspace.shared.frontmostApplication?.localizedName ?? "-")")
default: exit(2) }
S
swiftc -O -o t/hand t/hand.swift 2>&1 | grep error; swiftc -O -o t/browser t/browser.swift 2>&1 | grep error
for name in one two; do
  B="/Applications/Test $name.app/Contents"; sudo mkdir -p "$B/MacOS"; sudo cp t/browser "$B/MacOS/browser"
  sudo tee "$B/Info.plist" > /dev/null <<P
<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.$name</string><key>CFBundleName</key><string>Test $name</string><key>CFBundleExecutable</key><string>browser</string><key>CFBundlePackageType</key><string>APPL</string><key>LSUIElement</key><true/>
<key>CFBundleURLTypes</key><array><dict><key>CFBundleURLName</key><string>Web</string><key>CFBundleURLSchemes</key><array><string>http</string><string>https</string></array></dict></array>
<key>CFBundleDocumentTypes</key><array><dict><key>CFBundleTypeRole</key><string>Viewer</string><key>LSItemContentTypes</key><array><string>public.html</string></array></dict></array>
<key>NSUserActivityTypes</key><array><string>NSUserActivityTypeBrowsingWeb</string></array></dict></plist>
P
  sudo codesign --force -s - "/Applications/Test $name.app" 2>/dev/null
done
R=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister; $R -f "/Applications/Viareto.app" "/Applications/Test one.app" "/Applications/Test two.app"

echo '{"welcomed":true}' > d/memory.json
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true},"rules":[{"id":"a","name":"One","target":{"type":"browser","browser":"com.example.one"},"matchers":[{"type":"domain","values":["rule.example"]}]},{"id":"b","name":"Behind","target":{"type":"browser","browser":"com.example.one"},"background":true,"matchers":[{"type":"domain","values":["behind.example"]}]}]}' > d/settings.json
/usr/bin/open -g --stderr "$W/pics/said.txt" --env VIARETO_DATA_DIR="$W/d" /Applications/Viareto.app; sleep 6
V=/Applications/Viareto.app; SAID=0
said() { local n; n=$(wc -l < pics/said.txt); tail -n +$((SAID + 1)) pics/said.txt | sed 's/^/    /' | cut -c1-330; SAID=$n; }
got() { [ -s $GOT ] || echo "    got nothing"; sed 's/^/    got: /' $GOT; : > $GOT; }
text() { osascript -e 'tell application "System Events" to tell process "TextEdit" to get value of text area 1 of scroll area 1 of window 1'; }
empty() { osascript -e 'tell application "System Events" to tell process "TextEdit" to set value of text area 1 of scroll area 1 of window 1 to ""'; }
spot() { osascript -e 'tell application "System Events" to tell process "Viareto" to get {position, size} of window 1' 2>&1 | tr -d ' '; }
key() { osascript -e "tell application \"System Events\" to key code $1"; sleep "${2:-1}"; }
front() { osascript -e "tell application \"System Events\" to set frontmost of process \"$1\" to true"; sleep 2; }
at() { local p x y; p=$(spot); case $p in *error*) echo "    no window"; return;; esac; x=${p%%,*}; y=$(echo "$p" | cut -d, -f2); t/hand at $((x + $1)) $((y + $2)); sleep "${3:-2}"; }
# An agent has no terminal. It ends before its command, like nohup in a script.
agent() { python3 - "$@" <<'P'
import subprocess, sys
subprocess.Popen(["/bin/sh", "-c", 'sleep "$0"; exec /usr/bin/open -a "$1" "$2"', *sys.argv[1:]], start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
P
}
LONG=abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890
/usr/bin/open -a TextEdit; sleep 3; osascript -e 'tell application "System Events" to tell process "TextEdit" to keystroke "n" using command down'; sleep 2; front TextEdit; t/hand front
compare() { python3 -c 'import sys,difflib
a,b=sys.argv[1].lower(),sys.argv[2].lower().replace("\n","")
print("    typed %d, arrived %d, missing %r" % (len(a), len(b), "".join(x[2] for x in difflib.ndiff(a,b) if x[0]=="-")))' "$1" "$(text)"; }
for round in 1; do
echo "== a program opens a link while the user types, round $round"
front TextEdit; empty; agent 1.5 $V "https://ask.example/one"; t/hand type "$LONG" 80; sleep 1; said; t/hand front; compare "$LONG"; [ $round = 1 ] && screencapture -x pics/01-quiet.png; got; at 506 65; got
done
echo "== a click beside the browsers gives the keyboard, and 6 chooses"
front TextEdit; empty; agent 0 $V "https://ask.example/two"; sleep 3; key 22 2; got; at 340 148 1; screencapture -x pics/02-clicked.png; t/hand front; key 22 2; got; said; t/hand front
echo "== a rule opens the link of a program"
front TextEdit; empty; agent 1.5 $V "https://rule.example/"; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890" 80; sleep 2; got; said; t/hand front; compare abcdefghijklmnopqrstuvwxyz1234567890
echo "== the same in the background"
front TextEdit; empty; agent 1.5 $V "https://behind.example/"; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890" 80; sleep 2; got; said; t/hand front; compare abcdefghijklmnopqrstuvwxyz1234567890
/usr/bin/open -a Terminal; sleep 6; front Terminal
for i in 1 2 3 4 5 6; do
echo "== a command that the user types in the terminal, $i"
front Terminal; t/hand type "/usr/bin/open -a $V https://ask.example/typed$i" 15; key 36 3; said; [ $i = 1 ] && screencapture -x pics/04-typed.png; key 22 2; got; osascript -e 'tell application "System Events" to keystroke "u" using control down'; key 53 1; done
echo "== a command that takes two seconds"; front Terminal; t/hand type "sleep 2; /usr/bin/open -a $V https://ask.example/slow" 15; key 36 5; said; key 22 2; got
printf '#!/bin/sh\nsleep 2; /usr/bin/open -a %s https://ask.example/script\nsleep 1\n' $V > t/script.sh; chmod +x t/script.sh
echo "== a script that opens a link"; front Terminal; t/hand type "$W/t/script.sh" 15; key 36 5; said; key 22 2; got
cat > t/agent.py <<'P'
import subprocess, sys, time
time.sleep(4)
subprocess.Popen(["/bin/sh", "-c", "/usr/bin/open -a /Applications/Viareto.app " + sys.argv[1]], start_new_session=sys.argv[2] == "own", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).wait()
end = time.time() + 5
import select
while time.time() < end:
    if select.select([sys.stdin], [], [], 0.2)[0]: sys.stdin.readline()
P
cat > t/reader.py <<'P'
# Reads every key, as the window of an agent does.
import os, subprocess, sys, termios, tty, select, time
old = termios.tcgetattr(0); tty.setcbreak(0); start = time.time(); sent = False; text = ""
while time.time() - start < 11:
    if select.select([0], [], [], 0.1)[0]: text += os.read(0, 100).decode()
    if not sent and time.time() - start > 4:
        sent = True; subprocess.Popen(["/bin/sh", "-c", "/usr/bin/open -a /Applications/Viareto.app " + sys.argv[1]], start_new_session=sys.argv[2] == "own", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
termios.tcsetattr(0, termios.TCSADRAIN, old); open("/tmp/reader.txt", "w").write(text)
P
for how in own same; do for i in 1 2; do
echo "== an agent in the terminal, session: $how, $i, while the user types there"
front Terminal; t/hand type "clear; python3 $W/t/reader.py https://ask.example/agent$i $how" 10; key 36 1; t/hand type "$LONG" 80; screencapture -x pics/05-agent-$how.png; said; t/hand front; sleep 6; echo "    typed 72, the agent has $(wc -c < /tmp/reader.txt)"; got; at 506 65; got
done; done
t/hand front; screencapture -x pics/end.png; ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | head -3; exit 0

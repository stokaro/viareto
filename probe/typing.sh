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
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false},"history":{"keep":true},"rules":[{"id":"a","name":"One","target":{"type":"browser","browser":"com.example.one"},"matchers":[{"type":"domain","values":["rule.example"]}]},{"id":"b","name":"Behind","target":{"type":"browser","browser":"com.example.one"},"open_in_background":true,"matchers":[{"type":"domain","values":["behind.example"]}]}]}' > d/settings.json
/usr/bin/open -g --stderr "$W/pics/said.txt" --env VIARETO_DATA_DIR="$W/d" /Applications/Viareto.app; sleep 6
V=/Applications/Viareto.app; SAID=0
said() { local n; n=$(wc -l < pics/said.txt); tail -n +$((SAID + 1)) pics/said.txt | sed 's/^/    /' | cut -c1-330; SAID=$n; }
got() { sed 's/^/    got: /' $GOT; : > $GOT; }
text() { osascript -e 'tell application "TextEdit" to get text of document 1'; }
empty() { osascript -e 'tell application "TextEdit" to set text of document 1 to ""'; }
ui() { osascript -e "tell application \"System Events\" to tell process \"Viareto\" to $1" 2>&1 | head -3; }
spot() { osascript -e 'tell application "System Events" to tell process "Viareto" to get {position, size} of window 1' 2>&1; }
key() { osascript -e "tell application \"System Events\" to key code $1"; sleep "${2:-1}"; }
front() { osascript -e "tell application \"$1\" to activate"; sleep 2; }
# An agent has no terminal. It ends before its command, like nohup in a script.
agent() { python3 - "$@" <<'P'
import subprocess, sys
subprocess.Popen(["/bin/sh", "-c", 'sleep "$0"; exec /usr/bin/open -a "$1" "$2"', *sys.argv[1:]], start_new_session=True, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
P
}
printf '' > t/note.txt; /usr/bin/open -a TextEdit t/note.txt; sleep 4; front TextEdit; t/hand front
echo "== a program opens a link while the user types"
agent 1.5 $V "https://ask.example/one"; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890" 80; sleep 1
said; t/hand front; echo "    typed 72, the text has $(text | tr -d '\n' | wc -c): $(text)"; screencapture -x pics/01-quiet.png; got; spot
echo "== a click beside the browsers gives the keyboard, and 1 chooses"
P=$(spot | tr -d ' '); X=$(echo $P | cut -d, -f1); Y=$(echo $P | cut -d, -f2); WI=$(echo $P | cut -d, -f3); H=$(echo $P | cut -d, -f4); echo "    $X $Y $WI $H"
t/hand at $((X + WI / 2)) $((Y + H - 12)); screencapture -x pics/02-clicked.png; t/hand front; key 18 3; got; said; t/hand front
echo "== a click on a browser chooses it at once"
front TextEdit; empty; agent 0 $V "https://ask.example/two"; sleep 3; screencapture -x pics/03-quiet.png; P=$(spot | tr -d ' '); X=$(echo $P | cut -d, -f1); Y=$(echo $P | cut -d, -f2)
osascript -e 'tell application "System Events" to tell process "Viareto" to get position of every button of entire contents of window 1' 2>&1 | head -2 | cut -c1-300
t/hand at $((X + 60)) $((Y + 60)); sleep 2; got; said; spot
echo "== a rule opens the link of a program"
front TextEdit; empty; agent 1.5 $V "https://rule.example/"; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890" 80; sleep 2; got; said; t/hand front; echo "    typed 36, the text has $(text | tr -d '\n' | wc -c)"
echo "== the same in the background"
front TextEdit; empty; agent 1.5 $V "https://behind.example/"; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890" 80; sleep 2; got; said; t/hand front; echo "    typed 36, the text has $(text | tr -d '\n' | wc -c)"
echo "== a command that the user types in the terminal"
/usr/bin/open -a Terminal; sleep 6; front Terminal
t/hand type "/usr/bin/open -a $V https://ask.example/typed" 15; key 36 3; said; screencapture -x pics/04-typed.png; key 18 3; got; said
front Terminal; for i in 1 2 3; do t/hand type "/usr/bin/open -a $V https://rule.example/$i" 15; key 36 3; front Terminal; done; said; got
echo "== an agent in the terminal, while the user types there"
cat > t/agent.py <<'P'
import subprocess, sys, time
time.sleep(3)
subprocess.Popen(["/bin/sh", "-c", "/usr/bin/open -a /Applications/Viareto.app " + sys.argv[1]], start_new_session=sys.argv[2] == "own", stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL).wait()
time.sleep(6)
P
front Terminal; t/hand type "clear; python3 $W/t/agent.py https://ask.example/agent own" 10; key 36 0.2; t/hand type "abcdefghijklmnopqrstuvwxyz1234567890abcdefghijklmnopqrstuvwxyz1234567890" 80; screencapture -x pics/05-agent.png; said; t/hand front; got; spot
P=$(spot | tr -d ' '); X=$(echo $P | cut -d, -f1); Y=$(echo $P | cut -d, -f2); t/hand at $((X + 60)) $((Y + 60)); sleep 2; got; sleep 4
front Terminal; key 36; t/hand type "clear; python3 $W/t/agent.py https://ask.example/same same" 10; key 36 5; screencapture -x pics/06-same.png; said; t/hand front; key 53 1; key 53 1
osascript -e 'tell application "Terminal" to get contents of window 1' | tail -5 | cut -c1-200
screencapture -x pics/end.png; ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | head -3; exit 0

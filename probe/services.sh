#!/bin/bash
# The services of Viareto in real apps, on a disposable Mac of GitHub Actions.
[ -n "$GITHUB_ACTIONS" ] || exit 1
echo "== macOS $(sw_vers -productVersion)"; mkdir -p pics t; W=$PWD; GOT=/tmp/viareto-got.txt; : > $GOT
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
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"
settings() { echo "{\"schema_version\":1,\"primary\":{\"type\":\"browser\",\"browser\":\"com.example.one\"},\"alternative\":{\"type\":\"browser\",\"browser\":\"com.example.two\"},\"alternative_key\":\"$1\",\"links\":{\"expand\":false},\"history\":{\"keep\":true}}" > "$D/settings.json"; }
settings fn; echo '{"welcomed":true}' > "$D/memory.json"
quit() { pkill -f Viareto.app/Contents/MacOS; sleep 2; }
start() { /usr/bin/open -g /Applications/Viareto.app; sleep 5; }
new() { sleep "${1:-3}"; local n; n=$(wc -l < $GOT); tail -n +$((SEEN + 1)) $GOT | sed 's/^/    got: /'; [ "$n" = "$SEEN" ] && echo "    got nothing"; SEEN=$n
  python3 - "$D/history.json" <<'P'
import json,sys,os
seen='/tmp/viareto-ids'; old=set(open(seen).read().split()) if os.path.exists(seen) else set()
try: links=json.load(open(sys.argv[1]))['links']
except Exception as e: links=[]
for l in reversed(links):
    if str(l['id']) not in old: print('    source:', json.dumps(l.get('source')), 'for', l['link']); old.add(str(l['id']))
open(seen,'w').write(' '.join(old))
P
}
SEEN=0

cat > t/service.swift <<'X'
import AppKit
// service NAME text|rtf|url VALUE: asks for a service the way an app does.
let a = CommandLine.arguments; let board = NSPasteboard.withUniqueName(); board.clearContents()
switch a[2] {
case "rtf": board.setData(a[3].data(using: .utf8)!, forType: .rtf)
case "url": board.setString(a[3], forType: .URL)
default: board.setString(a[3], forType: .string) }
print("  performed: \(NSPerformService(a[1], board))")
X
swiftc -O -o t/service t/service.swift 2>&1 | grep error
OPEN="Open Links with Viareto"; ASK="Open Links with Viareto Picker…"
sudo xattr -dr com.apple.quarantine "/Applications/Google Chrome.app"; /System/Library/CoreServices/pbs -update; sleep 3; echo "== the services that the system knows"; /System/Library/CoreServices/pbs -dump_pboard 2>/dev/null | grep -i -B12 -A22 'viareto' | grep -i 'NSMenuItem\|default\|NSMessage\|NSPortName\|NSSendTypes\|public\|Context\|BundleId' | head -40
windows() { t/hand windows Viareto; }
echo "== the application does not run"; t/service "$OPEN" text "See https://a.example/cold and https://b.example/cold."; new 5
echo "== it runs"; t/service "$OPEN" text "See https://a.example/warm, www.example.com/b or notes.txt"; new
t/service "$OPEN" rtf '{\rtf1\ansi Read {\field{\*\fldinst{HYPERLINK "https://a.example/behind"}}{\fldrslt the page}} or https://b.example/plain.}'; new
t/service "$OPEN" url "https://a.example/link"; new
echo "  no link"; t/service "$OPEN" text "a shopping list"; new; windows
echo "  the picker"; t/service "$ASK" text "https://a.example/ask https://b.example/ask"; sleep 2; new 1; windows; screencapture -x pics/01-picker.png; osascript -e 'tell application "System Events" to key code 36'; new
front() { osascript -e "tell application \"System Events\" to set frontmost of (first process whose name is \"$1\") to true" 2>&1; sleep 1; }
all() { osascript -e 'tell application "System Events" to keystroke "a" using command down'; sleep 1; }
service() { # APP NAME: chooses the entry in the Services menu of the app
  osascript - "$1" "$2" <<'O' 2>&1 | cut -c1-300 | sed 's/^/    /'
on run {app_name, item_name}
  tell application "System Events" to tell process app_name
    set app_menu to menu 1 of menu bar item 2 of menu bar 1
    click menu bar item 2 of menu bar 1
    delay 1
    click menu item "Services" of app_menu
    delay 1
    set names to name of menu items of menu 1 of menu item "Services" of app_menu
    set found to ""
    repeat with n in names
      if (n as text) contains "Viareto" then set found to found & (n as text) & "; "
    end repeat
    click menu item item_name of menu 1 of menu item "Services" of app_menu
    return "in the menu: " & found
  end tell
end run
O
}
esc() { osascript -e 'tell application "System Events" to key code 53'; sleep 0.5; }
mkdir -p t/files; F=$W/t/files
echo '<html><body style="font-size:30px"><p>Read <a href="https://a.example/hidden">the page</a>, or https://b.example/words, or <a href="mailto:me@a.example">write</a>.</p></body></html>' > "$F/page.html"; textutil -convert rtf "$F/page.html" -output "$F/note.rtf"; printf 'Plain: https://a.example/plain, https://b.example/plain\n' > "$F/plain.txt"
echo "== TextEdit"; /usr/bin/open -a TextEdit "$F/note.rtf"; sleep 5; front TextEdit; all; screencapture -x pics/02-textedit.png; service TextEdit "$OPEN"; new
front TextEdit; service TextEdit "$ASK"; sleep 2; windows; screencapture -x pics/03-textedit-ask.png; osascript -e 'tell application "System Events" to key code 36'; new; esc
echo "== Safari"; (cd "$F"; python3 -m http.server 8123 > /dev/null 2>&1 &); /usr/bin/open -a Safari "http://localhost:8123/page.html"; sleep 12; front Safari; all; screencapture -x pics/04-safari.png; service Safari "$OPEN"; new
front Safari; service Safari "$ASK"; sleep 2; windows; osascript -e 'tell application "System Events" to key code 36'; new; esc
echo "  the context menu"; t/hand in Safari 0.5 0.5 ctrl 1; sleep 1; screencapture -x pics/05-safari-context.png; esc; esc
echo "== Chrome"; timeout_open=1; perl -e "alarm 20; exec @ARGV" /usr/bin/open -a "Google Chrome" --args --no-first-run --no-default-browser-check "http://localhost:8123/page.html"; sleep 15; front "Google Chrome"; all; screencapture -x pics/06-chrome.png; service "Google Chrome" "$OPEN"; new
front "Google Chrome"; service "Google Chrome" "$ASK"; sleep 2; windows; osascript -e 'tell application "System Events" to key code 36'; new; esc
echo "== Terminal"; printf '#!/bin/bash\nclear; echo "https://a.example/terminal"; sleep 600\n' > "$F/line.command"; chmod +x "$F/line.command"; /usr/bin/open -a Terminal "$F/line.command"; sleep 6; front Terminal; all; service Terminal "$OPEN"; new
echo "== Notes"; osascript -e 'tell application "Notes" to activate' > /dev/null 2>&1; sleep 6; screencapture -x pics/07-notes.png
echo "== the menu on the screen"; front TextEdit; all; osascript -e 'tell application "System Events" to tell process "TextEdit"
click menu bar item 2 of menu bar 1
delay 1
click menu item "Services" of menu 1 of menu bar item 2 of menu bar 1
end tell' > /dev/null 2>&1; sleep 1; screencapture -x pics/08-services-menu.png; esc; esc
t/hand in TextEdit 0.2 0.2 ctrl 1; sleep 1; screencapture -x pics/09-textedit-context.png; esc; esc
echo "== the settings of the system"; defaults read pbs 2>&1 | head -20
cp "$D/history.json" pics/ 2>/dev/null; ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | head -5; exit 0

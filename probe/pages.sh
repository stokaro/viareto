#!/bin/bash
# Local pages from the Finder with Viareto as the default browser of a disposable Mac.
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
import UniformTypeIdentifiers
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
case "type":
  NSWorkspace.shared.setDefaultApplication(at: URL(fileURLWithPath: words[1]), toOpen: UTType.html) { error in print("  answer: \(error.map { "\($0)" } ?? "none")"); exit(0) }
  RunLoop.main.run(until: Date(timeIntervalSinceNow: 40)); print("  no answer")
case "is": for s in ["http", "https"] { print("  \(s): \(NSWorkspace.shared.urlForApplication(toOpen: URL(string: s + "://a.example")!)?.lastPathComponent ?? "-")") }
case "files": for (n, t) in [("html", UTType.html), ("xhtml", UTType("public.xhtml")!)] { print("  \(n): \(NSWorkspace.shared.urlForApplication(toOpen: t)?.lastPathComponent ?? "-")") }; for f in words.dropFirst() { print("  \(f): \(NSWorkspace.shared.urlForApplication(toOpen: URL(fileURLWithPath: f))?.lastPathComponent ?? "-")") }
case "cmd": let source = CGEventSource(stateID: .hidSystemState); for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(Int(words[1])!), keyDown: down)!; e.flags = .maskCommand; e.post(tap: .cghidEventTap); usleep(80_000) }
case "key": let source = CGEventSource(stateID: .hidSystemState); for down in [true, false] { CGEvent(keyboardEventSource: source, virtualKey: CGKeyCode(Int(words[1])!), keyDown: down)!.post(tap: .cghidEventTap); usleep(60_000) }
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
settings() { echo "{\"schema_version\":1,\"primary\":{\"type\":\"browser\",\"browser\":\"com.example.one\"},\"alternative\":{\"type\":\"browser\",\"browser\":\"com.example.two\"},\"alternative_key\":\"$1\",\"links\":{\"expand\":false},\"history\":{\"keep\":true},\"rules\":[{\"id\":\"a\",\"name\":\"Private pages\",\"matchers\":[{\"type\":\"prefix\",\"values\":[\"$W/t/private/\"]}],\"target\":{\"type\":\"browser\",\"browser\":\"com.example.two\"}}]}" > "$D/settings.json"; }
settings fn; cat "$D/settings.json" | cut -c1-600; echo '{"welcomed":true}' > "$D/memory.json"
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
echo "== the default browser"; t/hand is; t/hand files; SEEN=0
mkdir -p t/pages t/private; P="$W/t/pages/zloty 本 #1 100%.html"; X="$W/t/pages/second page.xhtml"; V="$W/t/private/a.html"; U="$HOME/Documents/own page.html"
for f in "$P" "$V" "$U"; do echo '<title>A page</title><p>text' > "$f"; done; echo '<html xmlns="http://www.w3.org/1999/xhtml"><head><title>X</title></head><body/></html>' > "$X"
xattr "$P" "$V" "$U"; ls -le@ "$V"
N=10; shot() { N=$((N + 1)); screencapture -x "pics/$N-$1.png"; }
finder() { /usr/bin/open -R "$1"; sleep 3; osascript -e 'tell application "System Events" to set frontmost of process "Finder" to true' 2>&1 | cut -c1-100; sleep 1; shot selected; t/hand cmd 31; sleep 5; shot opened; }
titles() { osascript -e 'tell application "System Events" to get name of every window of (every process whose visible is true)' 2>&1 | cut -c1-200; }
why() { log show --last 12s --style compact --info --predicate '(process == "Finder" OR process == "launchservicesd" OR process == "CoreServicesUIAgent" OR process == "viareto" OR process == "tccd" OR process == "syspolicyd") AND (eventMessage CONTAINS[c] "html" OR eventMessage CONTAINS "-54" OR eventMessage CONTAINS[c] "denied" OR eventMessage CONTAINS[c] "viareto" OR eventMessage CONTAINS[c] "permission")' 2>/dev/null | cut -c1-330 | tail -${1:-25}; }
claim() { (t/hand default "$1" &) ; sleep 6; osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 4; t/hand is; t/hand files; }
echo "== Safari is the default one"; finder "$V"; titles; osascript -e 'tell application "Safari" to quit' 2>&1 | cut -c1-80; sleep 2
echo "== the test browser is the default one"; claim "/Applications/Test one.app"; finder "$V"; new 2; titles
echo "== Viareto"; start; claim /Applications/Viareto.app
echo "== open"; /usr/bin/open "$V"; echo "  exit $?"; new 4; /usr/bin/open "$P"; echo "  exit $?"; new 4
echo "== Finder"; finder "$V"; new 3; why 12; titles
echo "== Finder, a page in Documents"; finder "$U"; new 3
echo "== Finder, a name with everything"; finder "$P"; new 3
echo "== XHTML, open and Finder with Viareto"; /usr/bin/open -a Viareto "$X"; new 4; 
quit; echo "== nothing runs"; finder "$U"; new 8
echo "== a file that is not there"; /usr/bin/open "file://$W/t/pages/gone.html"; echo "  exit $?"; new 4
exit 0

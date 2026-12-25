#!/bin/bash
# The self-check on a disposable Mac of GitHub Actions, with a broken setup.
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
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; CLI=/Applications/Viareto.app/Contents/MacOS/viareto-cli
settings() { echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.example.one"},"links":{"expand":false},"history":{"keep":true}}' > "$D/settings.json"; }
settings; echo '{"welcomed":true}' > "$D/memory.json"
doctor() { local a b; a=$(python3 -c 'import time;print(time.time())'); "$@" > t/doctor.txt 2> t/doctor.err; local code=$?; b=$(python3 -c 'import time;print(time.time())'); python3 -c "print('  exit $code after %.2f s' % ($b - $a))"; sed 's/^/    /' t/doctor.txt t/doctor.err; }
problems() { doctor "$@" | awk '/exit /{print} /FAILED|unknown/{p=1;print;next} /^    [^ ]/{p=0} p{print}'; }
quit() { pkill -f Viareto.app/Contents/MacOS/viareto; sleep 2; }
echo "== from the build folder, nothing is registered"; problems target/debug/viareto-cli doctor
ls target/bundle/Viareto.app/Contents/MacOS
echo "== in Applications, not the default, not running"; doctor $CLI doctor --test-link
echo "== running"; /usr/bin/open -g /Applications/Viareto.app; sleep 5; problems $CLI doctor
(t/hand default /Applications/Viareto.app &) ; sleep 6
osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 4; t/hand is
echo "== the default and running, with a test link"; doctor $CLI doctor --test-link; echo "  the browser got: $(cat $GOT)"; find "$D" | sort | sed 's/^/    /'
echo "== the application starts for the link"; quit; problems $CLI doctor; quit; doctor $CLI doctor --test-link | tail -4; echo "  the browser got: $(cat $GOT)"
echo "== the application hangs"; P=$(pgrep -f Viareto.app/Contents/MacOS/viareto | head -1); kill -STOP $P; problems $CLI doctor; kill -CONT $P
echo "== a damaged file of settings"; quit; echo '{ "schema_version": 1, "primary": ' > "$D/settings.json"; problems $CLI doctor; ls "$D"
echo "== a newer file"; echo '{ "schema_version": 99 }' > "$D/settings.json"; problems $CLI doctor
echo "== a browser that is gone, a rule for a profile that is gone"
echo '{"schema_version":1,"primary":{"type":"browser","browser":"com.example.gone"},"rules":[{"id":"a","name":"Work","matchers":[{"type":"domain","values":["a.example"]}],"target":{"type":"browser","browser":"com.google.Chrome","profile":"Profile 9"}}]}' > "$D/settings.json"; problems $CLI doctor
echo "== the profiles of Chrome cannot be read"; settings; C="$HOME/Library/Application Support/Google/Chrome"; mkdir -p "$C"; ls "$C" | head -3; chmod 000 "$C"; problems $CLI doctor; chmod 700 "$C"
echo "== the page in the settings"; settings; echo '{"welcomed":true,"settings_page":"diagnostics"}' > "$D/memory.json"; /usr/bin/open /Applications/Viareto.app; sleep 5; /usr/bin/open /Applications/Viareto.app; sleep 5
ax() { osascript -e "tell application \"System Events\" to tell process \"Viareto\" to $1" 2>&1 | cut -c1-1500; }
ax 'get name of windows'; ax 'get name of every button of toolbar 1 of window 1'
ax 'click (first button of toolbar 1 of window 1 whose name is "Diagnostics")' | cut -c1-80; sleep 4; screencapture -x pics/page.png
ax 'get value of every static text of entire contents of window 1' | cut -c1-1200
cat > t/ax.swift <<'S'
import AppKit
// Presses the button with this title in the window of Viareto, or lists the elements.
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
let words = Array(CommandLine.arguments.dropFirst())
let app = NSWorkspace.shared.runningApplications.first { $0.localizedName == "Viareto" }!
var done = false
func walk(_ e: AXUIElement, _ depth: Int) {
  let role = get(e, "AXRole") as? String ?? "", title = get(e, "AXTitle") as? String ?? "", said = get(e, "AXDescription") as? String ?? "", value = get(e, "AXValue") as? String ?? ""
  if words[0] == "list" { if role != "AXGroup" { print(String(repeating: " ", count: depth) + "\(role) '\(title)' '\(said)' \(value.prefix(160))") } }
  else if role == "AXButton" && title == words[1] && !done { done = true; print("  pressed \(title): \(AXUIElementPerformAction(e, "AXPress" as CFString).rawValue)") }
  for c in (get(e, "AXChildren") as? [AXUIElement] ?? []) { walk(c, depth + 1) }
}
for w in (get(AXUIElementCreateApplication(app.processIdentifier), "AXWindows") as? [AXUIElement] ?? []) { walk(w, 1) }
S
swiftc -O -o t/ax t/ax.swift 2>&1 | grep error
t/ax list > t/list.txt; grep -v "AXMenu" t/list.txt | cut -c1-260 | head -90
t/ax press "Send Test Link"; sleep 5; screencapture -x pics/tested.png; t/ax list | grep -i "test link\|came from" | cut -c1-300; echo "  the browser got: $(cat $GOT)"
echo "== the default goes to another browser while the page is open"; (t/hand default "/Applications/Test two.app" &) ; sleep 6
osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 4; t/hand is
t/ax press "Check Again"; sleep 4; screencapture -x pics/lost.png; t/ax list | grep "AXStaticText\|AXButton" | cut -c1-260 | head -40
t/ax press "Send Test Link"; sleep 4; screencapture -x pics/refused.png; t/ax list | grep -i "not sent" | cut -c1-300; echo "  the browsers got: $(cat $GOT)"
echo "== the button of the problem"; t/ax press "Make Default…"; sleep 5; screencapture -x pics/asks.png
osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 5; t/hand is; screencapture -x pics/solved.png; t/ax list | grep "AXStaticText" | cut -c1-200 | head -8
echo "== the application was moved away"; quit; sudo mv /Applications/Viareto.app /Applications/Other.app; sleep 2; problems target/debug/viareto-cli doctor; problems /Applications/Other.app/Contents/MacOS/viareto-cli doctor

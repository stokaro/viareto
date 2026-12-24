#!/bin/bash
# Viareto as the default browser of a disposable Mac of GitHub Actions: links from real apps, with and without keys.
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
echo "== the default browser"; t/hand is; start
(t/hand default /Applications/Viareto.app &) ; sleep 6; screencapture -x pics/00-question.png
osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 5; t/hand is
echo "== two links at once, the application runs"; /usr/bin/open "https://a.example/run-1" & /usr/bin/open "https://a.example/run-2" & wait; new 4; echo "    programs: $(pgrep -f Viareto.app/Contents/MacOS | wc -l)"
quit; echo "== two links at once, the application does not run"; /usr/bin/open "https://a.example/cold-1" & /usr/bin/open "https://a.example/cold-2" & wait; new 8; echo "    programs: $(pgrep -f Viareto.app/Contents/MacOS | wc -l)"
echo "== senders without a click"
echo "  the command open"; /usr/bin/open "https://a.example/open"; new
echo "  a program without a window"; t/hand open "https://a.example/program"; new
echo "  a job of launchd"; launchctl submit -l com.example.job -- "$W/t/hand" open "https://a.example/job"; sleep 3; launchctl remove com.example.job; new 1
echo "  python"; python3 -c 'import webbrowser; webbrowser.open("https://a.example/python")'; new
# The files with links
mkdir -p t/files; F=$W/t/files
page() { python3 -c 'import sys; print("<html><body>" + "".join("<p><a href=\"%s\" style=\"font-size:40px\">A long line of text that is one link, from the left to the right side of the page</a></p>" % sys.argv[1] for _ in range(20)) + "</body></html>")' "$1"; }
page "https://a.example/textedit" > t/note.html; textutil -convert rtf t/note.html -output "$F/note.rtf"
t/hand pdf "https://a.example/preview" "$F/page.pdf"
printf '<?xml version="1.0" encoding="UTF-8"?><!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd"><plist version="1.0"><dict><key>URL</key><string>https://a.example/finder</string></dict></plist>' > "$F/finder.webloc"
{ printf 'From: A <a@a.example>\nTo: B <b@b.example>\nSubject: Links\nDate: Thu, 24 Dec 2026 10:00:00 +0000\nMessage-ID: <1@a.example>\nMIME-Version: 1.0\nContent-Type: text/html; charset=utf-8\n\n'; page "https://a.example/mail"; } > "$F/mail.eml"
printf '#!/bin/bash\nclear; for i in {1..60}; do echo "https://a.example/terminal"; done; sleep 600\n' > "$F/lines.command"; chmod +x "$F/lines.command"
try() { local owner=$1 x=$2 y=$3 keys=$4 count=$5; echo "    $owner, keys $keys"; osascript -e "tell application \"System Events\" to set frontmost of (first process whose name is \"$owner\") to true" > /dev/null 2>&1; sleep 1; t/hand in "$owner" "$x" "$y" "$keys" "$count"; new; }
echo "== TextEdit"; /usr/bin/open -a TextEdit "$F/note.rtf"; sleep 5; try TextEdit 0.4 0.5 - 1; screencapture -x pics/01-textedit.png
echo "== Preview"; /usr/bin/open -a Preview "$F/page.pdf"; sleep 5; try Preview 0.5 0.6 - 1; screencapture -x pics/02-preview.png
echo "== Finder"; osascript -e "tell application \"Finder\" to open POSIX file \"$F/finder.webloc\"" 2>&1 | cut -c1-100; new
echo "== Terminal"; /usr/bin/open -a Terminal "$F/lines.command"; sleep 6; try Terminal 0.1 0.5 cmd 2; screencapture -x pics/03-terminal.png
echo "== Mail"; /usr/bin/open -a Mail "$F/mail.eml"; sleep 12; screencapture -x pics/04-mail.png; t/hand windows Mail; try Mail 0.4 0.7 - 1
osascript -e 'tell application "Mail" to quit' > /dev/null 2>&1 &
echo "== Thunderbird, LibreOffice, Slack, Element"; brew install --quiet --cask thunderbird libreoffice slack element iterm2 > t/brew.log 2>&1; tail -2 t/brew.log; for a in Thunderbird LibreOffice Slack Element iTerm; do sudo xattr -dr com.apple.quarantine "/Applications/$a.app"; done
/usr/bin/open -a Thunderbird "$F/mail.eml"; sleep 25; screencapture -x pics/05-thunderbird.png; t/hand windows Thunderbird; try Thunderbird 0.4 0.7 - 1; screencapture -x pics/06-thunderbird.png
page "https://a.example/office" > "$F/office.html"; /usr/bin/open -a LibreOffice --args --norestore --writer "$F/office.html"; sleep 30; screencapture -x pics/07-office.png; t/hand windows LibreOffice; try LibreOffice 0.4 0.6 cmd 1
/usr/bin/open -a Slack; sleep 20; screencapture -x pics/08-slack.png; t/hand windows Slack
/usr/bin/open -a Element; sleep 20; screencapture -x pics/09-element.png; t/hand windows Element
sed 's/terminal"/iterm"/' "$F/lines.command" > "$F/iterm.command"; chmod +x "$F/iterm.command"; /usr/bin/open -a iTerm "$F/iterm.command"; sleep 8; screencapture -x pics/10-iterm.png; try iTerm2 0.1 0.5 cmd 1; screencapture -x pics/11-iterm.png
echo "== the keys"
for key in fn shift ctrl alt cmd; do
  case $key in ctrl) name=control;; cmd) name=meta;; *) name=$key;; esac
  quit; settings $name; start; echo "  the key is $name"
  try TextEdit 0.4 0.5 $key 1; osascript -e 'tell application "System Events" to key code 53'
  try Preview 0.5 0.6 $key 1; osascript -e 'tell application "System Events" to key code 53'
  if [ $key = cmd ]; then try Terminal 0.1 0.5 cmd 2; else try Terminal 0.1 0.5 "cmd,$key" 2; fi; osascript -e 'tell application "System Events" to key code 53'
  try Thunderbird 0.4 0.7 $key 1; osascript -e 'tell application "System Events" to key code 53'
done
screencapture -x pics/12-end.png; ls -t ~/Library/Logs/DiagnosticReports 2>/dev/null | head -5; exit 0

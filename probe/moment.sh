#!/bin/bash
# The running browser, the one used last and a short list, on a disposable Mac of GitHub Actions.
. probe/setup.sh
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; V=/Applications/Viareto.app; CLI=$V/Contents/MacOS/viareto-cli
cat > t/wbrowser.swift <<'S'
import AppKit
// A browser that writes down what it gets. It has a window only while somebody wants one.
class Delegate: NSObject, NSApplicationDelegate {
  var window: NSWindow?; var sources: [DispatchSourceSignal] = []
  func on(_ s: Int32, _ f: @escaping () -> Void) { signal(s, SIG_IGN); let d = DispatchSource.makeSignalSource(signal: s, queue: .main); d.setEventHandler(handler: f); d.resume(); sources.append(d) }
  func applicationDidFinishLaunching(_ n: Notification) {
    on(SIGUSR1) { if self.window == nil { let w = NSWindow(contentRect: NSRect(x: 200, y: 200, width: 600, height: 300), styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false); w.isReleasedWhenClosed = false; w.title = "Window"; self.window = w }
      self.window!.deminiaturize(nil); self.window!.makeKeyAndOrderFront(nil); NSApplication.shared.activate(ignoringOtherApps: true) }
    on(SIGUSR2) { self.window?.close(); self.window = nil }
    on(SIGWINCH) { self.window?.miniaturize(nil) }
  }
  func application(_ application: NSApplication, open urls: [URL]) {
    let file = fopen("/tmp/viareto-got.txt", "a")!
    for url in urls { fputs("\(Bundle.main.bundleIdentifier!.split(separator: ".").last!) \(url.absoluteString)\n", file) }
    fclose(file)
  }
}
let delegate = Delegate(); NSApplication.shared.delegate = delegate; NSApplication.shared.setActivationPolicy(.regular); NSApplication.shared.run()
S
swiftc -O -o t/wbrowser t/wbrowser.swift 2>&1 | grep error
R=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
for name in wone wtwo wthree; do B="/Applications/Test $name.app/Contents"; sudo mkdir -p "$B/MacOS"; sudo cp t/wbrowser "$B/MacOS/$name"
  sudo cp "/Applications/Test one.app/Contents/Info.plist" "$B/Info.plist"; sudo plutil -replace CFBundleIdentifier -string com.example.$name "$B/Info.plist"; sudo plutil -replace CFBundleName -string "Test $name" "$B/Info.plist"; sudo plutil -replace CFBundleExecutable -string $name "$B/Info.plist"; sudo plutil -remove LSUIElement "$B/Info.plist"
  sudo codesign --force -s - "/Applications/Test $name.app" 2>/dev/null; $R -f "/Applications/Test $name.app"; done
b() { printf '{"type":"browser","browser":"%s"}' $1; }
all="\"among\":[$(b com.example.wone),$(b com.example.wtwo)],\"otherwise\":$(b com.example.wthree)"; real="\"among\":[$(b org.mozilla.firefox),$(b com.apple.Safari),$(b com.google.Chrome)],\"otherwise\":$(b com.example.wthree)"
cat > "$D/settings.json" <<J
{"schema_version":1,"primary":{"type":"running",$all},"links":{"expand":false},"history":{"keep":true},"rules":[
{"id":"l","name":"Last","matchers":[{"type":"domain","values":["last.example"]}],"target":{"type":"last-used",$all}},
{"id":"r","name":"Real","matchers":[{"type":"domain","values":["real.example"]}],"target":{"type":"running",$real}},
{"id":"q","name":"Real last","matchers":[{"type":"domain","values":["reallast.example"]}],"target":{"type":"last-used",$real}},
{"id":"s","name":"Short","matchers":[{"type":"domain","values":["short.example"]}],"target":{"type":"shortlist","among":[$(b com.example.wtwo),$(b com.example.gone)]}}]}
J
echo '{"welcomed":true}' > "$D/memory.json"
lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }
got() { for i in $(seq 100); do [ $(wc -l < $GOT) -gt $1 ] && break; sleep 0.05; done; tail -n +$(($1 + 1)) $GOT | sed 's/^/    /'; }
send() { local g=$(wc -l < $GOT); echo "  want $1:"; lim 20 /usr/bin/open -g -a $V "$2"; got $g; sleep 1; }
tell() { pkill -$2 -x $1; sleep 2; }
/usr/bin/open -g --stderr /tmp/viareto-err.txt $V; sleep 6
echo "== nothing runs"; send wthree https://run.example/1; send wthree https://last.example/1; send wtwo https://short.example/1
echo "== two runs without a window, and got the last link"; send wthree https://run.example/2; send wtwo https://last.example/2
echo "== one runs without a window"; lim 20 /usr/bin/open -a "/Applications/Test wone.app"; sleep 3; send wthree https://run.example/3; send wone https://last.example/3
echo "== a window of two"; tell wtwo USR1; send wtwo https://run.example/4; send wtwo https://last.example/4
echo "== minimized"; tell wtwo WINCH; send wtwo https://run.example/5
echo "== hidden"; tell wtwo USR1; osascript -e 'tell application "System Events" to set visible of (first process whose name is "wtwo") to false' 2>&1 | cut -c1-120; sleep 1; send wtwo https://run.example/6
echo "== a window of one too"; tell wone USR1; send wone https://run.example/7; send wone https://last.example/7
echo "== both closed"; tell wone USR2; tell wtwo USR2; send wthree https://run.example/8
echo "== real browsers"; route() { echo "  $1"; $CLI route https://real.example/ | tail -1 | cut -c1-200; }
printf '<title>One</title><h1>One</h1>' > t/one.html
route "want Test wthree"; lim 30 /usr/bin/open -a Safari "file://$PWD/t/one.html"; sleep 8; route "want Safari"
"/Applications/Firefox.app/Contents/MacOS/firefox" -profile "$(mktemp -d)" "file://$PWD/t/one.html" > /dev/null 2>&1 & sleep 15; route "want Firefox"
echo "  the last one is Firefox"; lim 20 /usr/bin/open -g -a $V https://reallast.example/1; sleep 4
lim 20 /usr/bin/open -a Safari; sleep 2; echo "  the last one is Safari"; lim 20 /usr/bin/open -g -a $V https://reallast.example/2; sleep 4
$CLI history 2>/dev/null | head -5; python3 - "$D/history.json" <<'P'
import json, sys
for e in json.load(open(sys.argv[1])).get("entries", [])[:12]: print("   ", json.dumps(e)[:260])
P
/usr/bin/open $V; sleep 4; screencapture -x pics/settings.png; cat /tmp/viareto-err.txt; pkill -x viareto

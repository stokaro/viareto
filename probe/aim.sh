#!/bin/bash
[ -n "$GITHUB_ACTIONS" ] || exit 1
mkdir -p pics; lim() { perl -e 'alarm shift; exec @ARGV' "$@"; }; sw_vers -productVersion
n=0; shot() { n=$((n+1)); lim 20 screencapture -x pics/$(printf %02d $n)-$1.png; }
defaults write com.apple.WindowManager EnableStandardClickToShowDesktop -bool false; killall WindowManager 2>/dev/null
cargo xtask bundle > pics/bundle.log 2>&1 || { tail -30 pics/bundle.log; exit 1; }
APP=/Applications/Viareto.app; ditto target/bundle/Viareto.app $APP; CLI=$APP/Contents/MacOS/viareto-cli
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; echo '{"welcomed":true}' > "$D/memory.json"
register=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
log=$PWD/links.txt; : > "$log"
fake() {
  local app="/Applications/$1.app"
  printf 'on run\nend run\non open location link\n do shell script "echo %s: " & quoted form of link & " >> %s"\nend open location\n' "$1" "'$log'" > fake.applescript
  osacompile -s -o "$app" fake.applescript; plutil -replace CFBundleIdentifier -string $2 "$app/Contents/Info.plist"; plutil -replace CFBundleName -string "$1" "$app/Contents/Info.plist"; plutil -replace LSUIElement -bool true "$app/Contents/Info.plist"
  plutil -insert CFBundleURLTypes -json '[{"CFBundleURLName":"Web","CFBundleURLSchemes":["http","https"]}]' "$app/Contents/Info.plist"
  plutil -insert CFBundleDocumentTypes -json '[{"CFBundleTypeName":"Page","CFBundleTypeRole":"Viewer","LSItemContentTypes":["public.html"]}]' "$app/Contents/Info.plist"
  codesign --force --sign - "$app" 2>&1; "$register" -f "$app"
}
fake "Alpha Browser" com.example.alpha; fake "Beta Browser" com.example.beta; "$register" -f $APP
swiftc -o hand probe/hand.swift 2>&1 | grep error; swiftc -o ax probe/ax.swift 2>&1 | grep error
set_to() { pkill -x viareto; sleep 1; echo "{\"schema_version\":2,\"primary\":{\"type\":\"prompt\"},\"links\":{\"expand\":false},\"history\":{\"keep\":true},\"picker\":{\"layout\":\"$1\",\"last_choice\":$2},\"browsers\":[{\"target\":{\"type\":\"browser\",\"browser\":\"com.example.alpha\"},\"shown\":true,\"letter\":\"q\"},{\"target\":{\"type\":\"browser\",\"browser\":\"com.example.beta\"},\"shown\":true}],\"rules\":[]}" > "$D/settings.json"; open -g $APP; sleep 5; }
# An app in front that hands a link over, as after a click in it.
cat > app.swift <<'SW'
import AppKit
class D: NSObject, NSApplicationDelegate { func applicationDidFinishLaunching(_ n: Notification) {
  let w = NSWindow(contentRect: NSRect(x: 100, y: 100, width: 300, height: 100), styleMask: [.titled], backing: .buffered, defer: false); w.title = "Clicker"; w.makeKeyAndOrderFront(nil); keep = w; NSApp.activate(ignoringOtherApps: true)
  DistributedNotificationCenter.default().addObserver(forName: .init("click"), object: nil, queue: .main) { n in if let s = n.object as? String, let u = URL(string: s) { NSApp.activate(ignoringOtherApps: true); DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { NSWorkspace.shared.open([u], withApplicationAt: URL(fileURLWithPath: "/Applications/Viareto.app"), configuration: .init()) } } } }
  var keep: NSWindow? }
let d = D(); NSApplication.shared.setActivationPolicy(.regular); NSApp.delegate = d; NSApp.run()
SW
mkdir -p Clicker.app/Contents/MacOS; swiftc -o Clicker.app/Contents/MacOS/Clicker app.swift 2>&1 | grep error
echo '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.example.clicker</string><key>CFBundleExecutable</key><string>Clicker</string><key>CFBundleName</key><string>Clicker</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' > Clicker.app/Contents/Info.plist
codesign --force --sign - Clicker.app 2>&1; open Clicker.app; sleep 3
cat > send.swift <<'SW'
import Foundation
DistributedNotificationCenter.default().postNotificationName(.init("click"), object: CommandLine.arguments[1], userInfo: nil, deliverImmediately: true)
SW
swiftc -o send send.swift 2>&1 | grep error
link() { : > "$log"; ./send "https://$1/"; }
opened() { sleep 2; echo "  opened: $(cat "$log" | tr '\n' ' ')"; }
set_to row false; $CLI browsers | head -8
echo "== a double click, then a click"; ./hand at 700 420; link a.example; ./hand picker wait 120 click open; shot row; opened; ./hand wait 900 click open; opened
echo "== the pointer goes to the second one"; ./hand at 700 420; link b.example; ./hand picker wait 700 by 82 2; shot second; ./hand click open; opened
echo "== the edge of the screen"; ./hand at 1 420; link c.example; ./hand picker wait 600; shot edge; ./hand key 53 open; opened
echo "== typing in the row"; ./hand at 700 420; link d.example; ./hand picker wait 300 type b wait 500; shot typed; ./hand type "eta" wait 300; shot typed; ./hand key 36 wait 300 open; opened
echo "== typing and Return at once"; link e.example; ./hand picker wait 300 type beta key 36 wait 500 open; opened
echo "== the letter of the user"; link f.example; ./hand picker wait 300 type q wait 300 open; opened
echo "== the check box and a second link"; link g.example; ./hand picker wait 300; ./ax Viareto list | head -40; ./ax Viareto press "Always use my choice for g.example"; ./hand type 2 wait 300 open; opened; link g.example; ./hand wait 1500 open; opened; $CLI rules list 2>/dev/null | head -5
echo "== the list with the last choice"; set_to list true; ./hand at 700 420; link h.example; ./hand picker wait 500; shot list; ./hand type 2 wait 300 open; opened; link h.example; ./hand picker wait 600; shot list-last; ./hand click open; opened; grep -o '"chosen".*' "$D/memory.json"
echo "== in the list with a text"; link i.example; ./hand picker wait 300 type alp wait 500; shot list-typed; ./ax Viareto list | grep -v "AXButton" | head -20; ./hand key 53 wait 400 open key 53 wait 300 open; opened
echo "== a link that nobody asked for"; ./hand at 700 420; : > "$log"; open -g -a $APP "https://j.example/"; ./hand picker wait 500; shot quiet; ./hand type 1 wait 300 open; opened
true

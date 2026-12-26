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
key() { osascript -e "tell application \"System Events\" to $1"; sleep ${2:-1.6}; }
burst() { for i in $(seq -w 1 ${2:-10}); do screencapture -x -R 0,540,1024,180 pics/$1-$i.png; sleep 0.4; done; }
one() { sleep ${2:-0.3}; screencapture -x -R 0,540,1024,180 pics/$1.png; }
set_to row false
/System/Library/CoreServices/VoiceOver.app/Contents/MacOS/VoiceOverStarter; sleep 8; key 'key code 9' 3; shot after-v
./hand at 150 220; link a.example; ./hand picker; burst a-row 8; shot row
./hand key 124; one b-right 1.5; ./hand type beta; burst c-found 10; shot found; ./hand key 53; burst d-cleared 8
./hand key 125; one e-down 1.5; ./hand key 49; one f-space 1.5; ./hand key 53 open
set_to list true; ./hand at 150 120; link b.example; ./hand picker; burst g-list 8; shot list
./hand key 125; one h-down 1.5; ./hand type cha; burst i-none 8; ./hand key 51 key 51 key 51 type s; burst j-s 8; shot list-found; ./hand key 53 key 53 open
true

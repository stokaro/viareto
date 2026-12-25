#!/bin/bash
# Another app takes the links from Viareto, on a disposable Mac of GitHub Actions.
. probe/setup.sh
D="$HOME/Library/Application Support/Viareto"; mkdir -p "$D"; CLI=/Applications/Viareto.app/Contents/MacOS/viareto-cli
echo '{"schema_version":1,"links":{"expand":false}}' > "$D/settings.json"; echo '{"welcomed":true}' > "$D/memory.json"
cat > t/ax.swift <<'S'
import AppKit
// ax APP list | press TITLE | act WORD: lists the elements with their actions, presses a button, or does the first action with this word.
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
let words = Array(CommandLine.arguments.dropFirst())
let app = NSWorkspace.shared.runningApplications.first { $0.localizedName == words[0] || $0.bundleIdentifier == words[0] }
guard let app else { print("  \(words[0]) does not run"); exit(1) }
var done = false
func walk(_ e: AXUIElement, _ depth: Int) {
  if done || depth > 22 { return }
  let role = get(e, "AXRole") as? String ?? "", title = get(e, "AXTitle") as? String ?? "", said = get(e, "AXDescription") as? String ?? "", value = get(e, "AXValue").map { "\($0)" } ?? ""
  var names: CFArray?; AXUIElementCopyActionNames(e, &names); let actions = (names as? [String] ?? [])
  if words[1] == "list" { print(String(repeating: " ", count: depth) + "\(role) '\(title)' '\(said)' \(value.prefix(200)) \(actions.filter { $0 != "AXScrollToVisible" && $0 != "AXShowMenu" }.map { $0.replacingOccurrences(of: "\n", with: "|") })") }
  else if words[1] == "press", title == words[2] || said == words[2] { done = true; print("  pressed \(words[2]): \(AXUIElementPerformAction(e, "AXPress" as CFString).rawValue)") }
  else if words[1] == "act", let action = actions.first(where: { $0.contains(words[2]) }) { done = true; print("  did \(action.prefix(60).replacingOccurrences(of: "\n", with: "|")): \(AXUIElementPerformAction(e, action as CFString).rawValue)") }
  for c in (get(e, "AXChildren") as? [AXUIElement] ?? []) { walk(c, depth + 1) }
}
let root = AXUIElementCreateApplication(app.processIdentifier)
for w in (get(root, "AXWindows") as? [AXUIElement] ?? []) { walk(w, 1) }
if words[1] == "list", let bar = get(root, "AXExtrasMenuBar") { for c in (get(bar as! AXUIElement, "AXChildren") as? [AXUIElement] ?? []) { print("  item '\(get(c, "AXDescription") ?? "" as AnyObject)' '\(get(c, "AXTitle") ?? "" as AnyObject)' help '\(get(c, "AXHelp") ?? "" as AnyObject)'") } }
if !done && words[1] != "list" { print("  no \(words[2])") }
S
swiftc -O -o t/ax t/ax.swift 2>&1 | grep error
NC=com.apple.notificationcenterui
consent() { sleep 5; osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120; sleep 4; t/hand is; }
item() { t/ax Viareto list | grep '^  item'; }
run() { /usr/bin/open -g --stderr /tmp/viareto-err.txt /Applications/Viareto.app; sleep 5; }
bar() { screencapture -x t/s.png; W1=$(sips -g pixelWidth t/s.png | awk '/pixelWidth/{print $2}'); cp t/s.png pics/$1.png; }
echo "== the notifications of this machine"; U=gui/$(id -u); P=/System/Library/LaunchAgents/com.apple.notificationcenterui.plist
ps -axo pid,args | grep -i "usernoted\|NotificationCenter" | grep -v grep | cut -c1-160; launchctl print-disabled $U | grep -i notif
launchctl enable $U/com.apple.notificationcenterui.agent; launchctl enable $U/com.apple.notificationcenterui; launchctl bootstrap $U $P; sleep 3; launchctl load -w $P 2>&1 | head -3; sleep 5
ps -axo pid,args | grep -i "usernoted\|NotificationCenter" | grep -v grep | cut -c1-160
echo "== Test one is the default, then Viareto by its own button"
(t/hand default "/Applications/Test one.app" &) ; consent
/usr/bin/open --stderr /tmp/viareto-err.txt /Applications/Viareto.app; sleep 6; /usr/bin/open /Applications/Viareto.app; sleep 5; bar settings
t/ax Viareto press "Make Default…"; consent; for n in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do t/ax $NC list 2>/dev/null | grep -q "Name:Allow" && { echo "  the question came after $n s"; break; }; sleep 1; done; bar asks-notices
echo "-- what the system asks"; t/ax $NC list | head -20
t/ax $NC act "Name:Allow"; sleep 1; t/ax $NC list | head -20; bar allowing; t/ax $NC act "Name:Allow"; sleep 3; bar allowed; item
t/ax Viareto list | grep -i "warn\|notice\|default" | cut -c1-260
clear_others() { for n in 1 2 3 4 5; do t/ax $NC list 2>/dev/null | grep -q "Name:Close" || break; t/ax $NC act "Name:Close"; sleep 1.5; done; }
notice() { for n in $(seq 1 24); do t/ax $NC list 2>/dev/null | grep -q 'no longer the default' && { echo "  the notice came after about $n half seconds"; break; }; sleep 0.3; done; bar $1; t/ax $NC list 2>/dev/null | grep "Viareto" | cut -c1-420; }
clear_others; echo "== another app takes the links"; (t/hand default "/Applications/Test two.app" &) ; sleep 6
osascript -e 'tell application "System Events" to tell process "CoreServicesUIAgent" to click (first button of window 1 whose name starts with "Use")' 2>&1 | cut -c1-120
notice notice; t/hand is
t/ax $NC list | head -20; item; cat "$D/memory.json"; echo
echo "== a press on the notice"; t/ax $NC press "Viareto, Viareto is no longer the default browser, Test two is the default browser, so the links that you click do not come to Viareto."; sleep 4; bar pressed; t/ax Viareto list | grep -i "default" | cut -c1-260 | head -5
echo "== the settings are closed, the links come back, and are lost again"; t/ax Viareto act AXCancel; 
t/ax Viareto press "Make Default…"; consent; sleep 6; item
(t/hand default "/Applications/Test two.app" &) ; consent; notice notice2
t/ax $NC act "Name:Do Not Warn Me"; sleep 3; item; cat "$D/settings.json"; echo; bar quiet
echo "== a loss while Viareto does not run"; echo '{"schema_version":1,"links":{"expand":false}}' > "$D/settings.json"; sleep 2; t/ax Viareto press "Make Default…"; consent; sleep 3; pkill -f Viareto.app/Contents/MacOS/viareto; sleep 2; (t/hand default "/Applications/Test one.app" &) ; consent; run; notice start; item
t/ax $NC act "Name:Make Default"; consent; sleep 6; item; t/ax $NC list | head
echo "== the links go back"; cat "$D/memory.json"; echo; /usr/bin/open /Applications/Viareto.app; sleep 5
osascript -e 'tell application "System Events" to tell process "Viareto" to click (first button of toolbar 1 of window 1 whose name is "Advanced")' 2>&1 | cut -c1-80; sleep 2; bar advanced
t/ax Viareto press "Give the Links Back…"; sleep 2; bar giveback; t/ax Viareto list | grep -i "links" | cut -c1-300 | head -5
t/ax Viareto press "Give Back"; consent; sleep 6; item; t/ax $NC list | head -5; cat "$D/memory.json"; echo; bar given; $CLI default-browser; $CLI default-browser --json; $CLI default-browser remove

echo "== what it said"; cat /tmp/viareto-err.txt; log show --last 12m --style compact --predicate 'process == "usernoted" OR subsystem == "com.apple.UserNotifications"' 2>/dev/null | grep "com.stokaro.viareto" | grep "Presenting\|Added\|Removing\|Removed\|Requested\|esponse\|rror" | cut -c12-300 | head -60

import AppKit
// saf menu | tree | press ID-or-TITLE | wins : looks at Safari through Accessibility.
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
func text(_ e: AXUIElement, _ a: String) -> String { get(e, a) as? String ?? "" }
func kids(_ e: AXUIElement) -> [AXUIElement] { get(e, "AXChildren") as? [AXUIElement] ?? [] }
let words = Array(CommandLine.arguments.dropFirst())
let name = ProcessInfo.processInfo.environment["APP"] ?? "com.apple.Safari"
guard let app = NSRunningApplication.runningApplications(withBundleIdentifier: name).first else { print("  \(name) does not run"); exit(1) }
let root = AXUIElementCreateApplication(app.processIdentifier)
AXUIElementSetMessagingTimeout(root, 10)
if !AXIsProcessTrusted() { print("  not trusted") }
func line(_ e: AXUIElement, _ depth: Int) {
  let value = get(e, "AXValue").map { "\($0)" } ?? ""
  let marks = [("AXMenuItemCmdChar", "key"), ("AXMenuItemCmdModifiers", "mods"), ("AXEnabled", "on")].compactMap { (a, n) in get(e, a).map { "\(n)=\($0)" } }.joined(separator: " ")
  print(String(repeating: " ", count: depth) + "\(text(e, "AXRole")) id='\(text(e, "AXIdentifier"))' '\(text(e, "AXTitle"))' '\(text(e, "AXDescription"))' \(value.prefix(120)) \(depth < 9 && words[0] == "menu" ? marks : "")")
}
func walk(_ e: AXUIElement, _ depth: Int, _ deepest: Int) { line(e, depth); if depth < deepest { for c in kids(e) { walk(c, depth + 1, deepest) } } }
func find(_ e: AXUIElement, _ wanted: String, _ depth: Int) -> AXUIElement? {
  if [text(e, "AXIdentifier"), text(e, "AXTitle"), text(e, "AXDescription")].contains(wanted) && text(e, "AXRole") != "AXWindow" && text(e, "AXRole") != "AXMenu" { return e }
  if depth > 25 { return nil }
  for c in kids(e) { if let f = find(c, wanted, depth + 1) { return f } }
  return nil
}
switch words[0] {
case "menu":
  let bar = get(root, "AXMenuBar") as! AXUIElement
  for (n, item) in kids(bar).enumerated() where words.count < 2 || words[1].split(separator: ",").contains("\(n)") { walk(item, 1, 6) }
case "tree": for w in (get(root, "AXWindows") as? [AXUIElement] ?? []) { walk(w, 1, Int(words.count > 1 ? words[1] : "14")!) }
case "wins": for w in (get(root, "AXWindows") as? [AXUIElement] ?? []) { line(w, 1) }
case "press":
  let start = Date()
  if let e = find(root, words[1], 0) { print("  pressed \(words[1]) (\(text(e, "AXRole"))): \(AXUIElementPerformAction(e, "AXPress" as CFString).rawValue) after \(Int(Date().timeIntervalSince(start) * 1000)) ms") } else { print("  no \(words[1])") }
case "set":
  if let e = find(root, words[1], 0) { print("  set: \(AXUIElementSetAttributeValue(e, "AXValue" as CFString, words[2] as CFString).rawValue)") } else { print("  no \(words[1])") }
default: print("?")
}

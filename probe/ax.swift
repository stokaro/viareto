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

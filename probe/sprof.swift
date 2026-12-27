import AppKit
// sprof list | open PLACE URL WAY | full on/off : PLACE is a profile's name, "@default" or "@private"; WAY is "field" or "system".
func get(_ e: AXUIElement, _ a: String) -> AnyObject? { var v: AnyObject?; AXUIElementCopyAttributeValue(e, a as CFString, &v); return v }
func text(_ e: AXUIElement, _ a: String) -> String { get(e, a) as? String ?? "" }
func kids(_ e: AXUIElement) -> [AXUIElement] { get(e, "AXChildren") as? [AXUIElement] ?? [] }
let words = Array(CommandLine.arguments.dropFirst()), start = Date()
func ms() -> Int { Int(Date().timeIntervalSince(start) * 1000) }
func fail(_ why: String) -> Never { print("  FAILED after \(ms()) ms: \(why)"); exit(1) }
let id = "com.apple.Safari", place = NSWorkspace.shared.urlForApplication(withBundleIdentifier: id)!
func safari() -> NSRunningApplication? { NSRunningApplication.runningApplications(withBundleIdentifier: id).first }
func wait<T>(_ limit: Double, _ look: () -> T?) -> T? { let end = Date().addingTimeInterval(limit); while Date() < end { if let t = look() { return t }; usleep(20_000) }; return nil }
print("  trusted \(AXIsProcessTrusted())")
if safari() == nil {
  let done = DispatchSemaphore(value: 0); let how = NSWorkspace.OpenConfiguration(); how.activates = true
  NSWorkspace.shared.openApplication(at: place, configuration: how) { _, e in if let e { print("  \(e)") }; done.signal() }
  done.wait(); print("  Safari started after \(ms()) ms")
}
guard let app = wait(10, safari) else { fail("Safari does not run") }
let root = AXUIElementCreateApplication(app.processIdentifier); AXUIElementSetMessagingTimeout(root, 5)
struct Entry { let item: AXUIElement, profile: String?, isDefault: Bool, isPrivate: Bool }
func entries() -> [Entry]? {
  guard let bar = get(root, "AXMenuBar") else { return nil }
  for title in kids(bar as! AXUIElement) { for menu in kids(title) where text(menu, "AXIdentifier") == "SafariFileMenu" {
    let found = kids(menu).compactMap { item -> Entry? in
      let id = text(item, "AXIdentifier")
      if id == "NewPrivateWindow" { return Entry(item: item, profile: nil, isDefault: false, isPrivate: true) }
      guard id.hasPrefix("New"), let end = id.range(of: "Window?isDefaultProfile=") else { return nil }
      return Entry(item: item, profile: String(id[id.index(id.startIndex, offsetBy: 3)..<end.lowerBound]).removingPercentEncoding, isDefault: id.hasSuffix("=true"), isPrivate: false)
    }
    return found.contains { $0.isDefault } ? found : nil
  } }
  return nil
}
func windows() -> [AXUIElement] { (get(root, "AXWindows") as? [AXUIElement] ?? []).filter { text($0, "AXIdentifier").hasPrefix("SafariWindow") } }
func uuid(_ w: AXUIElement) -> String { text(w, "AXIdentifier").components(separatedBy: "UUID=").last ?? "" }
func find(_ e: AXUIElement, _ depth: Int, _ test: (AXUIElement) -> Bool) -> AXUIElement? { if test(e) { return e }; if depth > 0 { for c in kids(e) { if let f = find(c, depth - 1, test) { return f } } }; return nil }
guard let all = wait(10, entries) else { fail("no entries in the menu") }
switch words[0] {
case "list": for e in all { print("  \(e.isPrivate ? "private" : "profile '\(e.profile ?? "")'")\(e.isDefault ? " default" : "") '\(text(e.item, "AXTitle"))'") }
case "full": for w in windows().prefix(1) { print("  fullscreen: \(AXUIElementSetAttributeValue(w, "AXFullScreen" as CFString, (words[1] == "on") as CFBoolean).rawValue)") }
case "tab":
  // A tab in the window of the profile that is there already.
  func profile(_ w: AXUIElement) -> String? {
    guard let b = find(w, 5, { text($0, "AXIdentifier").hasPrefix("TabGroupPickerButton") }) else { return nil }
    let id = text(b, "AXIdentifier"); guard let from = id.range(of: "Profile="), let to = id.range(of: "&Icon=", options: .backwards) else { return "" }
    return String(id[from.upperBound..<to.lowerBound]).removingPercentEncoding
  }
  for w in windows() { print("  window '\(text(w, "AXTitle"))' profile \(profile(w).map { "'\($0)'" } ?? "nothing") minimized \(get(w, "AXMinimized").map { "\($0)" } ?? "?")") }
  guard let window = windows().first(where: { profile($0) == words[1] }) else { fail("no window of \(words[1])") }
  print("  found after \(ms()) ms")
  if (get(window, "AXMinimized") as? Bool) == true { AXUIElementSetAttributeValue(window, "AXMinimized" as CFString, false as CFBoolean) }
  AXUIElementSetAttributeValue(window, "AXMain" as CFString, true as CFBoolean); let raised = AXUIElementPerformAction(window, "AXRaise" as CFString); app.activate()
  guard wait(3, { (get(window, "AXMain") as? Bool) == true ? true : nil }) != nil else { fail("the window did not come to the front") }
  print("  raised \(raised.rawValue) after \(ms()) ms")
  NSWorkspace.shared.open([URL(string: words[2])!], withApplicationAt: place, configuration: NSWorkspace.OpenConfiguration()) { _, _ in }
  let there = wait(8) { find(window, 9) { text($0, "AXRole") == "AXWebArea" }.flatMap { area in (get(area, "AXURL") as? URL).flatMap { $0.absoluteString == words[2] ? $0 : nil } } }
  if there != nil { print("  OPENED in '\(text(window, "AXTitle"))' after \(ms()) ms, \(windows().count) windows") } else { fail("the page is not in that window") }
case "min": for w in windows() { AXUIElementSetAttributeValue(w, "AXMinimized" as CFString, true as CFBoolean) }; print("  minimized")
case "open":
  guard let entry = all.first(where: { words[1] == "@private" ? $0.isPrivate : words[1] == "@default" ? $0.isDefault : $0.profile == words[1] && !$0.isPrivate }) else { fail("no profile \(words[1])") }
  let before = Set(windows().map(uuid)); print("  menu after \(ms()) ms, \(before.count) windows")
  let pressed = AXUIElementPerformAction(entry.item, "AXPress" as CFString); if pressed != .success { fail("press \(pressed.rawValue)") }
  guard let new = wait(5, { windows().first { !before.contains(uuid($0)) } }) else { fail("no new window") }
  print("  window '\(text(new, "AXTitle"))' after \(ms()) ms, main \(get(new, "AXMain").map { "\($0)" } ?? "?")")
  if words[3] == "field" {
    guard let field = wait(5, { find(new, 6) { text($0, "AXIdentifier") == "WEB_BROWSER_ADDRESS_AND_SEARCH_FIELD" } }) else { fail("no address field") }
    AXUIElementSetAttributeValue(field, "AXFocused" as CFString, true as CFBoolean)
    let set = AXUIElementSetAttributeValue(field, "AXValue" as CFString, words[2] as CFString), go = AXUIElementPerformAction(field, "AXConfirm" as CFString)
    print("  set \(set.rawValue), confirm \(go.rawValue) after \(ms()) ms")
  } else {
    guard wait(3, { (get(new, "AXMain") as? Bool) == true ? true : nil }) != nil else { fail("the new window is not the main one") }
    NSWorkspace.shared.open([URL(string: words[2])!], withApplicationAt: place, configuration: NSWorkspace.OpenConfiguration()) { _, _ in }
  }
  let page = wait(8) { find(new, 9) { text($0, "AXRole") == "AXWebArea" }.flatMap { area in (get(area, "AXURL") as? URL).flatMap { $0.absoluteString == words[2] ? $0 : nil } } }
  if let page { print("  OPENED \(page) in '\(text(new, "AXTitle"))' after \(ms()) ms, \(windows().count) windows") } else { fail("the page is not in the window '\(text(new, "AXTitle"))'") }
default: print("?")
}

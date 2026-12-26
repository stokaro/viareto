import AppKit
// hand DOING...: at X Y | click | type TEXT | key CODE [cmd|shift] | wait MS | picker [MS] (waits for the window of the picker) | gone | shot
let source = CGEventSource(stateID: .hidSystemState)
var words = Array(CommandLine.arguments.dropFirst())
func next() -> String { words.isEmpty ? "" : words.removeFirst() }
func here() -> CGPoint { CGEvent(source: nil)?.location ?? .zero }
func post(_ kind: CGEventType, _ at: CGPoint, _ count: Int64 = 1) { let e = CGEvent(mouseEventSource: source, mouseType: kind, mouseCursorPosition: at, mouseButton: .left); e?.setIntegerValueField(.mouseEventClickState, value: count); e?.post(tap: .cghidEventTap) }
func picker() -> CGRect? {
  for w in (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []) {
    if w["kCGWindowOwnerName"] as? String == "Viareto", (w["kCGWindowLayer"] as? Int ?? 0) >= 100, let b = w["kCGWindowBounds"] as? NSDictionary, let r = CGRect(dictionaryRepresentation: b), r.height > 60 { return r } }
  return nil
}
func say(_ s: String) { print("  \(s)") }
while !words.isEmpty {
  switch next() {
  case "at": let to = CGPoint(x: Double(next())!, y: Double(next())!); post(.mouseMoved, to); usleep(120000)
  case "by": let h = here(); let to = CGPoint(x: h.x + Double(next())!, y: h.y + Double(next())!); post(.mouseMoved, to); usleep(120000)
  case "click": post(.leftMouseDown, here()); usleep(40000); post(.leftMouseUp, here()); usleep(200000)
  case "type": for c in next().utf16 { var c = c; for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: 0, keyDown: down); e?.keyboardSetUnicodeString(stringLength: 1, unicodeString: &c); e?.post(tap: .cghidEventTap); usleep(25000) } }
  case "key": let code = CGKeyCode(next())!; var flags: CGEventFlags = []; while let w = words.first, ["cmd", "shift", "alt"].contains(w) { _ = next(); flags.insert(w == "cmd" ? .maskCommand : w == "shift" ? .maskShift : .maskAlternate) }; for down in [true, false] { let e = CGEvent(keyboardEventSource: source, virtualKey: code, keyDown: down); e?.flags = flags; e?.post(tap: .cghidEventTap); usleep(30000) }
  case "wait": usleep(UInt32(next())! * 1000)
  case "picker": let start = Date(); while picker() == nil && Date().timeIntervalSince(start) < 12 { usleep(4000) }; if let r = picker() { let h = here(); say("picker \(Int(r.minX)),\(Int(r.minY)) \(Int(r.width))x\(Int(r.height)), the pointer is at \(Int(h.x)),\(Int(h.y)): \(Int(h.x - r.minX)),\(Int(h.y - r.minY)) in it") } else { say("no picker") }
  case "open": say(picker() == nil ? "the picker is gone" : "the picker is open")
  case let other: say("? \(other)")
  }
}

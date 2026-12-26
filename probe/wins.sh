#!/bin/bash
# What macOS says about the windows of a browser, without a permission.
mkdir -p t; cat > t/wins.swift <<'W'
import AppKit
let names = CommandLine.arguments.dropFirst()
let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
for app in NSWorkspace.shared.runningApplications where names.contains(app.localizedName ?? "") {
  print("  \(app.localizedName!) policy \(app.activationPolicy.rawValue) hidden \(app.isHidden)")
  for (at, w) in all.enumerated() where (w[kCGWindowOwnerPID as String] as? Int32) == app.processIdentifier {
    let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    print("    #\(at) layer \(w[kCGWindowLayer as String] ?? "-") on \(w[kCGWindowIsOnscreen as String] ?? "-") alpha \(w[kCGWindowAlpha as String] ?? "-") store \(w[kCGWindowStoreType as String] ?? "-") share \(w[kCGWindowSharingState as String] ?? "-") mem \(w[kCGWindowMemoryUsage as String] ?? "-") \(Int(b["Width"] ?? 0))x\(Int(b["Height"] ?? 0)) at \(Int(b["X"] ?? 0)),\(Int(b["Y"] ?? 0)) name \(w[kCGWindowName as String] ?? "-")")
  }
}
W
cat > t/act.swift <<'A'
import AppKit
import ApplicationServices
let what = CommandLine.arguments[1], name = CommandLine.arguments[2]
for app in NSWorkspace.shared.runningApplications where app.localizedName == name {
  if what == "hide" { print("hide", app.hide()); continue }
  if what == "show" { print("show", app.unhide(), app.activate()); continue }
  let e = AXUIElementCreateApplication(app.processIdentifier); var v: CFTypeRef?
  let r = AXUIElementCopyAttributeValue(e, "AXWindows" as CFString, &v)
  let windows = v as? [AXUIElement] ?? []
  print("ax windows", r.rawValue, windows.count)
  for w in windows {
    if what == "min" { print("min", AXUIElementSetAttributeValue(w, "AXMinimized" as CFString, kCFBooleanTrue).rawValue) }
    if what == "unmin" { print("unmin", AXUIElementSetAttributeValue(w, "AXMinimized" as CFString, kCFBooleanFalse).rawValue) }
    if what == "close" { var b: CFTypeRef?; AXUIElementCopyAttributeValue(w, "AXCloseButton" as CFString, &b)
      if let b { print("close", AXUIElementPerformAction(b as! AXUIElement, "AXPress" as CFString).rawValue) } }
  }
}
A
swiftc -o t/wins t/wins.swift 2>&1 | grep error; swiftc -o t/act t/act.swift 2>&1 | grep error
ls /Applications | grep -i "chrome\|firefox\|edge\|safari"
printf '<title>One</title><h1>One</h1>' > t/one.html
for n in "Google Chrome" Firefox "Microsoft Edge" Safari; do
  echo "== $n"; echo "-- not started"; t/wins "$n"
  case $n in
    Safari|Firefox) open -a "$n" "file://$PWD/t/one.html";;
    *) open -a "$n" "file://$PWD/t/one.html" --args --no-first-run --no-default-browser-check;;
  esac
  sleep 12; echo "-- open"; t/wins "$n"
  t/act min "$n"; sleep 3; echo "-- minimized"; t/wins "$n"
  t/act unmin "$n"; sleep 3; t/act hide "$n"; sleep 3; echo "-- hidden"; t/wins "$n"
  t/act show "$n"; sleep 3; t/act close "$n"; sleep 4; echo "-- closed"; t/wins "$n"
  sleep 20; echo "-- closed for a while"; t/wins "$n"
done

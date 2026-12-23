#!/bin/bash
# How long after a link is sent the picker is on the screen, with a release build.
sw_vers -productVersion; mkdir -p pics speed; sysctl -n machdep.cpu.brand_string
cargo test -q --release -p viareto-script --test speed -- --ignored --nocapture 2>&1 | grep script
cargo xtask bundle --release > /dev/null 2>&1 || exit 1
cat > speed/eye.swift <<'S'
import AppKit
func windows(_ pid: pid_t) -> [String] {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
  return all.compactMap { w in
    guard (w[kCGWindowOwnerPID as String] as? pid_t) == pid, let b = w[kCGWindowBounds as String] as? [String: Double], b["Width"]! > 60, b["Height"]! > 40 else { return nil }
    return "\(Int(b["Width"]!))x\(Int(b["Height"]!)) at level \(w[kCGWindowLayer as String]!)"
  }
}
let app = URL(fileURLWithPath: CommandLine.arguments[1])
guard let running = NSRunningApplication.runningApplications(withBundleIdentifier: Bundle(url: app)!.bundleIdentifier!).first else { print("it does not run"); exit(1) }
let pid = running.processIdentifier
print("  before: \(windows(pid))")
for n in 1...20 {
  let configuration = NSWorkspace.OpenConfiguration(); configuration.activates = false
  let start = DispatchTime.now(); func at() -> Int { Int((DispatchTime.now().uptimeNanoseconds - start.uptimeNanoseconds) / 1_000_000) }
  var sent = -1
  NSWorkspace.shared.open([URL(string: "https://a.example/\(n)")!], withApplicationAt: app, configuration: configuration) { _, _ in sent = at() }
  var seen: String? = nil
  while at() < 5000 { if let w = windows(pid).first { seen = w; break } }
  let shown = at(); Thread.sleep(forTimeInterval: 0.6)
  print(seen == nil ? "  no picker" : "  visible \(shown) ms, sent \(sent) ms, \(seen!)")
  let end = Process(); end.executableURL = URL(fileURLWithPath: "/usr/bin/osascript"); end.arguments = ["-e", "tell application \"System Events\" to key code 53"]; try! end.run(); end.waitUntilExit(); Thread.sleep(forTimeInterval: 0.8)
}
S
swiftc -O -o speed/eye speed/eye.swift || exit 1
echo '{"schema_version":1,"primary":{"type":"prompt"},"links":{"expand":false}}' > speed/settings.json; echo '{"welcomed":true}' > speed/memory.json
/usr/bin/open -g --env VIARETO_DATA_DIR="$PWD/speed" target/bundle/Viareto.app; sleep 6
echo "== the picker"; perl -e 'alarm shift; exec @ARGV' 120 speed/eye "$PWD/target/bundle/Viareto.app"
screencapture -x pics/end.png
exit 0

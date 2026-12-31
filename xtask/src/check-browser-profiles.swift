// Presses one control of the sandboxed test copy, or looks for a text in its
// windows. Only the disposable runner has a use for it.
import AppKit
import ApplicationServices

private func stop(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

let environment = ProcessInfo.processInfo.environment
guard environment["RUNNER_OS"] == "macOS",
      environment["RUNNER_ENVIRONMENT"] == "github-hosted",
      environment["VIARETO_TEST_SCREEN"] == "1",
      CommandLine.arguments.count == 4
else { stop("The driver requires an unused GitHub-hosted desktop.") }
let bundle = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
let (order, wanted) = (CommandLine.arguments[2], CommandLine.arguments[3])
guard bundle.path.hasPrefix("/Applications/ViaretoProfiles.") else { stop("Not the test copy.") }
guard AXIsProcessTrusted() else { stop("The runner lacks accessibility access.") }

func value(_ element: AXUIElement, _ key: String) -> CFTypeRef? {
    var result: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &result) == .success
    else { return nil }
    return result
}

func names(_ element: AXUIElement) -> [String] {
    [kAXTitleAttribute, kAXValueAttribute, kAXDescriptionAttribute]
        .compactMap { value(element, $0) as? String }
}

/// The front window comes last on the list, so that a sheet wins over the
/// window behind it.
func find(_ accepts: (AXUIElement) -> Bool) -> AXUIElement? {
    let running = NSWorkspace.shared.runningApplications
    guard let app = running.first(where: { $0.bundleURL?.standardizedFileURL.path == bundle.path })
    else { return nil }
    let root = AXUIElementCreateApplication(app.processIdentifier)
    var remaining = value(root, kAXWindowsAttribute) as? [AXUIElement] ?? []
    var visited = 0
    var found: AXUIElement?
    while let next = remaining.popLast(), visited < 5000 {
        visited += 1
        if accepts(next) { found = next }
        remaining.append(contentsOf: value(next, kAXChildrenAttribute) as? [AXUIElement] ?? [])
    }
    return found
}

func isThere(_ element: AXUIElement) -> Bool {
    names(element).contains { $0 == wanted }
}

let until = Date().addingTimeInterval(order == "missing" ? 3 : 30)
while Date() < until {
    switch order {
    case "press":
        let pressable = [kAXButtonRole, kAXRadioButtonRole]
        if let control = find({
            isThere($0) && pressable.contains(value($0, kAXRoleAttribute) as? String ?? "")
                && value($0, kAXEnabledAttribute) as? Bool == true
        }) {
            // A modal action can finish without an acknowledgment. The next
            // step looks at what came of it.
            let result = AXUIElementPerformAction(control, kAXPressAction as CFString)
            guard [.success, .cannotComplete].contains(result) else {
                stop("Pressing “\(wanted)” failed (\(result.rawValue)).")
            }
            print("Pressed “\(wanted)”.")
            exit(0)
        }
    case "see":
        if find({ names($0).contains { $0.contains(wanted) } }) != nil {
            print("There is “\(wanted)”.")
            exit(0)
        }
    case "missing":
        if find({ names($0).contains { $0.contains(wanted) } }) != nil {
            stop("“\(wanted)” should not be there.")
        }
    default:
        stop("Unknown order.")
    }
    Thread.sleep(forTimeInterval: 0.2)
}
guard order == "missing" else {
    var seen: [String] = []
    _ = find { seen += names($0); return false }
    stop("No “\(wanted)” among: \(Set(seen).sorted().joined(separator: " | "))")
}

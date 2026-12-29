// The disposable runner confirms the exact button on one folder panel.
// The sandboxed program signals readiness after AppKit shows its directory.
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
      CommandLine.arguments.count == 3,
      let pid = pid_t(CommandLine.arguments[1]), pid > 1
else { stop("The panel driver requires an unused GitHub-hosted desktop.") }

let expected = URL(fileURLWithPath: CommandLine.arguments[2]).standardizedFileURL
let identifier = "com.example.viareto.panel-test"
let ready = FileManager.default.homeDirectoryForCurrentUser
    .appendingPathComponent("Library/Containers/\(identifier)/Data/State/ready")
guard expected.deletingLastPathComponent().deletingLastPathComponent().path == "/Applications",
      expected.lastPathComponent == "FolderPanel.app",
      expected.deletingLastPathComponent().lastPathComponent.hasPrefix("ViaretoPanel."),
      (try? String(contentsOf: ready, encoding: .utf8)) == String(pid)
else { stop("The panel driver is not ready to confirm the selection.") }

func inFront() -> Bool {
    guard let active = NSWorkspace.shared.frontmostApplication else { return false }
    return active.processIdentifier == pid && active.bundleIdentifier == identifier
        && active.bundleURL?.standardizedFileURL.path == expected.path
}

guard inFront() else { stop("The folder test must be in front.") }
guard AXIsProcessTrusted() else { stop("The runner lacks accessibility access.") }

func value(_ element: AXUIElement, _ key: String) -> CFTypeRef? {
    var result: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, key as CFString, &result) == .success
    else { return nil }
    return result
}

func element(_ parent: AXUIElement, _ key: String) -> AXUIElement? {
    guard let child = value(parent, key), CFGetTypeID(child) == AXUIElementGetTypeID()
    else { return nil }
    return (child as! AXUIElement)
}

// The system panel can expose its default button directly or below a
// separate sheet. A sheet doesn't have to be the app's main window.
func isChoice(_ button: AXUIElement) -> Bool {
    value(button, kAXRoleAttribute) as? String == kAXButtonRole
        && value(button, kAXTitleAttribute) as? String == "Use This Folder"
        && value(button, kAXEnabledAttribute) as? Bool == true
}

var sawWindow = false
var sawSheet = false
var sawTitle = false
var windowStatus = AXError.noValue
var mostWindows = 0
func choice(in root: AXUIElement) -> AXUIElement? {
    var remaining = [root]
    var visited = 0
    while let next = remaining.popLast(), visited < 500 {
        visited += 1
        let role = value(next, kAXRoleAttribute) as? String
        if role == kAXSheetRole { sawSheet = true }
        if role == kAXButtonRole && value(next, kAXTitleAttribute) as? String == "Use This Folder" {
            sawTitle = true
            if isChoice(next) { return next }
        }
        if let button = element(next, kAXDefaultButtonAttribute), isChoice(button) {
            return button
        }
        let children = value(next, kAXChildrenAttribute) as? [AXUIElement] ?? []
        remaining.append(contentsOf: children)
    }
    return nil
}

let app = AXUIElementCreateApplication(pid)
// The focused control can be in a separate sheet while neither
// AXFocusedWindow nor AXMainWindow is set. Stay in this one app's tree.
func windows() -> [AXUIElement] {
    var roots: [AXUIElement] = []
    if let focus = element(app, kAXFocusedUIElementAttribute),
       let owner = element(focus, kAXTopLevelUIElementAttribute) {
        roots.append(owner)
    }
    if let focused = element(app, kAXFocusedWindowAttribute) { roots.append(focused) }
    if let main = element(app, kAXMainWindowAttribute) { roots.append(main) }
    var list: CFTypeRef?
    windowStatus = AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &list)
    let all = list as? [AXUIElement] ?? []
    mostWindows = max(mostWindows, all.count)
    for window in all where !roots.contains(where: { CFEqual($0, window) }) {
        roots.append(window)
    }
    return roots
}

let until = Date().addingTimeInterval(15)
while Date() < until {
    guard inFront() else { stop("The folder test lost the foreground.") }
    for window in windows() {
        sawWindow = true
        if let button = choice(in: window), inFront(), isChoice(button) {
            let result = AXUIElementPerformAction(button, kAXPressAction as CFString)
            switch result {
            case .success:
                print("Sent a press to the enabled Use This Folder button.")
            case .cannotComplete:
                // A modal action may finish without an acknowledgment.
                // Never press twice. The caller waits for the panel's own
                // callback and requires the selected path and file checks.
                print("No acknowledgment for the folder button. Waiting for the panel result.")
            default:
                stop("Pressing the folder button failed (\(result.rawValue)).")
            }
            exit(0)
        }
    }
    Thread.sleep(forTimeInterval: 0.1)
}
stop("No enabled folder button (window \(sawWindow), sheet \(sawSheet), title \(sawTitle), "
     + "windows \(mostWindows), query status \(windowStatus.rawValue)).")

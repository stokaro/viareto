// The disposable runner confirms just one folder. The sandboxed program
// signals readiness only after AppKit reports the expected directory.
import AppKit
import CoreGraphics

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
      (try? String(contentsOf: ready, encoding: .utf8)) == String(pid),
      CGPreflightPostEventAccess()
else { stop("The panel driver is not ready to confirm the selection.") }

func inFront() -> Bool {
    guard let active = NSWorkspace.shared.frontmostApplication else { return false }
    return active.processIdentifier == pid && active.bundleIdentifier == identifier
        && active.bundleURL?.standardizedFileURL.path == expected.path
}

guard inFront(),
      let source = CGEventSource(stateID: .privateState),
      let down = CGEvent(keyboardEventSource: source, virtualKey: 36, keyDown: true),
      let up = CGEvent(keyboardEventSource: source, virtualKey: 36, keyDown: false),
      inFront()
else { stop("Only the sandboxed folder test may receive Return.") }
down.flags = []
up.flags = []
down.post(tap: .cghidEventTap)
up.post(tap: .cghidEventTap)

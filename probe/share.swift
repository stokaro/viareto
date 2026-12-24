import AppKit
// share list URL... | share send URL... | share menu URL... (shows the menu for some seconds)
let mode = CommandLine.arguments[1]
if mode == "click" {
    let at = CGPoint(x: Double(CommandLine.arguments[2])!, y: Double(CommandLine.arguments[3])!)
    for kind in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] {
        CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(150000)
    }
    exit(0)
}
let items = CommandLine.arguments.dropFirst(2).map { URL(string: $0)! as NSURL }
let app = NSApplication.shared
app.setActivationPolicy(.regular)
final class Hear: NSObject, NSSharingServiceDelegate {
    func sharingService(_ s: NSSharingService, didShareItems items: [Any]) { print("shared \(items.count)"); if ProcessInfo.processInfo.environment["HOLD"] == nil { exit(0) } }
    func sharingService(_ s: NSSharingService, didFailToShareItems items: [Any], error: Error) { print("failed: \(error)"); exit(1) }
}
let hear = Hear()
switch mode {
case "list":
    for s in NSSharingService.sharingServices(forItems: Array(items)) { print("  \(s.title)") }
case "send":
    let window = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 400, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "An app that shares"; window.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
        guard let s = NSSharingService(named: NSSharingService.Name("com.stokaro.viareto.share")) else { print("no service"); exit(2) }
        s.delegate = hear
        print("can: \(s.canPerform(withItems: Array(items))) title: \(s.title)")
        s.perform(withItems: Array(items))
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 20) { print("end"); exit(3) }
    app.run()
case "front":
    let window = NSWindow(contentRect: NSRect(x: 300, y: 300, width: 400, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "An app with a link"; window.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) { NSWorkspace.shared.open([items[0] as URL], withApplicationAt: URL(fileURLWithPath: "/Applications/Viareto.app"), configuration: NSWorkspace.OpenConfiguration()) }
    DispatchQueue.main.asyncAfter(deadline: .now() + 20) { exit(0) }
    app.run()
default:
    let window = NSWindow(contentRect: NSRect(x: 300, y: 400, width: 500, height: 200), styleMask: [.titled], backing: .buffered, defer: false)
    window.title = "An app that shares"; window.makeKeyAndOrderFront(nil); app.activate(ignoringOtherApps: true)
    DispatchQueue.main.asyncAfter(deadline: .now() + 1) {
        NSSharingServicePicker(items: Array(items)).show(relativeTo: NSRect(x: 100, y: 50, width: 50, height: 20), of: window.contentView!, preferredEdge: .minY)
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 9) { exit(0) }
    app.run()
}

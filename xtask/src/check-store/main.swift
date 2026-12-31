// The host of the tests. A purchase needs a window, even when the store shows
// nothing in it. This one cannot be seen and takes no click.
import AppKit

let window = NSWindow(
    contentRect: NSRect(x: 0, y: 0, width: 1, height: 1),
    styleMask: [.borderless], backing: .buffered, defer: false)
window.alphaValue = 0
window.ignoresMouseEvents = true
window.orderBack(nil)
NSApplication.shared.run()

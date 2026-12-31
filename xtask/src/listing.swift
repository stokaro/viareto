// Puts the picture of a window on a page of the Mac App Store: a plain ground,
// one line of text and the window as macOS has drawn it. The store takes no
// transparency.
//
// Arguments: the picture, how many pixels a point of it has, the text and the
// file to write.
import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 5, let window = NSImage(contentsOfFile: arguments[1]),
      let bitmap = window.representations.first, let scale = Double(arguments[2])
else { fatalError("the picture, its scale, the text and the new file") }
// In points, as everything below. The store takes this size and its double.
let page = NSRect(x: 0, y: 0, width: 1280, height: 800)
let context = CGContext(
    data: nil, width: Int(page.width * scale), height: Int(page.height * scale),
    bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpace(name: CGColorSpace.sRGB)!,
    bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)!
context.scaleBy(x: scale, y: scale)
context.interpolationQuality = .high
NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: false)
NSGradient(
    starting: NSColor(srgbRed: 0.87, green: 0.91, blue: 0.97, alpha: 1),
    ending: NSColor(srgbRed: 0.97, green: 0.98, blue: 1.0, alpha: 1))!.draw(in: page, angle: 90)

let text = NSAttributedString(
    string: arguments[3],
    attributes: [
        .font: NSFont.systemFont(ofSize: 44, weight: .bold),
        .foregroundColor: NSColor(srgbRed: 0.10, green: 0.13, blue: 0.20, alpha: 1),
    ])
let line = text.size()
guard line.width < 1200 else { fatalError("the text is too long: \(arguments[3])") }
let top = page.height - 46 - line.height
text.draw(at: NSPoint(x: (page.width - line.width) / 2, y: top))

// A window keeps its pixels unless it is too high for the page. The picker is
// small and would be lost there.
let own = NSSize(width: Double(bitmap.pixelsWide) / scale, height: Double(bitmap.pixelsHigh) / scale)
let room = NSSize(width: 1180, height: top - 26 - 40)
let factor = min(own.width < 500 ? 1.6 : 1.0, room.width / own.width, room.height / own.height)
let size = NSSize(width: (own.width * factor).rounded(), height: (own.height * factor).rounded())
let place = NSRect(
    x: ((page.width - size.width) / 2).rounded(), y: (40 + (room.height - size.height) / 2).rounded(),
    width: size.width, height: size.height)
// Shadows do not follow the scale of the context.
let shadow = NSShadow()
shadow.shadowColor = NSColor(white: 0, alpha: 0.28)
shadow.shadowBlurRadius = 30 * scale
shadow.shadowOffset = NSSize(width: 0, height: -12 * scale)
shadow.set()
window.draw(in: place, from: .zero, operation: .sourceOver, fraction: 1)

let image = NSBitmapImageRep(cgImage: context.makeImage()!)
try image.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: arguments[4]))

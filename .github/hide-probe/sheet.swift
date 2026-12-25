// sheet OUT.png: every strip of SHOTS under each other, with its name, in one picture.
import AppKit

let dir = ProcessInfo.processInfo.environment["SHOTS"] ?? "."
let out = CommandLine.arguments[1]
let files = ((try? FileManager.default.contentsOfDirectory(atPath: dir)) ?? []).filter { $0.hasPrefix("strip-") }.sorted()
let reps = files.compactMap { f in FileManager.default.contents(atPath: "\(dir)/\(f)").flatMap { NSBitmapImageRep(data: $0) } }
guard let first = reps.first else { print("no strips"); exit(1) }
let half = first.pixelsWide / 2, line = first.pixelsHigh, label = 20
let size = NSSize(width: half, height: (line + label) * reps.count)
let sheet = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: Int(size.width), pixelsHigh: Int(size.height), bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
NSColor.white.setFill()
NSRect(origin: .zero, size: size).fill()
for (i, rep) in reps.enumerated() {
    let top = Int(size.height) - (i + 1) * (line + label)
    // The right half of the bar: the left half only has the app menus.
    rep.draw(
        in: NSRect(x: 0, y: top, width: half, height: line), from: NSRect(x: half, y: 0, width: half, height: line),
        operation: .copy, fraction: 1, respectFlipped: false, hints: nil)
    let text = files[i].replacingOccurrences(of: "strip-", with: "").replacingOccurrences(of: ".png", with: "")
    (text as NSString).draw(at: NSPoint(x: 6, y: top + line + 2), withAttributes: [.font: NSFont.boldSystemFont(ofSize: 13), .foregroundColor: NSColor.black])
}
NSGraphicsContext.restoreGraphicsState()
try! sheet.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: out))

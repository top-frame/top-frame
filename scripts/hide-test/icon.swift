// A menu bar app with one icon in a solid colour, so a screenshot shows whether macOS draws it.
import AppKit

let hex = Bundle.main.object(forInfoDictionaryKey: "IconColour") as? String ?? ProcessInfo.processInfo.environment["ICON_COLOUR"] ?? "ff0000"
let rgb = Int(hex, radix: 16) ?? 0xff0000
let part = { (shift: Int) in CGFloat((rgb >> shift) & 255) / 255 }
let colour = NSColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: 24)
let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
    colour.setFill()
    rect.fill()
    return true
}
image.isTemplate = false
item.button?.image = image
// Another app it starts itself, as a child: macOS files the icon of that one under the switch of this one.
let child = Process()
if let program = Bundle.main.object(forInfoDictionaryKey: "Starts") as? String, !program.isEmpty {
    child.executableURL = URL(fileURLWithPath: program)
    let later = Double(Bundle.main.object(forInfoDictionaryKey: "Later") as? String ?? "") ?? 0
    DispatchQueue.main.asyncAfter(deadline: .now() + later) { try? child.run() }
}
app.run()

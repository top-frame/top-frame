// One menu bar icon in a solid colour, so a screenshot shows whether macOS draws it.
import AppKit

final class Delegate: NSObject, NSApplicationDelegate {
    var item: NSStatusItem?
    func applicationDidFinishLaunching(_ note: Notification) {
        let hex = (Bundle.main.object(forInfoDictionaryKey: "ProbeColour") as? String)
            ?? ProcessInfo.processInfo.environment["PROBE_COLOUR"] ?? "ff0000"
        let v = Int(hex, radix: 16) ?? 0xff0000
        let colour = NSColor(
            srgbRed: CGFloat((v >> 16) & 255) / 255, green: CGFloat((v >> 8) & 255) / 255,
            blue: CGFloat(v & 255) / 255, alpha: 1)
        let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
            colour.setFill()
            rect.fill()
            return true
        }
        image.isTemplate = false
        let it = NSStatusBar.system.statusItem(withLength: 24)
        it.button?.image = image
        item = it
    }
}

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()

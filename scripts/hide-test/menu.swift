// A menu bar app with a coloured icon and a menu. It prints when the menu opens and closes.
import AppKit
let args = CommandLine.arguments
let rgb = Int(ProcessInfo.processInfo.environment["ICON_COLOUR"] ?? "ff0000", radix: 16)!
let part = { (shift: Int) in CGFloat((rgb >> shift) & 255) / 255 }
final class Watch: NSObject, NSMenuDelegate {
    func menuWillOpen(_: NSMenu) { print("open"); fflush(stdout) }
    func menuDidClose(_: NSMenu) { print("close"); fflush(stdout) }
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let item = NSStatusBar.system.statusItem(withLength: 24), watch = Watch()
let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
    NSColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1).setFill(); rect.fill(); return true
}
image.isTemplate = false; item.button?.image = image
let menu = NSMenu(); menu.addItem(withTitle: "Hello from \(ProcessInfo.processInfo.processName)", action: nil, keyEquivalent: "")
menu.delegate = watch; item.menu = menu
app.run()

// Two icons: the second one is made on SIGUSR1, and shown and hidden on SIGUSR2.
import AppKit
func icon(_ rgb: Int) -> NSStatusItem {
    let c = NSColor(srgbRed: CGFloat(rgb >> 16 & 255) / 255, green: CGFloat(rgb >> 8 & 255) / 255, blue: CGFloat(rgb & 255) / 255, alpha: 1)
    let item = NSStatusBar.system.statusItem(withLength: 24)
    item.button?.image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { r in c.setFill(); r.fill(); return true }
    return item
}
let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let first = icon(0x00ffff)
var second: NSStatusItem?
signal(SIGUSR1, SIG_IGN); signal(SIGUSR2, SIG_IGN)
let one = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main), two = DispatchSource.makeSignalSource(signal: SIGUSR2, queue: .main)
one.setEventHandler { second = icon(0xff9600) }
two.setEventHandler { second?.isVisible.toggle() }
one.resume(); two.resume()
app.run()

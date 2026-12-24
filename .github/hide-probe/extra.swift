// A SwiftUI menu bar app whose own setting decides whether its icon shows, as many apps do.
import SwiftUI

@main
struct ExtraApp: App {
    @AppStorage("showInMenuBar") private var show = true
    var body: some Scene {
        MenuBarExtra(isInserted: $show) {
            Text("Probe")
        } label: {
            Image(nsImage: Self.square)
        }
    }
    static var square: NSImage {
        let v = Int((Bundle.main.object(forInfoDictionaryKey: "ProbeColour") as? String) ?? "ff96c8", radix: 16) ?? 0
        let colour = NSColor(
            srgbRed: CGFloat((v >> 16) & 255) / 255, green: CGFloat((v >> 8) & 255) / 255, blue: CGFloat(v & 255) / 255, alpha: 1)
        let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
            colour.setFill()
            rect.fill()
            return true
        }
        image.isTemplate = false
        return image
    }
}

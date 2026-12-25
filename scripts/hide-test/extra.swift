// A SwiftUI app that is nothing but its menu bar icon, as many small tools are. Such an app quits when its icon is
// removed from the menu bar, so hiding the icon must not count as removing it.
import SwiftUI

@main
struct ExtraApp: App {
    var body: some Scene {
        MenuBarExtra {
            Text("Test")
        } label: {
            Image(nsImage: Self.square)
        }
    }
    static var square: NSImage {
        let hex = Bundle.main.object(forInfoDictionaryKey: "IconColour") as? String ?? "ff0000"
        let rgb = Int(hex, radix: 16) ?? 0xff0000
        let part = { (shift: Int) in CGFloat((rgb >> shift) & 255) / 255 }
        let colour = NSColor(srgbRed: part(16), green: part(8), blue: part(0), alpha: 1)
        let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
            colour.setFill()
            rect.fill()
            return true
        }
        image.isTemplate = false
        return image
    }
}

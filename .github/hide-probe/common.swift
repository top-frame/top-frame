import AppKit

/// Adds a line to the log of this app, if it has one.
func note(_ text: String) {
    guard let folder = Bundle.main.object(forInfoDictionaryKey: "ProbeLog") as? String else { return }
    let file = folder + "/" + (Bundle.main.bundleIdentifier ?? "none") + ".txt"
    let old = (try? String(contentsOfFile: file, encoding: .utf8)) ?? ""
    let time = String(format: "%.2f", Date().timeIntervalSince1970.truncatingRemainder(dividingBy: 1000))
    try? (old + time + " " + text + "\n").write(toFile: file, atomically: true, encoding: .utf8)
}

func square(_ other: String? = nil) -> NSImage {
    let hex = other ?? (Bundle.main.object(forInfoDictionaryKey: "IconColour") as? String) ?? "ff0000"
    let v = Int(hex, radix: 16) ?? 0xff0000
    let red = CGFloat((v >> 16) & 255) / 255
    let green = CGFloat((v >> 8) & 255) / 255
    let blue = CGFloat(v & 255) / 255
    let colour = NSColor(srgbRed: red, green: green, blue: blue, alpha: 1)
    let image = NSImage(size: NSSize(width: 20, height: 14), flipped: false) { rect in
        colour.setFill()
        rect.fill()
        return true
    }
    image.isTemplate = false
    return image
}

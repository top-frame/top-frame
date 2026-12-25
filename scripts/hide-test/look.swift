// look FOLDER NAME [a+ b- time+ own+ …]: takes a screenshot and checks which coloured icons are in the menu bar.
// `a+` means a has to show, `b-` that it must not. `time+` and `time-` are about macOS's clock. `own+` means that
// something is drawn at each place in OWN="cpu:1200:60:px mem:1260:58" (name, left edge, width, in pixels or points).
// ICONS="a=ff0000 b=00c800" names the colours. The strip of the menu bar is kept in FOLDER. Ends with 1 when
// something is wrong and with 2 without a screenshot.
import AppKit

let args = CommandLine.arguments
let (folder, name, wanted) = (args[1], args[2], args.dropFirst(3))
let file = "\(folder)/\(name).png"
let shot = Process()
shot.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
shot.arguments = ["-x", "-t", "png", file]
try? shot.run()
shot.waitUntilExit()
guard let data = FileManager.default.contents(atPath: file), let image = NSBitmapImageRep(data: data)?.cgImage else {
    print("FAIL \(name): no screenshot")
    exit(2)
}

// The menu bar alone, in sRGB whatever the display uses.
let scale = CGFloat(image.width) / (NSScreen.screens.first?.frame.width ?? CGFloat(image.width))
let (width, height) = (image.width, min(image.height, Int(36 * scale)))
let bar = CGContext(
    data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
    space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
bar.draw(image, in: CGRect(x: 0, y: height - image.height, width: width, height: image.height))
let pixels = bar.data!.bindMemory(to: UInt8.self, capacity: width * height * 4)

let icons = (ProcessInfo.processInfo.environment["ICONS"] ?? "").split(separator: " ").map { pair -> (String, Int) in
    let parts = pair.split(separator: "=")
    return (String(parts[0]), Int(parts[1], radix: 16)!)
}
/// Where the icon of this colour starts, if it is in the menu bar.
func left(_ rgb: Int) -> Int? {
    var (count, first) = (0, width)
    for y in 0..<height {
        for x in 0..<width {
            let i = (y * width + x) * 4
            let off = abs(Int(pixels[i]) - (rgb >> 16 & 255)) + abs(Int(pixels[i + 1]) - (rgb >> 8 & 255)) + abs(Int(pixels[i + 2]) - (rgb & 255))
            if off < 60 { (count, first) = (count + 1, min(first, x)) }
        }
    }
    return count >= Int(60 * scale * scale) ? first : nil
}
/// Whether macOS's clock shows: one piece of dark text at the right end, wider than any icon there.
func clockIsThere() -> Bool {
    let gap = Int(8 * scale)
    var start = 0
    var last = -1
    var widest = 0
    for x in (width - Int(165 * scale))..<(width - Int(20 * scale)) {
        var dark = false
        // Without the edges: under the menu bar the strip shows a bit of the desktop.
        for y in Int(4 * scale)..<Int(26 * scale) {
            let i = (y * width + x) * 4
            if pixels[i] < 110 && pixels[i + 1] < 110 && pixels[i + 2] < 110 { dark = true }
        }
        if !dark { continue }
        if last < 0 || x - last > gap { start = x }
        last = x
        widest = max(widest, x - start + 1)
    }
    return widest >= Int(36 * scale)
}

/// The items of OWN that have no dark text or picture where they should be.
func ownMissing() -> [String] {
    (ProcessInfo.processInfo.environment["OWN"] ?? "").split(separator: " ").compactMap { item in
        let parts = item.split(separator: ":")
        guard parts.count >= 3, let x = Double(parts[1]), let w = Double(parts[2]), x >= 0, w > 0 else { return String(item) }
        let unit = parts.count > 3 ? 1 : Double(scale)
        var dark = 0
        for column in min(width, Int(x * unit))..<min(width, Int((x + w) * unit)) {
            for y in Int(4 * scale)..<Int(26 * scale) {
                let i = (y * width + column) * 4
                if pixels[i] < 150 && pixels[i + 1] < 150 && pixels[i + 2] < 150 { dark += 1 }
            }
        }
        return dark >= Int(12 * scale * scale) ? nil : String(parts[0])
    }
}

let clockShows = clockIsThere()
let missing = ownMissing()
var places: [(name: String, x: Int)] = []
for icon in icons {
    if let x = left(icon.1) { places.append((name: icon.0, x: x)) }
}
places.sort { $0.x < $1.x }
let order: String = places.map { $0.name }.joined()

var wrong: [String] = []
for want in wanted {
    if want == "own+" {
        if !missing.isEmpty { wrong.append("own icons (not there: \(missing.joined(separator: ", ")))") }
        continue
    }
    let shows = want.hasPrefix("time") ? clockShows : order.contains(String(want.dropLast()))
    if shows != want.hasSuffix("+") { wrong.append(want) }
}
let verdict = wrong.isEmpty ? "PASS" : "FAIL"
var line = "\(verdict) \(name):"
for icon in icons { line += " " + icon.0 + (order.contains(icon.0) ? "+" : "-") }
line += clockShows ? " time+" : " time-"
line += "  from left: " + order
// Where the first one starts, in points: macOS leaves out the leftmost icons when the menu bar is full.
if let first = places.first { line += " at \(Int(CGFloat(first.x) / scale))" }
if !wrong.isEmpty { line += "   wanted " + wrong.joined(separator: " ") }
print(line)
if let strip = bar.makeImage() {
    try? NSBitmapImageRep(cgImage: strip).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: file))
}
exit(wrong.isEmpty ? 0 : 1)

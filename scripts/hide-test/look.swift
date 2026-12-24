// look FOLDER NAME [a+ b- …]: takes a screenshot and checks which coloured icons are in the menu bar.
// `a+` means a has to show, `b-` that it must not. ICONS="a=ff0000 b=00c800" names the colours. The strip of the
// menu bar is kept in FOLDER. Ends with 1 when an icon is wrong and with 2 without a screenshot.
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
func shows(_ rgb: Int) -> Bool {
    var count = 0
    for i in stride(from: 0, to: width * height * 4, by: 4) {
        let off = abs(Int(pixels[i]) - (rgb >> 16 & 255)) + abs(Int(pixels[i + 1]) - (rgb >> 8 & 255)) + abs(Int(pixels[i + 2]) - (rgb & 255))
        if off < 60 { count += 1 }
    }
    return count >= Int(60 * scale * scale)
}
let seen = Dictionary(uniqueKeysWithValues: icons.map { ($0.0, shows($0.1)) })
let wrong = wanted.filter { seen[String($0.dropLast())] != $0.hasSuffix("+") }
print("\(wrong.isEmpty ? "PASS" : "FAIL") \(name): " + icons.map { "\($0.0)\(seen[$0.0]! ? "+" : "-")" }.joined(separator: " ")
    + (wrong.isEmpty ? "" : "   wanted " + wrong.joined(separator: " ")))
if let strip = bar.makeImage() {
    try? NSBitmapImageRep(cgImage: strip).representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: file))
}
exit(wrong.isEmpty ? 0 : 1)

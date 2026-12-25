// differ A.png B.png: where two strips of the menu bar differ, in points from the right end, without the clock.
import AppKit

struct Strip {
    let pixels: UnsafeMutablePointer<UInt8>
    let width: Int
    let height: Int
}

func load(_ path: String) -> Strip? {
    guard let data = FileManager.default.contents(atPath: path), let image = NSBitmapImageRep(data: data)?.cgImage else { return nil }
    let (width, height) = (image.width, image.height)
    guard let context = CGContext(
        data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { return nil }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    let copy = UnsafeMutablePointer<UInt8>.allocate(capacity: width * height * 4)
    memcpy(copy, context.data!, width * height * 4)
    return Strip(pixels: copy, width: width, height: height)
}
let args = CommandLine.arguments
guard let first = load(args[1]), let second = load(args[2]), first.width == second.width, first.height == second.height else {
    print("cannot compare")
    exit(2)
}
let width = first.width
let height = first.height
let scale = max(1, height / 36)
var columns: [Int] = []
for x in (width / 2)..<(width - 170 * scale) {
    var differs = 0
    for y in (4 * scale)..<(26 * scale) {
        let i = (y * width + x) * 4
        var off = 0
        for c in 0..<3 {
            let one = Int(first.pixels[i + c])
            let two = Int(second.pixels[i + c])
            off += abs(one - two)
        }
        if off > 90 { differs += 1 }
    }
    if differs > 0 { columns.append((width - x) / scale) }
}
if let from = columns.first, let to = columns.last {
    print("\(columns.count / scale) pt differ, from \(from) to \(to) pt left of the right end")
} else {
    print("same")
}

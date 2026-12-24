// look NAME [a+ b- ...]: takes a screenshot and says which coloured icons are in the menu bar.
// PROBES="a=ff0000 b=00c800" names the colours, SHOTS is the folder for the pictures.
import AppKit

let env = ProcessInfo.processInfo.environment
let args = CommandLine.arguments
let dir = env["SHOTS"] ?? "."
let name = args.count > 1 ? args[1] : "shot"
let png = "\(dir)/full-\(name).png"

let shot = Process()
shot.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
shot.arguments = ["-x", "-t", "png", png]
do { try shot.run() } catch { print("\(name): screencapture did not start: \(error)"); exit(2) }
shot.waitUntilExit()

guard let data = FileManager.default.contents(atPath: png), let rep = NSBitmapImageRep(data: data), let image = rep.cgImage else {
    print("\(name): no screenshot (exit \(shot.terminationStatus))")
    exit(2)
}
let points = NSScreen.screens.first?.frame.width ?? CGFloat(image.width)
let scale = CGFloat(image.width) / points
let w = image.width, h = min(image.height, Int(36 * scale))
let space = CGColorSpace(name: CGColorSpace.sRGB)!
let ctx = CGContext(
    data: nil, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w * 4, space: space,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
ctx.draw(image, in: CGRect(x: 0, y: h - image.height, width: w, height: image.height))
let px = ctx.data!.bindMemory(to: UInt8.self, capacity: w * h * 4)

var seen: [String: Int] = [:]
var firstX: [String: Int] = [:]
var order: [String] = []
var colours: [(String, Int, Int, Int)] = []
for pair in (env["PROBES"] ?? "").split(separator: " ") {
    let kv = pair.split(separator: "=")
    guard kv.count == 2, let v = Int(kv[1], radix: 16) else { continue }
    colours.append((String(kv[0]), (v >> 16) & 255, (v >> 8) & 255, v & 255))
    order.append(String(kv[0]))
}
for y in 0..<h {
    for x in 0..<w {
        let i = (y * w + x) * 4
        let r = Int(px[i]), g = Int(px[i + 1]), b = Int(px[i + 2])
        for c in colours where abs(r - c.1) + abs(g - c.2) + abs(b - c.3) < 60 {
            seen[c.0, default: 0] += 1
            if firstX[c.0] == nil || x < firstX[c.0]! { firstX[c.0] = x }
        }
    }
}
let need = Int(60 * scale * scale)
let on = { (k: String) -> Bool in (seen[k] ?? 0) >= need }
let row = order.map { k in "\(k)\(on(k) ? "+" : "-")" }.joined(separator: " ")
let left = order.filter(on).sorted { firstX[$0]! < firstX[$1]! }.joined()
var wrong: [String] = []
for want in args.dropFirst(2) {
    let k = String(want.dropLast())
    if on(k) != want.hasSuffix("+") { wrong.append(on(k) ? "\(k) shows but should be hidden" : "\(k) is hidden but should show") }
}
let verdict = args.count > 2 ? (wrong.isEmpty ? "PASS" : "FAIL") : "    "
print("\(verdict) \(name): \(row)   left to right: \(left)\(wrong.isEmpty ? "" : "   <- " + wrong.joined(separator: ", "))")
if let strip = ctx.makeImage(), let out = NSBitmapImageRep(cgImage: strip).representation(using: .png, properties: [:]) {
    try? out.write(to: URL(fileURLWithPath: "\(dir)/strip-\(name).png"))
}
if env["KEEP_FULL"] == nil { try? FileManager.default.removeItem(atPath: png) }

// Which kind of click on the clock opens Notification Center, with nothing else running? Also: the click state a new event has.
import AppKit
struct Way { let name: String, state: Int64?, hold: UInt32, move: Bool, source: CGEventSourceStateID?, tap: CGEventTapLocation }
func windows() -> [(String, Int, CGRect)] {
    let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
    return all.map { ($0[kCGWindowOwnerName as String] as? String ?? "?", $0[kCGWindowLayer as String] as? Int ?? 0,
                      CGRect(dictionaryRepresentation: $0[kCGWindowBounds as String] as! CFDictionary) ?? .zero) }
}
func shot(_ name: String) {
    let p = Process(); p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture"); p.arguments = ["-x", "\(CommandLine.arguments[1])/\(name).png"]
    try? p.run(); p.waitUntilExit()
}
func post(_ type: CGEventType, _ at: CGPoint, _ way: Way) {
    let source = way.source.flatMap { CGEventSource(stateID: $0) }
    guard let e = CGEvent(mouseEventSource: source, mouseType: type, mouseCursorPosition: at, mouseButton: .left) else { return print("no event") }
    if let s = way.state { e.setIntegerValueField(.mouseEventClickState, value: s) }
    e.flags = []
    e.post(tap: way.tap)
}
func describe(_ list: [(String, Int, CGRect)]) -> String {
    list.map { "\($0.0)@\($0.1) \(Int($0.2.minX)),\(Int($0.2.minY)) \(Int($0.2.width))x\(Int($0.2.height))" }.joined(separator: " | ")
}
print("trusted \(AXIsProcessTrusted()), may post \(CGPreflightPostEventAccess())")
for t in [CGEventType.leftMouseDown, .leftMouseUp, .leftMouseDragged] {
    let e = CGEvent(mouseEventSource: CGEventSource(stateID: .hidSystemState), mouseType: t, mouseCursorPosition: .zero, mouseButton: .left)
    print("a new event of type \(t.rawValue) has click state \(e?.getIntegerValueField(.mouseEventClickState) ?? -1)")
}
let names = NSWorkspace.shared.runningApplications.compactMap { a in a.bundleIdentifier.map { "\($0)=\(a.processIdentifier)" } }
print("notification center running:", names.filter { $0.lowercased().contains("notification") })
let width = CGDisplayBounds(CGMainDisplayID()).width
print("before:", describe(windows()))
shot("00-before")
let ways = [
    Way(name: "default state", state: nil, hold: 40, move: false, source: .hidSystemState, tap: .cghidEventTap),
    Way(name: "state 1, 60 ms", state: 1, hold: 60, move: false, source: .hidSystemState, tap: .cghidEventTap),
    Way(name: "pointer there first", state: 1, hold: 60, move: true, source: .hidSystemState, tap: .cghidEventTap),
    Way(name: "pointer there first, 150 ms", state: 1, hold: 150, move: true, source: .hidSystemState, tap: .cghidEventTap),
    Way(name: "no source", state: 1, hold: 100, move: true, source: nil, tap: .cghidEventTap),
    Way(name: "session tap", state: 1, hold: 100, move: true, source: .combinedSessionState, tap: .cgSessionEventTap),
]
let home = CGPoint(x: width / 2, y: 400)
for (i, way) in ways.enumerated() {
    for x in [width - 84, width - 60] {
        CGWarpMouseCursorPosition(home); usleep(700_000)
        let at = CGPoint(x: x, y: 14), before = windows().map { describe([$0]) }
        if way.move { post(.mouseMoved, at, way); usleep(250_000) }
        post(.leftMouseDown, at, way); usleep(way.hold * 1000); post(.leftMouseUp, at, way)
        usleep(1_500_000)
        let new = windows().map { describe([$0]) }.filter { !before.contains($0) }
        print("WAY \(way.name) at \(Int(x)): new windows \(new)")
        shot("\(i + 1)-\(Int(x))")
        // Esc closes what opened.
        for down in [true, false] { CGEvent(keyboardEventSource: nil, virtualKey: 53, keyDown: down)?.post(tap: .cghidEventTap); usleep(60_000) }
        usleep(900_000)
        if windows().map({ describe([$0]) }).contains(where: new.contains) { post(.leftMouseDown, home, way); usleep(60_000); post(.leftMouseUp, home, way); usleep(900_000) }
    }
}

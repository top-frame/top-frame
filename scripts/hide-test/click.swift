// click: prints whether Top Frame's dashboard is on screen.
// click X Y REST [px]: moves the pointer to X Y (points from the top left, or pixels), waits REST ms, clicks, and prints
// as JSON whether the dashboard was there before the click, whether the app in front changed while the pointer only
// rested, and how many ms after the click the dashboard was on screen (-1: not within 10 seconds).
import AppKit

/// The dashboard: a window on screen, as large as one, of a process with Top Frame's name.
func dashboard() -> Bool {
    let list = CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    return list.contains { window in
        guard let owner = window[kCGWindowOwnerName as String] as? String, ["Top Frame", "barwatch"].contains(owner),
              let bounds = window[kCGWindowBounds as String] as? [String: CGFloat] else { return false }
        return bounds["Width"] ?? 0 >= 380 && bounds["Height"] ?? 0 >= 500
    }
}
func front() -> pid_t {
    RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.05)) // NSWorkspace learns of a change here
    return NSWorkspace.shared.frontmostApplication?.processIdentifier ?? 0
}
let number = CommandLine.arguments.dropFirst().compactMap(Double.init)
guard number.count == 3 else { print(dashboard()); exit(0) }
let scale = CommandLine.arguments.last == "px" ? NSScreen.main?.backingScaleFactor ?? 1 : 1
let place = CGPoint(x: number[0] / scale, y: number[1] / scale)
func post(_ type: CGEventType, _ at: CGPoint) {
    CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}
post(.mouseMoved, CGPoint(x: place.x, y: place.y + 300)) // from somewhere else, so that it arrives
usleep(200_000)
let before = front()
post(.mouseMoved, place)
usleep(UInt32(number[2] * 1000))
let early = dashboard(), moved = number[2] > 0 && front() != before
post(.leftMouseDown, place); usleep(60_000); post(.leftMouseUp, place)
let start = DispatchTime.now().uptimeNanoseconds
var ms = -1.0
while ms < 0 {
    let passed = Double(DispatchTime.now().uptimeNanoseconds - start) / 1e6
    if dashboard() { ms = passed } else if passed > 10_000 { break } else { usleep(2000) }
}
print("{\"early\": \(early), \"front_changed\": \(moved), \"ms\": \(Int(ms))}")

import CoreGraphics
import Foundation

let p = CGPoint(x: Double(CommandLine.arguments[1])!, y: Double(CommandLine.arguments[2])!)
CGEvent(mouseEventSource: nil, mouseType: .mouseMoved, mouseCursorPosition: p, mouseButton: .left)?.post(tap: .cghidEventTap)
usleep(150000)
let clicks = CommandLine.arguments.count > 3 ? Int64(CommandLine.arguments[3])! : 1
for click in 1...clicks {
    for type in [CGEventType.leftMouseDown, .leftMouseUp] {
        let event = CGEvent(mouseEventSource: nil, mouseType: type, mouseCursorPosition: p, mouseButton: .left)
        event?.setIntegerValueField(.mouseEventClickState, value: click)
        event?.post(tap: .cghidEventTap)
        usleep(50000)
    }
}
print("     clicked \(Int(p.x)),\(Int(p.y)); may post events: \(CGPreflightPostEventAccess())")

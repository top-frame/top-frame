// who [ID…]: the menu-bar-level windows with their owners, and which copy LaunchServices picks for each id.
import AppKit

let list = (CGWindowListCopyWindowInfo([.optionOnScreenOnly, .excludeDesktopElements], kCGNullWindowID) as? [[String: Any]]) ?? []
for w in list where ((w["kCGWindowLayer"] as? Int) ?? 0) >= 20 {
    let pid = (w["kCGWindowOwnerPID"] as? Int32) ?? 0
    let b = (w["kCGWindowBounds"] as? [String: Double]) ?? [:]
    let app = NSRunningApplication(processIdentifier: pid)
    print("   layer \(w["kCGWindowLayer"] ?? "?") pid \(pid) \(w["kCGWindowOwnerName"] ?? "?") id=\(app?.bundleIdentifier ?? "none") at \(Int(b["X"] ?? 0)),\(Int(b["Y"] ?? 0)) \(Int(b["Width"] ?? 0))x\(Int(b["Height"] ?? 0)) from \(app?.bundleURL?.path ?? "-")")
}
for id in CommandLine.arguments.dropFirst() {
    print("   LaunchServices: \(id) -> \(NSWorkspace.shared.urlForApplication(withBundleIdentifier: id)?.path ?? "nothing")")
}

// A menu bar app made with AppKit. In Info.plist: ProbeBehaviour (raw value of NSStatusItem.Behavior: 2 can be
// removed, 4 quits when removed) and ProbeChild (a program it starts).
final class Delegate: NSObject, NSApplicationDelegate {
    var item: NSStatusItem?
    var watch: NSKeyValueObservation?
    var child: Process?
    func applicationDidFinishLaunching(_ notification: Notification) {
        let it = NSStatusBar.system.statusItem(withLength: 24)
        it.button?.image = square()
        let raw = UInt((Bundle.main.object(forInfoDictionaryKey: "ProbeBehaviour") as? String) ?? "0") ?? 0
        if raw != 0 { it.behavior = NSStatusItem.Behavior(rawValue: raw) }
        item = it
        note("started, behaviour \(it.behavior.rawValue), visible \(it.isVisible)")
        watch = it.observe(\.isVisible, options: [.new]) { item, _ in note("visible became \(item.isVisible)") }
        if let path = Bundle.main.object(forInfoDictionaryKey: "ProbeChild") as? String {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: path)
            try? process.run()
            child = process
        }
    }
    func applicationWillTerminate(_ notification: Notification) {
        note("QUITS, called from:\n" + Thread.callStackSymbols.joined(separator: "\n"))
    }
}

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.accessory)
app.run()

// A menu bar app made with AppKit. In Info.plist: ProbeBehaviour (raw value of NSStatusItem.Behavior: 2 can be
// removed, 4 quits when removed), ProbeChild (a program it starts, unless a file "nochild" is there), ProbeDelay
// (seconds until then) and ProbeNoIcon.
final class Delegate: NSObject, NSApplicationDelegate {
    var item: NSStatusItem?
    var watch: NSKeyValueObservation?
    var child: Process?
    var others: [NSStatusItem] = []
    func applicationDidFinishLaunching(_ notification: Notification) {
        startChild()
        if Bundle.main.object(forInfoDictionaryKey: "ProbeNoIcon") != nil { return }
        let it = NSStatusBar.system.statusItem(withLength: 24)
        it.button?.image = square()
        let raw = UInt((Bundle.main.object(forInfoDictionaryKey: "ProbeBehaviour") as? String) ?? "0") ?? 0
        if raw != 0 { it.behavior = NSStatusItem.Behavior(rawValue: raw) }
        item = it
        // Two more icons, in other colours.
        for hex in ((Bundle.main.object(forInfoDictionaryKey: "ProbeMore") as? String) ?? "").split(separator: " ") {
            let more = NSStatusBar.system.statusItem(withLength: 24)
            more.button?.image = square(String(hex))
            others.append(more)
        }
        note("started, behaviour \(it.behavior.rawValue), visible \(it.isVisible)")
        watch = it.observe(\.isVisible, options: [.new]) { item, _ in note("visible became \(item.isVisible)") }
    }
    func startChild() {
        guard let path = Bundle.main.object(forInfoDictionaryKey: "ProbeChild") as? String else { return }
        let folder = (Bundle.main.object(forInfoDictionaryKey: "ProbeLog") as? String) ?? "/tmp"
        if FileManager.default.fileExists(atPath: folder + "/nochild") { return }
        let delay = Double((Bundle.main.object(forInfoDictionaryKey: "ProbeDelay") as? String) ?? "0") ?? 0
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) {
            let process = Process()
            process.executableURL = URL(fileURLWithPath: path)
            try? process.run()
            self.child = process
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

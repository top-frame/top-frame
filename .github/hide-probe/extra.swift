// A SwiftUI menu bar app: only the icon, with a Settings scene (-D SETTINGS), or with a setting of its own that
// decides whether the icon shows (-D INSERTED).
import SwiftUI

final class Delegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        note("started")
    }
    func applicationWillTerminate(_ notification: Notification) {
        note("QUITS, called from:\n" + Thread.callStackSymbols.joined(separator: "\n"))
    }
}

#if INSERTED
@main
struct ProbeApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) var delegate
    @AppStorage("showInMenuBar") private var show = true
    var body: some Scene {
        MenuBarExtra(isInserted: $show) {
            Text("Probe")
        } label: {
            Image(nsImage: square())
        }
    }
}
#elseif SETTINGS
@main
struct ProbeApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) var delegate
    var body: some Scene {
        MenuBarExtra {
            Text("Probe")
        } label: {
            Image(nsImage: square())
        }
        Settings {
            Text("Settings")
        }
    }
}
#else
@main
struct ProbeApp: App {
    @NSApplicationDelegateAdaptor(Delegate.self) var delegate
    var body: some Scene {
        MenuBarExtra {
            Text("Probe")
        } label: {
            Image(nsImage: square())
        }
    }
}
#endif

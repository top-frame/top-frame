// A small app whose action is in the app itself, to compare with the extension.
import AppIntents
import AppKit

struct ControlEcho: AppIntent {
    static let title: LocalizedStringResource = "Control Echo Probe"
    func perform() async throws -> some IntentResult & ReturnsValue<String> { .result(value: "control-ran") }
}

@main
struct Main {
    static func main() {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.run()
    }
}

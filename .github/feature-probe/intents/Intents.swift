// Top Frame's actions in the Shortcuts app. macOS starts this small extension only while a shortcut runs one of them.
import AppIntents
import AppKit

/// Hands a command to the app as a `topframe://` link.
func send(_ action: String, _ values: [(String, String)] = []) async throws {
    var link = URLComponents()
    link.scheme = "topframe"; link.host = action
    if !values.isEmpty { link.queryItems = values.map { URLQueryItem(name: $0.0, value: $0.1) } }
    let options = NSWorkspace.OpenConfiguration()
    options.activates = false
    _ = try await NSWorkspace.shared.open(link.url!, configuration: options)
}

struct ShowIcons: AppIntent {
    static let title: LocalizedStringResource = "Show Hidden Icons"
    static let description = IntentDescription("Brings the hidden menu bar icons back.")
    @Parameter(title: "Always Hidden too", default: false) var all: Bool
    func perform() async throws -> some IntentResult { try await send(all ? "reveal-all" : "reveal"); return .result() }
}

struct HideIcons: AppIntent {
    static let title: LocalizedStringResource = "Hide Icons"
    static let description = IntentDescription("Hides the menu bar icons you picked.")
    func perform() async throws -> some IntentResult { try await send("hide"); return .result() }
}

@main
struct TopFrameActions: AppIntentsExtension {}

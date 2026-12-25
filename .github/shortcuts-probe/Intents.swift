// Trial: do macOS and the Shortcuts app take actions from an extension that is signed ad hoc, and can it reach the app?
import AppIntents
import Foundation

struct Problem: Error, CustomLocalizedStringResourceConvertible {
    let text: String
    var localizedStringResource: LocalizedStringResource { "\(text)" }
}

/// Asks the running app over its socket, as the command line does.
func ask(_ cmd: String, _ args: [String: Any]) throws -> String {
    var dir = [CChar](repeating: 0, count: 1024)
    guard confstr(_CS_DARWIN_USER_TEMP_DIR, &dir, dir.count) > 0 else { throw Problem(text: "no temp folder") }
    let path = String(cString: dir) + "topframe.sock"
    let fd = socket(AF_UNIX, SOCK_STREAM, 0); defer { close(fd) }
    var a = sockaddr_un(); a.sun_family = sa_family_t(AF_UNIX)
    withUnsafeMutableBytes(of: &a.sun_path) { b in _ = path.utf8.enumerated().map { b[$0.offset] = $0.element } }
    let ok = withUnsafePointer(to: &a) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(fd, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) } }
    guard ok == 0 else { throw Problem(text: "connect \(path): \(String(cString: strerror(errno)))") }
    let line = try JSONSerialization.data(withJSONObject: ["v": 1, "cmd": cmd, "args": args]) + Data("\n".utf8)
    _ = line.withUnsafeBytes { write(fd, $0.baseAddress, line.count) }
    var answer = Data(), buffer = [UInt8](repeating: 0, count: 65536)
    while !answer.contains(10) { let n = read(fd, &buffer, buffer.count); if n <= 0 { break }; answer.append(contentsOf: buffer[..<n]) }
    return String(decoding: answer, as: UTF8.self)
}

struct HideIcons: AppIntent {
    static let title: LocalizedStringResource = "Hide Icons"
    static let description = IntentDescription("Hides the menu bar icons you picked.")
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        do { let r = try ask("cli", ["action": "status", "arg": ""]); NSLog("topframe-trial answer %@", String(r.prefix(80))); return .result(value: r) }
        catch { NSLog("topframe-trial error %@", "\(error)"); throw error }
    }
}

struct ShowIcons: AppIntent {
    static let title: LocalizedStringResource = "Show Hidden Icons"
    @Parameter(title: "Always Hidden too", default: false) var all: Bool
    static var parameterSummary: some ParameterSummary { Summary("Show hidden icons, Always Hidden too: \(\.$all)") }
    func perform() async throws -> some IntentResult { .result() }
}

@main
struct TopFrameActions: AppIntentsExtension {}

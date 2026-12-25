// Asks the running Top Frame over its socket, for the actions in the Shortcuts app.
import Foundation

struct Problem: Error, CustomLocalizedStringResourceConvertible {
    let text: String
    var localizedStringResource: LocalizedStringResource { "\(text)" }
}

private var uses = 0

/// Ends this program half a minute after its last action. macOS would keep it until the next restart.
private func leaveWhenIdle() {
    DispatchQueue.main.async {
        uses += 1
        let last = uses
        DispatchQueue.main.asyncAfter(deadline: .now() + 30) { if uses == last { exit(0) } }
    }
}

/// Runs a command in the app. Its answer comes back as text, its error as a message in Shortcuts.
@discardableResult
func topframe(_ action: String, _ arg: String = "") throws -> String {
    leaveWhenIdle()
    // The app listens in the user's temporary folder, …/T. In its sandbox this program is told another one, but still this
    // neighbour of it: …/0/ and its own name.
    var folder = [CChar](repeating: 0, count: 1024)
    guard confstr(_CS_DARWIN_USER_DIR, &folder, folder.count) > 0 else { throw Problem(text: "macOS names no folder for this user") }
    var place = String(cString: folder)
    if let own = Bundle.main.bundleIdentifier, place.hasSuffix("/\(own)/") { place.removeLast(own.count + 1) }
    if place.hasSuffix("/0/") { place.removeLast(2) }
    var address = sockaddr_un()
    address.sun_family = sa_family_t(AF_UNIX)
    let path = Array((place + "T/topframe.sock").utf8)
    guard path.count < MemoryLayout.size(ofValue: address.sun_path) else { throw Problem(text: "The path of the socket is too long") }
    withUnsafeMutableBytes(of: &address.sun_path) { $0.copyBytes(from: path) }
    let app = socket(AF_UNIX, SOCK_STREAM, 0)
    defer { close(app) }
    var limit = timeval(tv_sec: 20, tv_usec: 0), on: Int32 = 1
    setsockopt(app, SOL_SOCKET, SO_RCVTIMEO, &limit, socklen_t(MemoryLayout<timeval>.size))
    setsockopt(app, SOL_SOCKET, SO_NOSIGPIPE, &on, socklen_t(MemoryLayout<Int32>.size))
    let size = socklen_t(MemoryLayout<sockaddr_un>.size)
    let connected = withUnsafePointer(to: &address) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(app, $0, size) } }
    guard connected == 0 else {
        throw Problem(text: [EPERM, EACCES].contains(errno) ? "macOS keeps this action from reaching Top Frame" : "Open Top Frame first")
    }

    let request = try JSONSerialization.data(withJSONObject: ["v": 1, "cmd": "cli", "args": ["action": action, "arg": arg]]) + Data([10])
    var sent = 0
    while sent < request.count {
        let n = request.withUnsafeBytes { write(app, $0.baseAddress! + sent, request.count - sent) }
        guard n > 0 else { throw Problem(text: "Top Frame does not answer") }
        sent += n
    }
    var answer = Data(), part = [UInt8](repeating: 0, count: 65536)
    while !answer.contains(10) {
        let n = read(app, &part, part.count)
        guard n > 0 else { throw Problem(text: "Top Frame does not answer") }
        answer.append(contentsOf: part[..<n])
    }
    let reply = try JSONSerialization.jsonObject(with: answer) as? [String: Any] ?? [:]
    if let error = reply["err"] as? String { throw Problem(text: error) }
    guard let value = reply["ok"], !(value is NSNull) else { return "" }
    if let text = value as? String { return text }
    return String(decoding: try JSONSerialization.data(withJSONObject: value, options: [.prettyPrinted, .sortedKeys, .fragmentsAllowed]), as: UTF8.self)
}

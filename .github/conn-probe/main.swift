import Foundation
func dir(_ n: Int32) -> String { var b = [CChar](repeating: 0, count: 1024); let r = confstr(n, &b, b.count); return r > 0 ? String(cString: b) : "none \(errno)" }
print("id", Bundle.main.bundleIdentifier ?? "nil", "\ntemp", dir(_CS_DARWIN_USER_TEMP_DIR), "\nuser", dir(_CS_DARWIN_USER_DIR), "\ncache", dir(_CS_DARWIN_USER_CACHE_DIR), "\nNSTemp", NSTemporaryDirectory(), "\nhome", NSHomeDirectory(), "\nTMPDIR", ProcessInfo.processInfo.environment["TMPDIR"] ?? "nil")
func go(_ path: String) {
    var a = sockaddr_un(); a.sun_family = sa_family_t(AF_UNIX)
    withUnsafeMutableBytes(of: &a.sun_path) { $0.copyBytes(from: Array(path.utf8)) }
    let s = socket(AF_UNIX, SOCK_STREAM, 0)
    let r = withUnsafePointer(to: &a) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { connect(s, $0, socklen_t(MemoryLayout<sockaddr_un>.size)) } }
    let e = errno; print(r == 0 ? "OK  " : "no  ", path, r == 0 ? "" : String(cString: strerror(e))); close(s)
}
for p in CommandLine.arguments.dropFirst() { go(p) }

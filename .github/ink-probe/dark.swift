import Foundation
// dark 0|1: switches the appearance of the running session.
let h = dlopen("/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight", RTLD_NOW)
typealias Set = @convention(c) (Bool) -> Void
guard let p = dlsym(h, "SLSSetAppearanceThemeLegacy") else { print("no switch"); exit(1) }
unsafeBitCast(p, to: Set.self)(CommandLine.arguments[1] == "1")

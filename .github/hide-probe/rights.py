"""Does an app need a permission to read and change macOS's list? A control shows whether this Mac protects the file at all."""
import pathlib, plistlib, subprocess, time
from probe import App, W, bar, phase, say, sh, TOP, LOOK
import probe

say(sh("sw_vers; csrutil status; csrutil authenticated-root status; sysctl kern.bootargs; id; echo HOME=$HOME"))
phase("who has which right (2 = allowed)")
for db in ("/Library/Application Support/com.apple.TCC/TCC.db", str(pathlib.Path.home() / "Library/Application Support/com.apple.TCC/TCC.db")):
    say(db); say(sh(["sudo", "sqlite3", db, "select service, client, auth_value from access order by 1"])[:3500])
say(sh("ls -la ~/Library/Group\\ Containers | head -40"))
sh(f"clang -framework Cocoa -Wno-deprecated-declarations -o prefs {TOP}/prefs.m & swiftc -swift-version 5 -O -o look {LOOK} & clang -framework Cocoa -Wno-deprecated-declarations -o rights {TOP}/rights.m & wait", 300)
(W / "status_app").mkdir()
(W / "status_app/main.swift").write_text((TOP / "common.swift").read_text() + (TOP / "status.swift").read_text())
say(sh("swiftc -swift-version 5 -O -o status status_app/main.swift; ls look prefs rights status", 300)[-600:])
icon = App("a", "Icon", "r.icon", "/Applications", "status", ""); icon.make(); icon.start(); time.sleep(5)
say("icon shows:", bar("start")["a"])


def tool(name, id):
    d = pathlib.Path(f"/Applications/{name}.app/Contents/MacOS"); d.mkdir(parents=True, exist_ok=True)
    sh(["cp", "rights", str(d / "rights")])
    (d.parent / "Info.plist").write_bytes(plistlib.dumps(dict(
        CFBundleIdentifier=id, CFBundleName=name, CFBundleExecutable="rights", CFBundlePackageType="APPL", CFBundleVersion="1", LSUIElement=True)))
    sh(["codesign", "-s", "-", "-f", str(d.parent.parent)])
    return str(d.parent.parent)


def ask(app, id, *args):
    out = W / f"out-{args[0]}-{int(time.time() * 10)}.txt"; out.write_text("")
    sh(["tccutil", "reset", "All", id]); start = time.strftime("%Y-%m-%d %H:%M:%S")
    sh(["open", "-n", "--stdout", str(out), "--stderr", str(out), app, "--args", *args]); time.sleep(6)
    running = bool(sh(["pgrep", "-f", app + "/Contents/MacOS/"]))
    text = " ".join(out.read_text().split()); say(f"  {' '.join(args)[:90]} -> {text or '(no answer)'}{'   STILL WAITING' if running else ''}")
    if running:
        name = f"screen-{args[0]}.png"; sh(["screencapture", "-x", name]); sh(["sips", "-Z", "900", name]); shots.append(name)
    log = sh(f"sudo log show --start '{start}' --info --debug --style compact --predicate 'process == \"tccd\" OR process == \"cfprefsd\" OR process == \"sandboxd\" OR sender == \"Sandbox\"' 2>/dev/null | grep -iE '{id}|rights' | grep -viE 'BundleID=.*tccutil' | cut -c1-330 | head -14", 120)
    say("\n".join("        " + l for l in log.splitlines()))
    sh(["pkill", "-9", "-f", app + "/Contents/MacOS/"]); time.sleep(1)


shots = []
phase("controls: places that need a right"); a = tool("Rights", "r.rights")
other = [str(p) for p in (pathlib.Path.home() / "Library/Group Containers").glob("*/Library/Preferences/*.plist") if "controlcenter" not in str(p)][:1]
for w in (["messages"], ["tcc"], ["safari"], ["file"], ["folder"], *[["path", p] for p in other]):
    ask(a, "r.rights", *w)
phase("what Top Frame does")
ask(a, "r.rights", "prefs"); ask(a, "r.rights", "write", "r.icon", "0"); say("  icon shows:", bar("off")["a"]); ask(a, "r.rights", "write", "r.icon", "1"); say("  icon shows:", bar("on")["a"])
phase("the same with quarantine, as after a download"); b = tool("Fresh", "r.fresh")
sh(["xattr", "-w", "com.apple.quarantine", "0083;00000000;Safari;", b]); ask(b, "r.fresh", "prefs"); sh(["xattr", "-d", "com.apple.quarantine", b])
ask(b, "r.fresh", "write", "r.icon", "0"); say("  icon shows:", bar("off2")["a"]); ask(b, "r.fresh", "write", "r.icon", "1")
for s in shots[:3]:
    say("BEGIN", s); say(sh(["base64", "-b", "4000", "-i", s])); say("END", s)

"""Tries the new features on a real macOS 27 menu bar, and measures the CPU time and memory of the idle app."""
import json, os, pathlib, plistlib, shutil, socket, subprocess, sys, tempfile, time

new, old, pics = (pathlib.Path(p).resolve() for p in sys.argv[1:4])
pics.mkdir(parents=True, exist_ok=True)
work = pathlib.Path(tempfile.mkdtemp(prefix="probe.", dir="/tmp"))
BUNDLE = "io.github.ollama123.barwatch"
env = dict(os.environ, TOPFRAME_CONFIG_DIR=str(work / "config"), TOPFRAME_SOCK=str(work / "socket"), TOPFRAME_NO_WELCOME="1",
           TOPFRAME_ISOLATED="1", TOPFRAME_DEBUG="1")
fails = 0


def sh(*a, **k):
    return subprocess.run([str(x) for x in a], capture_output=True, text=True, timeout=k.pop("timeout", 60), **k)


def say(ok, text):
    global fails
    fails += not ok
    print(("PASS " if ok else "FAIL ") + text, flush=True)


def app(path, ident, program):
    macos = path / "Contents/MacOS"
    macos.mkdir(parents=True, exist_ok=True)
    shutil.copy(program, macos / program.name)
    (path / "Contents/Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": ident, "CFBundleName": path.stem, "CFBundleExecutable": program.name, "CFBundlePackageType": "APPL",
        "CFBundleVersion": "1", "LSUIElement": True}))
    sh("codesign", "-s", "-", "-f", path)
    return macos / program.name


def shot(name):
    sh("screencapture", "-x", pics / f"{name}.png")


def ask(cmd, args=None):
    s = socket.socket(socket.AF_UNIX); s.settimeout(30); s.connect(env["TOPFRAME_SOCK"])
    s.sendall((json.dumps({"v": 1, "cmd": cmd, "args": args}) + "\n").encode())
    r = json.loads(s.makefile().readline())
    return r


def settings(hide=None, bar=("cpu",), **more):
    c = work / "config"; c.mkdir(exist_ok=True)
    (c / "settings.json").write_text(json.dumps({"schema": 5, "ping_hosts": ["127.0.0.1"], "dns_probe": False, "captive_check": False,
        "update_check": False, "bar": list(bar), "hide": hide or {}, **more}))


running = None


def start(program):
    global running
    running = subprocess.Popen([str(program)], env=env, stdout=open(work / "app.txt", "a"), stderr=subprocess.STDOUT)
    for _ in range(75):
        if sh(program, "bar-rects", env=env).returncode == 0:
            return
        time.sleep(.2)
    say(False, "it did not start: " + (work / "app.txt").read_text()[-500:])


def stop():
    running.terminate()
    try:
        running.wait(10)
    except subprocess.TimeoutExpired:
        running.kill(); say(False, "it did not quit")


def cli(*a):
    r = sh(TOP, *a, env=env)
    return (r.stdout + r.stderr).strip()


def seconds(pid):
    t = sh("ps", "-o", "cputime=", "-p", pid).stdout.strip()
    total = 0.0
    for p in t.split(":"):
        total = total * 60 + float(p or 0)
    return total


def pids(name):
    return sh("pgrep", "-x", name).stdout.split()


def cost(label, secs=60):
    """CPU time of the app, what it started and the log daemons over a minute, and the memory of the app."""
    who = {"app": [str(running.pid)], "children": sh("pgrep", "-P", running.pid).stdout.split(), "logd": pids("logd"), "diagnosticd": pids("diagnosticd"),
           "MenuBarAgent": pids("MenuBarAgent"), "WindowServer": pids("WindowServer")}
    before = {k: sum(seconds(p) for p in v) for k, v in who.items()}
    time.sleep(secs)
    after = {k: sum(seconds(p) for p in v) for k, v in who.items()}
    mem = [l.strip() for l in sh("footprint", running.pid).stdout.splitlines() if "Footprint" in l][:1]
    child = [sh("ps", "-o", "rss=,comm=", "-p", p).stdout.strip() for p in who["children"]]
    print(f"COST {label}: " + ", ".join(f"{k} {(after[k] - before[k]) / secs * 100:.2f}%" for k in who), mem, child, flush=True)


print(sh("sw_vers").stdout, sh("csrutil", "status").stdout, flush=True)
# macOS's own list of permissions on this throwaway Mac: nobody can click in System Settings here.
db = "/Library/Application Support/com.apple.TCC/TCC.db"
r = sh("sudo", "sqlite3", db, f"INSERT OR REPLACE INTO access (service,client,client_type,auth_value,auth_reason,auth_version,flags,indirect_object_identifier) VALUES('kTCCServiceAccessibility','{BUNDLE}',0,2,4,1,0,'UNUSED');")
print("permission:", r.returncode, r.stderr[:300], flush=True)

TOP = app(pathlib.Path("/Applications/Top Frame.app"), BUNDLE, new)
# ---- what it costs, old and new in the same place, each with nothing hidden and with the clock hidden
plain = dict(bar=("cpu", "mem"))
noclock = {"enabled": True, "system_items": [0, 1, 3, 4, 5, 6, 7, 8], "auto_rehide_s": 0, "click_away": False}
for name, program in (("old", old), ("new", new)):
    app(pathlib.Path("/Applications/Top Frame.app"), BUNDLE, program)
    for what, hide in (("nothing hidden", {}), ("clock hidden", noclock)):
        settings(hide, **plain); start(TOP); time.sleep(20); cost(f"{name}, {what}", 45)
        if what == "clock hidden" and name == "new":
            print("what it does meanwhile:", sh("sample", running.pid, "8", "-mayDie", timeout=60).stdout[:6000], flush=True)
        stop()
say(not sh("pgrep", "-f", "topframe-live").stdout.strip(), "nothing reads the log after quitting")

# ---- icons
colours = {"A": "ff0000", "B": "00c800", "C": "0050ff"}
logs = {}
for n, c in colours.items():
    prog = app(pathlib.Path(f"/Applications/Menu{n}.app"), f"test.menu.{n.lower()}", pathlib.Path("menuicon").resolve())
    logs[n] = work / f"{n}.txt"
    subprocess.Popen([str(prog)], env=dict(os.environ, ICON_COLOUR=c), stdout=open(logs[n], "w"), stderr=subprocess.DEVNULL)
time.sleep(25)


def opened(n):
    return logs[n].read_text().count("open")


def esc():
    sh("osascript", "-e", 'tell application "System Events" to key code 53'); time.sleep(.6)


settings({"enabled": True, "hidden": ["test.menu.a"], "auto_rehide_s": 3, "click_away": False},
         bar=("cpu", "siri", "quicknote", "media", "notifications", "shortcuts", "users", "airdrop", "lock"))
start(TOP); time.sleep(4); shot("01-own-items")
print("accessibility:", ask("accessibility", {"ask": False}), flush=True)
icons = cli("icons"); print("icons:", icons[:1500], flush=True)
say("test.menu.b" in icons and "sys:2" in icons, "the icons are listed")
say("test.menu.a" not in icons, "a hidden one is not among them")
n = opened("B"); print(cli("open-icon", "MenuB")); time.sleep(1); shot("02-open-shown"); say(opened("B") == n + 1, "a click opens the menu of a visible icon"); esc()
n = opened("A"); print(cli("open-icon", "MenuA")); time.sleep(.6); shot("03-open-hidden"); say(opened("A") == n + 1, "the menu of a hidden icon opens"); time.sleep(2)
shot("04-open-hidden-later"); say("test.menu.a" in cli("icons"), "the icon stays while its menu is open"); esc(); time.sleep(6)
say("test.menu.a" not in cli("icons"), "and hides again after"); shot("05-hidden-again")
print(cli("show-icon", "MenuA")); time.sleep(1.5); say("test.menu.a" in cli("icons"), "show-icon brings it back"); time.sleep(12)
say("test.menu.a" not in cli("icons"), "for a few seconds")
print(cli("open-icon", "wifi")); time.sleep(1); shot("06-wifi"); esc()


def order():
    try:
        return [i["id"] for i in json.loads(cli("icons"))["icons"] if i["id"] and i["id"].startswith("test.")]
    except Exception as e:
        return [str(e)]


was = order(); print("order:", was)
if len(was) == 2:
    for after in ("after", "before"):
        print(cli("move", was[0], after, was[1])); time.sleep(1.5); now = order(); print("order:", now, flush=True)
        say(now == (was[::-1] if after == "after" else was), f"move {after}"); shot(f"07-{after}")
r = cli("notification-center"); print(r); time.sleep(.6); shot("08-notification-center"); say("Opened" in r, "Notification Center opens")
r = cli("notification-center"); print(r); say("Closed" in r, "and closes again"); time.sleep(1)
# ---- the clock is hidden
s = ask("settings_get")["ok"]; s["hide"]["system_items"] = [0, 1, 3, 4, 5, 6, 7, 8]; s["bar"] = ["cpu", "notifications"]; ask("settings_set", {"settings": s})
time.sleep(4); shot("09-no-clock"); r = cli("notification-center"); print(r); time.sleep(.6); shot("10-notification-center-hidden-clock"); say("Opened" in r, "it opens while the clock is hidden")
time.sleep(4); say("sys:2" in cli("icons"), "and stays while it is open"); print(cli("notification-center")); time.sleep(6); shot("11-after"); say("sys:2" not in cli("icons"), "the clock hides again after")
n = opened("A"); print(cli("open-icon", "MenuA")); time.sleep(.6); say(opened("A") == n + 1, "a hidden icon opens while the clock is hidden"); esc(); time.sleep(6)
# ---- the chevron as a list
s = ask("settings_get")["ok"]; s["hide"]["reveal_as"] = "list"; s["hide"]["chevron_style"] = "wide"; ask("settings_set", {"settings": s}); time.sleep(4)
rects = json.loads(cli("bar-rects")); print("rects:", json.dumps(rects)[:700], flush=True)
chev = next((r for r in rects if "chevron" in r["module"] or r["module"] == "hide"), None)
if chev and chev["rect"]:
    (unit, at), (_, size) = next(iter(chev["rect"]["position"].items())), next(iter(chev["rect"]["size"].items()))
    k = 1
    x, y = (at["x"] + size["width"] / 2) / k, (at["y"] + size["height"] / 2) / k
    (work / "click.swift").write_text('import CoreGraphics\nimport Foundation\nlet p = CGPoint(x: Double(CommandLine.arguments[1])!, y: Double(CommandLine.arguments[2])!)\nfor t in [CGEventType.mouseMoved, .leftMouseDown, .leftMouseUp] { CGEvent(mouseEventSource: nil, mouseType: t, mouseCursorPosition: p, mouseButton: .left)!.post(tap: .cghidEventTap); usleep(t == .mouseMoved ? 900000 : 60000) }\n')
    sh("swiftc", "-O", "-o", work / "click", work / "click.swift", timeout=120)
    sh(work / "click", x, y); time.sleep(1); shot("12-chevron-list"); esc(); esc()
s = ask("settings_get")["ok"]; s["bar"] = ["siri", "quicknote", "media"]; ask("settings_set", {"settings": s}); time.sleep(4); shot("12b-siri-note-media")
s = ask("settings_get")["ok"]; s["hide"]["system_items"] = list(range(9)); s["hide"]["chevron_right"] = True; s["hide"]["chevron_style"] = "smalldot"; ask("settings_set", {"settings": s}); time.sleep(4); shot("13-chevron-right")
stop(); sh("pkill", "-f", "Menu[ABC].app")
print("app log:", (work / "app.txt").read_text()[-3000:])
print("fails:", fails)
sys.exit(fails > 0)

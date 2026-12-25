#!/usr/bin/env python3
"""open.py PROGRAM FOLDER: opens, shows and moves real icons with the real app on a real macOS 27 menu bar.

The apps of this test print when their menu opens, so a menu that only seems to open does not pass. PROGRAM is a built
`barwatch`, the pictures go to FOLDER. For a CI Mac, like run.sh: it puts apps into /Applications, clicks, and gives
Top Frame Accessibility in macOS's own list, because nobody can click Allow there.
"""
import json, os, pathlib, plistlib, shutil, socket, struct, subprocess, sys, tempfile, time

if not os.environ.get("CI"):
    sys.exit("This writes to /Applications and takes over the mouse. Set CI=1 to run it anyway.")
program, pictures = (pathlib.Path(p).resolve() for p in sys.argv[1:3])
pictures.mkdir(parents=True, exist_ok=True)
here = pathlib.Path(__file__).resolve().parent
work = pathlib.Path(tempfile.mkdtemp(prefix="open.", dir="/tmp"))
BUNDLE = "io.github.ollama123.barwatch"
CLOCK, NOT_THE_CLOCK = "sys:2", [0, 1, 3, 4, 5, 6, 7, 8]
env = dict(os.environ, TOPFRAME_CONFIG_DIR=str(work / "config"), TOPFRAME_SOCK=str(work / "socket"), TOPFRAME_NO_WELCOME="1",
           TOPFRAME_ISOLATED="1", TOPFRAME_DEBUG="1")
fails = shots = 0


def sh(*args, **more):
    return subprocess.run([str(a) for a in args], capture_output=True, text=True, timeout=more.pop("timeout", 60), **more)


def check(ok, what, detail=""):
    global fails, shots
    fails += not ok
    shots += 1
    sh("screencapture", "-x", pictures / f"open-{shots:02}-{'-'.join(what.split())}.png")
    print(("PASS " if ok else "FAIL ") + what + ("" if ok else f": {detail}"), flush=True)


def bundle(path, ident, binary):
    macos = path / "Contents/MacOS"
    macos.mkdir(parents=True, exist_ok=True)
    shutil.copy(binary, macos / binary.name)
    (path / "Contents/Info.plist").write_bytes(plistlib.dumps({
        "CFBundleIdentifier": ident, "CFBundleName": path.stem, "CFBundleExecutable": binary.name,
        "CFBundlePackageType": "APPL", "CFBundleVersion": "1", "LSUIElement": True}))
    sh("codesign", "-s", "-", "-f", path)
    return macos / binary.name


def topframe(*args):
    r = sh(app, *args, env=env)
    return (r.stdout + r.stderr).strip()


def ask(cmd, args=None):
    """What the dashboard would get."""
    s = socket.socket(socket.AF_UNIX)
    s.settimeout(30)
    s.connect(env["TOPFRAME_SOCK"])
    s.sendall((json.dumps({"v": 1, "cmd": cmd, "args": args}) + "\n").encode())
    return json.loads(s.makefile().readline())


def icons():
    try:
        return [i["id"] for i in json.loads(topframe("icons"))["icons"]]
    except (ValueError, KeyError):
        return []


def soon(test, seconds=15):
    until = time.time() + seconds
    while not test():
        if time.time() > until:
            return False
        time.sleep(.4)
    return True


def change(**hide):
    s = ask("settings_get")["ok"]
    s["hide"].update(hide)
    ask("settings_set", {"settings": s})


def pixels(bmp):
    """The pixels of a picture below the menu bar, from the top."""
    start, (width, height), bits = int.from_bytes(bmp[10:14], "little"), struct.unpack("<ii", bmp[18:26]), int.from_bytes(bmp[28:30], "little")
    size = (width * bits + 31) // 32 * 4
    rows = [bmp[start + i * size:start + (i + 1) * size] for i in range(abs(height))]
    return b"".join((rows[::-1] if height > 0 else rows)[40:])


def screen():
    sh("screencapture", "-x", work / "screen.png")
    sh("sips", "-s", "format", "bmp", work / "screen.png", "--out", work / "screen.bmp")
    return pixels((work / "screen.bmp").read_bytes())


def same(a, b):
    """Whether two pictures show the same, but for a badge in the Dock. The open panel changes at least 3 in 1000."""
    return len(a) == len(b) and sum(x != y for x, y in zip(a, b)) < len(a) / 1000


def center(what, opens):
    """Clicks the clock through Top Frame. Its word alone does not count: a notification has the window the panel has."""
    said = topframe("notification-center").strip('"')
    good = soon(lambda: same(screen(), closed) != opens, 4)
    check(good and said in ("Opened" if opens else "Closed", "Clicked"), what, said)


def close_menu():
    sh("osascript", "-e", 'tell application "System Events" to key code 53')
    time.sleep(.5)


def dashboard(rest):
    """Clicks the CPU item after the pointer has rested on it for `rest` ms: what click.swift says about the dashboard."""
    rect = next(i["rect"] for i in json.loads(topframe("bar-rects")) if i["module"] == "cpu")
    (unit, at), size = next(iter(rect["position"].items())), next(iter(rect["size"].values()))
    middle = at["x"] + size["width"] / 2, at["y"] + size["height"] / 2
    return json.loads(sh(work / "click", *middle, rest, *(["px"] if unit == "Physical" else [])).stdout)


def keep_ready(seconds):
    ask("settings_set", {"settings": ask("settings_get")["ok"] | {"ui_keep_s": seconds}})


def opens(name, what):
    before = logs[name].read_text().count("open")
    said = topframe("open-icon", f"Menu{name}")
    check(soon(lambda: logs[name].read_text().count("open") == before + 1, 3), what, said)


for name in "menu", "click":
    sh("swiftc", "-O", "-o", work / name, here / f"{name}.swift", timeout=300)
grant = ("INSERT OR REPLACE INTO access (service,client,client_type,auth_value,auth_reason,auth_version,flags,"
         f"indirect_object_identifier) VALUES('kTCCServiceAccessibility','{BUNDLE}',0,2,4,1,0,'UNUSED');")
sh("sudo", "sqlite3", "/Library/Application Support/com.apple.TCC/TCC.db", grant)
app = bundle(pathlib.Path("/Applications/Top Frame.app"), BUNDLE, program)
# GitHub's Macs have Notification Center switched off.
agent, me = "com.apple.notificationcenterui.agent", f"gui/{os.getuid()}"
sh("launchctl", "enable", f"{me}/{agent}")
sh("launchctl", "bootstrap", me, "/System/Library/LaunchAgents/com.apple.notificationcenterui.plist")
sh("launchctl", "kickstart", f"{me}/{agent}")
logs, started = {}, []
for name, colour in {"A": "ff0000", "B": "00c800", "C": "0050ff"}.items():
    binary = bundle(pathlib.Path(f"/Applications/Menu{name}.app"), f"test.menu.{name.lower()}", work / "menu")
    logs[name] = work / f"{name}.txt"
    started.append(subprocess.Popen([binary], env=dict(os.environ, ICON_COLOUR=colour), stdout=open(logs[name], "w"),
                                    stderr=subprocess.DEVNULL))
(work / "config").mkdir()
(work / "config/settings.json").write_text(json.dumps({
    "schema": 5, "ping_hosts": ["127.0.0.1"], "dns_probe": False, "captive_check": False, "update_check": False, "bar": ["cpu"],
    "hide": {"enabled": True, "hidden": ["test.menu.a"], "auto_rehide_s": 3, "click_away": False}}))
started.append(subprocess.Popen([app], env=env, stdout=open(work / "app.txt", "w"), stderr=subprocess.STDOUT))
soon(lambda: sh(app, "bar-rects", env=env).returncode == 0, 20)

check(soon(lambda: {"test.menu.b", "test.menu.c", CLOCK} <= set(icons()) and "test.menu.a" not in icons(), 40),
      "the icons on the bar are listed without the hidden one", icons())
opens("B", "the menu of a visible icon opens")
close_menu()
opens("A", "the menu of a hidden icon opens")
time.sleep(4)
check("test.menu.a" in icons(), "the icon stays while its menu is open")
close_menu()
check(soon(lambda: "test.menu.a" not in icons()), "and hides again after")
said = topframe("show-icon", "MenuA")
check(soon(lambda: "test.menu.a" in icons(), 5), "one icon comes back alone", said)
check(soon(lambda: "test.menu.a" not in icons(), 20), "and hides by itself")

mine = [i for i in icons() if i in ("test.menu.b", "test.menu.c")]
for side, wanted in (("after", mine[::-1]), ("before", mine)):
    said = topframe("move", mine[0], side, mine[1])
    check(soon(lambda: [i for i in icons() if i in mine] == wanted, 4), f"an icon moves {side} another one", said)

closed = screen()
center("Notification Center opens", True)
center("and closes", False)
change(system_items=NOT_THE_CLOCK)
check(soon(lambda: icons() and CLOCK not in icons()), "the clock is hidden", icons())
opens("A", "a hidden icon opens while the clock is hidden")
close_menu()
soon(lambda: icons() and CLOCK not in icons() and "test.menu.a" not in icons())
closed = screen()
center("Notification Center opens while the clock is hidden", True)
time.sleep(4)
check(not same(screen(), closed), "and stays open")
center("and closes, too", False)
check(soon(lambda: icons() and CLOCK not in icons()), "the clock hides again after", icons())

# The dashboard starts out of sight while the pointer rests on its icon, and the click only shows it.
for rest, ready, what in (0, 0, "a click opens the dashboard"), (2000, 5, "a dashboard started before the click opens"):
    times = []
    for _ in range(3):
        keep_ready(ready)
        seen = dashboard(rest)
        times.append(seen["ms"])
        good = seen["ms"] >= 0 and not seen["early"] and not seen["front_changed"]
        if not good:
            break
        time.sleep(1)
        close_menu()  # Escape only reaches a dashboard that has the keyboard
        good = soon(lambda: sh(work / "click").stdout.strip() == "false", 4)
        keep_ready(0)
        time.sleep(6)  # a kept one is gone after five seconds
        if not good:
            seen = "Escape did not close it"
            break
    check(good, what, seen)
    print(f"     {times} ms after the click")

for p in started[::-1]:
    p.terminate()
for p in started:
    p.wait(20)
check(not sh("pgrep", "-f", "topframe-live").stdout.strip(), "nothing of Top Frame runs after it quit")
if fails:
    print((work / "app.txt").read_text()[-4000:])
print(f"{fails} of {shots} failed" if fails else "All right.")
sys.exit(fails > 0)

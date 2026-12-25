"""Why do Top Frame's own icons go with the clock, and does swapping one allow-list for the next bring icons back without a gap?"""
import json, os, pathlib, re, shutil, socket, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
HERE = pathlib.Path(__file__).resolve().parent; TEST = HERE.parents[1] / "scripts/hide-test"
OUT = pathlib.Path(sys.argv[1]).resolve(); OUT.mkdir(exist_ok=True)
W = pathlib.Path("/private/tmp/swap"); shutil.rmtree(W, ignore_errors=True); W.mkdir(); os.chdir(W)
HOME = pathlib.Path.home(); (HOME / "Applications").mkdir(exist_ok=True)
COLOURS = dict(a="ff0000", b="00c800", c="0050ff", d="ff00ff")
os.environ["ICONS"] = " ".join(f"{k}={v}" for k, v in COLOURS.items())
ENV = dict(TOPFRAME_CONFIG_DIR=str(W / "config"), TOPFRAME_SOCK=str(W / "sock"), TOPFRAME_NO_WELCOME="1", TOPFRAME_ISOLATED="1", TOPFRAME_DEBUG="1")
os.environ.update(ENV); T0 = time.time()


def say(*a): print(*a, flush=True)
def sh(c, t=120):
    try:
        r = subprocess.run(c, shell=isinstance(c, str), capture_output=True, text=True, errors="replace", timeout=t); return (r.stdout + r.stderr).strip()
    except subprocess.TimeoutExpired: return "TIMEOUT"
def phase(t): say(f"\n== [{time.time() - T0:.0f} s] {t}")


def build():
    jobs = [f"swiftc -swift-version 5 -O -o {n} {TEST}/{n}.swift" for n in ("icon", "look")] + [
        f"clang -O1 -framework Cocoa -Wno-deprecated-declarations -o {n} {HERE}/{n}.m" for n in ("film", "assess", "prefs")]
    with ThreadPoolExecutor() as ex:
        for j, o in zip(jobs, ex.map(sh, jobs)):
            if "error" in o: say("BUILD", j, o[:1500])


def app(letter, folder):
    p = pathlib.Path(folder) / f"Icon{letter.upper()}.app"; m = p / "Contents/MacOS"; m.mkdir(parents=True, exist_ok=True); shutil.copy("icon", m)
    keys = dict(CFBundleIdentifier=f"test.icon.{letter}", CFBundleName=p.stem, CFBundleExecutable="icon", CFBundlePackageType="APPL", CFBundleVersion="1", LSUIElement=True, IconColour=COLOURS[letter])
    import plistlib; (p / "Contents/Info.plist").write_bytes(plistlib.dumps(keys)); sh(["codesign", "-s", "-", "-f", str(p)]); return p


N = 0
def look(name):
    global N; N += 1; return sh(["./look", str(OUT), f"{N:02}-{name}"]).split(": ", 1)[-1]
class film:
    """Films the menu bar for `secs` while the block runs."""
    def __init__(s, name, secs): global N; N += 1; s.name, s.secs = f"{N:02}-{name}", secs
    def __enter__(s): s.p = subprocess.Popen(["./film", str(OUT), s.name, str(s.secs)], stdout=subprocess.PIPE, text=True); time.sleep(.4)
    def __exit__(s, *_): say(f"     film {s.name}:"); say(s.p.communicate()[0].rstrip())


def ask(cmd, args=None):
    c = socket.socket(socket.AF_UNIX); c.settimeout(20); c.connect(ENV["TOPFRAME_SOCK"]); c.sendall((json.dumps(dict(v=1, cmd=cmd, args=args)) + "\n").encode())
    r = json.loads(c.makefile().readline()); return r.get("ok", r)
def change(**hide):
    s = ask("settings_get"); bar = hide.pop("bar", None); s["hide"].update(hide)
    if bar: s["bar"] = bar
    r = ask("settings_set", dict(settings=s)); return r if isinstance(r, dict) and "err" in r else None
def settings(bar, **hide):
    d = W / "config"; d.mkdir(exist_ok=True); (d / "settings.json").unlink(missing_ok=True)
    h = dict(enabled=False, hidden=[], auto_rehide_s=0, click_away=False); h.update(hide)
    (d / "settings.json").write_text(json.dumps(dict(schema=5, ping_hosts=["127.0.0.1"], dns_probe=False, captive_check=False, update_check=False, bar=bar, hide=h)))
TF = pathlib.Path("/Applications/Top Frame.app")
def cli(*a): return sh([str(TF / "Contents/MacOS/barwatch"), *a])
def start(path=TF):
    global TF; TF = path
    with open(W / "app.txt", "a") as f: subprocess.Popen([str(TF / "Contents/MacOS/barwatch")], stdout=f, stderr=f, start_new_session=True)
    for _ in range(75):
        if (W / "sock").exists() and '"module"' in cli("bar-rects"): return
        time.sleep(.2)
    say("!! Top Frame did not start:", (W / "app.txt").read_text()[-600:])
def stop():
    sh("pkill -x barwatch"); [time.sleep(.2) for _ in range(40) if sh("pgrep -x barwatch")]
def own():
    out = cli("bar-rects")
    try: items = json.loads(out)
    except Exception: return out[:300]
    def one(i):
        r = i["rect"]
        if not r: return f"{i['module']} none" + ("" if i["parts"] else " (empty)")
        p, z = (next(iter(r[k].values())) for k in ("position", "size")); return f"{i['module']} x={p['x']:.0f} {z['width']:.0f}x{z['height']:.0f}" + ("" if i["parts"] else " (empty)")
    return "; ".join(one(i) for i in items)
def state(name): say(f"     {name}: {look(name)}\n         own: {own()}")
def filed(): say("         macOS files it as:", " | ".join(l.strip()[:400] for l in sh(["./prefs", "find", "io.github.ollama123.barwatch", "barwatch"]).splitlines() if "isAllowed" in l))
FULL = "0,1,2,3,4,5,6,7,8"; NOCLOCK = "0,1,3,4,5,6,7,8"; IDS = "test.icon.a,test.icon.b,test.icon.c,io.github.ollama123.barwatch"
def without(i): return ",".join(x for x in IDS.split(",") if x != i)
def assess(*steps): say("\n".join("    " + l for l in sh(["./assess", *steps]).splitlines()))


def own_icons():
    many = ["cpu", "mem", "net", "ping", "privacy", "timer"]
    phase("1. Top Frame in /Applications with several items; the clock is hidden while it runs")
    settings(many); start(); time.sleep(8); state("tf-start"); filed(); say("     who owns windows there:"); say(sh(["./film", "windows"])[:5000])
    with film("tf-hide-clock", 5): time.sleep(.5); say(change(enabled=True, system_items=[0, 1, 3, 4, 5, 6, 7, 8]) or "")
    state("tf-clock-hidden"); time.sleep(3); state("tf-clock-hidden-later"); say(sh(["./film", "windows"])[:5000])
    with film("tf-new-item", 6): time.sleep(.3); say(change(bar=["cpu", "mem", "disk", "net", "ping", "privacy", "timer"]) or "")
    state("tf-new-item-after")
    with film("tf-timer", 4): say("     timer:", cli("timer", "5")[:200])
    state("tf-timer-after"); stop(); time.sleep(1)
    phase("2. it starts with the clock hidden, six times")
    for i in range(6):
        settings(many, enabled=True, system_items=[0, 1, 3, 4, 5, 6, 7, 8])
        with film(f"tf-boot-{i}", 6): start()
        state(f"tf-boot-{i}-after"); stop(); time.sleep(1.5)
    phase("3. it runs from ~/Applications")
    global TF; away = HOME / "Applications/Top Frame.app"; shutil.move("/Applications/Top Frame.app", away)
    settings(many); start(away); time.sleep(6); state("tf-home"); filed()
    with film("tf-home-hide-clock", 4): say(change(enabled=True, system_items=[0, 1, 3, 4, 5, 6, 7, 8]) or "")
    state("tf-home-clock-hidden"); stop(); time.sleep(1)
    phase("4. it is moved back to /Applications"); shutil.move(away, "/Applications/Top Frame.app")
    settings(many); start(pathlib.Path("/Applications/Top Frame.app")); time.sleep(6); state("tf-moved"); filed()
    with film("tf-moved-hide-clock", 4): say(change(enabled=True, system_items=[0, 1, 3, 4, 5, 6, 7, 8]) or "")
    state("tf-moved-clock-hidden"); stop(); time.sleep(1)


def swaps():
    phase("5. the assertion by itself: a is hidden, then allowed again by the next list")
    for title, order in dict(waits=["wait 600", "off one"], at_once=["off one", "wait 600"]).items():
        say(f"  the old list goes {title.replace('_', ' ')}")
        with film(f"swap-{title}", 9):
            assess(f"on one {FULL} {without('test.icon.a')}", "wait 2500", f"on two {FULL} {IDS}", *order, "wait 2000", "off two", "wait 1500")
    say("  the same with the clock")
    with film("swap-clock", 9):
        assess(f"on one {NOCLOCK} {IDS}", "wait 2500", f"on two {FULL} {IDS}", "wait 600", "off one", "wait 2000", "off two", "wait 1500")
    say("  a stays hidden, only the list changes: does anything flash?")
    with film("swap-same", 8):
        assess(f"on one {FULL} {without('test.icon.a')}", "wait 2000", f"on two {NOCLOCK} {without('test.icon.a')}", "wait 600", "off one", "wait 2000", f"on three {FULL} {without('test.icon.a')}", "off two", "wait 2000", "off three", "wait 500")
    say("  let go and hide again after 0.7 s, as now")
    with film("release", 6):
        assess(f"on one {FULL} {without('test.icon.a')}", "wait 2000", "off one", "wait 700", f"on two {NOCLOCK} {IDS}", "wait 2000", "off two", "wait 500")
    phase("6. an app starts while a list that allows it is held; then the same list anew; then let go")
    sh("pkill -f IconB.app")
    with film("starts-under-list", 13):
        assess(f"on one {FULL} {IDS}", "wait 1500", "run open -n -g /Applications/IconB.app", "wait 3000", f"on two {FULL} {IDS}", "wait 600", "off one", "wait 2000", f"on three {NOCLOCK} {IDS}", "off two", "wait 2000", "off three", "wait 1500")
    phase("7. can a list name an app outside /Applications? (c)")
    c = str(HOME / "Applications/IconC.app"); exe = c + "/Contents/MacOS/icon"
    for i, extra in enumerate([exe, "file://" + exe, c, "file://" + c, "icon", "IconC", "adhocBinary:" + exe]):
        sh(["./assess", f"on one {FULL} {IDS},{extra}", "wait 1200", "run ./look shots x > c.txt", "off one", "wait 300"]); say("    ", extra.replace(str(HOME), "~"), "->", (W / "c.txt").read_text().strip() if (W / "c.txt").exists() else "?")
        time.sleep(1)


def system_items():
    phase("8. macOS's own switches for its own icons")
    say(sh("defaults -currentHost read com.apple.controlcenter | head -60")); say("  --- any host"); say(sh("defaults read com.apple.controlcenter | cut -c1-300 | head -60"))
    say("  --- the group"); say(sh(f"plutil -p '{HOME}/Library/Group Containers/group.com.apple.controlcenter/Library/Preferences/group.com.apple.controlcenter.plist' | cut -c1-200 | head -60"))
    say("  --- clock"); say(sh("defaults read com.apple.menuextra.clock"))
    look("sys-before")
    for key in ("Sound", "WiFi", "Bluetooth", "Display", "Battery", "KeyboardBrightness", "ScreenMirroring", "FocusModes", "Clock", "ControlCenter"):
        old = sh(f"defaults -currentHost read com.apple.controlcenter {key}")
        with film(f"sys-{key}", 5):
            sh(f"defaults -currentHost write com.apple.controlcenter {key} -int 2"); time.sleep(2); sh(f"defaults -currentHost write com.apple.controlcenter {key} -int 8")
        say(f"     {key} was {old[-60:]}")
        sh(f"defaults -currentHost write com.apple.controlcenter {key} -int {old}" if old.isdigit() else f"defaults -currentHost delete com.apple.controlcenter {key}")


def main():
    say(sh("sw_vers")); COLOURS.update(k="00ffff", l="ff9600"); os.environ["ICONS"] = " ".join(f"{k}={v}" for k, v in COLOURS.items()); build(); (W / "shots").mkdir()
    say(sh(f"swiftc -swift-version 5 -O -o late {HERE}/late.swift")[:800])
    for l, folder in dict(a="/Applications", b="/Applications", c=HOME / "Applications").items(): sh(["open", "-n", "-g", str(app(l, folder))])
    k = app("k", "/Applications"); shutil.copy("late", k / "Contents/MacOS/icon"); sh(["codesign", "-s", "-", "-f", str(k)]); sh(["open", "-n", "-g", str(k)]); time.sleep(5)
    all_ = IDS + ",test.icon.k"; no_a = all_.replace("test.icon.a,", ""); no_b = all_.replace("test.icon.b,", "")
    phase("A. an app makes a second icon (l) while a list that allows it is held; then the same list anew")
    with film("late", 11): assess(f"on one {FULL} {all_}", "wait 1500", "run pkill -USR1 -f IconK.app", "wait 2500", f"on two {FULL} {all_}", "wait 300", "off one", "wait 2500", "off two", "wait 1500")
    phase("A2. it hides and shows that icon again while a list is held")
    with film("toggle", 9): assess(f"on one {FULL} {all_}", "wait 1200", "run pkill -USR2 -f IconK.app", "wait 1200", "run pkill -USR2 -f IconK.app", "wait 2500", f"on two {FULL} {all_}", "wait 300", "off one", "wait 2000", "off two", "wait 500")
    phase("B. an app that is not on the list starts; then a list with it")
    sh("pkill -f IconB.app"); time.sleep(1)
    with film("unlisted", 10): assess(f"on one {FULL} {no_b}", "wait 1500", "run open -n -g /Applications/IconB.app", "wait 3000", f"on two {FULL} {all_}", "wait 300", "off one", "wait 2500", "off two", "wait 1000")
    for gap in (0, 30, 100, 300):
        phase(f"C. the old list goes {gap} ms after the new one; a must stay hidden, then the clock and a must come back")
        with film(f"gap-{gap}", 9): assess(f"on one {FULL} {no_a}", "wait 1500", f"on two {NOCLOCK} {no_a}", f"wait {gap}", "off one", "wait 1800", f"on three {FULL} {all_}", f"wait {gap}", "off two", "wait 2000", "off three", "wait 500")
        look(f"gap-{gap}-end")
    phase("done")


main()

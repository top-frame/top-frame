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
# ---- what it costs
OLD = app(work / "Old Frame.app", "test.old.frame", old)
plain = dict(bar=("cpu", "mem"))
for round in (1, 2):
    for name, program in (("5.0.5", OLD), ("5.1.0", TOP)):
        settings(**plain); start(program); time.sleep(15); cost(f"{name}, defaults, {round}", 45); stop()
sys.exit(fails > 0)

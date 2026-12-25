"""An icon is hidden by its switch, then macOS files another icon there: is the first one stuck, and what brings it back?"""
import pathlib, shutil, subprocess, sys, time
sys.argv = sys.argv[:1]
from probe import App, W, bar, build, phase, say, sh
import probe, re


def entries(only):
    out = []
    for line in sh(["./prefs", "dump"]).splitlines():
        m = re.search(r"location=(\{.*?\});menuItemLocations=(.*)$", line) if "isAllowed" in line else None
        if m:
            find = lambda t: [(a or b.replace("file://", "")).replace(str(W), "~w").replace("/Contents/MacOS/", "//") for a, b in re.findall(r'"_0"="?([^";{]+)"?;|relative="([^"]+)"', t)]
            e = (find(m[1]), "on" if "isAllowed=1" in line else "off", find(m[2]))
            if only in str(e): out.append(f"{e[0][0]} {e[1]}: [{', '.join(e[2])}]")
    return " | ".join(out) or "no entry"


def show(what, *letters, only):
    icons = bar(re.sub(r"\W+", "-", what)[:36]); say(f"  {what}: " + ", ".join(f"{l}={'shows' if icons[l] else 'GONE'}" for l in letters) + f"   {entries(only)}")
    return icons


def do(*args, wait=1.5):
    out = sh(["./prefs", *args]); time.sleep(wait)
    if "wrote" not in out: say("   !", args, out.splitlines()[-1])


def until(letter, seconds=14):
    t = time.time()
    while time.time() - t < seconds and not bar("wait")[letter]:
        time.sleep(.4)


def pair(n, delay):
    j = App("j", f"Kid{n}", f"d{n}.child", "/Applications", "status", "")
    i = App("i", f"Boss{n}", f"d{n}.host", "/Applications", "status", "", ProbeChild=f"/Applications/Kid{n}.app/Contents/MacOS/probe", ProbeDelay=str(delay))
    i.make(); j.make(); return i, j


def main():
    say(sh("sw_vers")); build()
    for n, recover in ((1, "on, then add, off, on"), (2, "add while off, then on"), (3, "add and on at once")):
        phase(f"{n}. the host is hidden, then it starts a child; recovery: {recover}")
        i, j = pair(n, 11); i.start(); until("i", 9); time.sleep(1); show("host alone", "i", "j", only=f"d{n}.")
        do("set", i.id, "0", wait=1); show("host off", "i", "j", only=f"d{n}.")
        t = time.time()
        while time.time() - t < 14 and "child" not in entries(f"d{n}."): time.sleep(.4)
        time.sleep(2); show("the child has started", "i", "j", only=f"d{n}.")
        if n == 1:
            do("set", i.id, "1"); show("on", "i", "j", only=f"d{n}."); do("fix", i.id, "1", "add", i.id); show("host added", "i", "j", only=f"d{n}."); do("set", i.id, "0"); show("off", "i", "j", only=f"d{n}."); do("set", i.id, "1"); show("on", "i", "j", only=f"d{n}.")
        elif n == 2:
            do("fix", i.id, "0", "add", i.id); show("host added, still off", "i", "j", only=f"d{n}."); do("set", i.id, "1"); show("on", "i", "j", only=f"d{n}.")
        else:
            do("fix", i.id, "1", "add", i.id); show("host added and on", "i", "j", only=f"d{n}.")
        i.stop(); j.stop()

    phase("4. how long between adding and switching off (ms)")
    for k, ms in enumerate((0, 50, 150, 400, 700)):
        a = App("a", f"Gap{k}", f"g{k}.app", W / "loose", "status", ""); a.make(); a.start(); until("a"); time.sleep(1.2); a.stop(); time.sleep(.5)
        shutil.move(str(a.path), f"/Applications/Gap{k}.app"); a.path = pathlib.Path(f"/Applications/Gap{k}.app"); a.start(); until("a"); time.sleep(.6)
        subprocess.run(["./prefs", "fix", a.id, "1", "add", a.id], capture_output=True); time.sleep(ms / 1000); subprocess.run(["./prefs", "set", a.id, "0"], capture_output=True)
        time.sleep(1.2); show(f"{ms} ms", "a", only=a.id); a.stop(); time.sleep(.5)

    phase("5. hidden outside /Applications, then the app moves to another folder and starts again")
    b = App("b", "Move", "m.app", W / "loose", "status", ""); b.make(); b.start(); until("b"); time.sleep(1.2); do("set", b.id, "0"); show("off", "b", only=b.id); b.stop(); time.sleep(.5)
    (W / "other").mkdir(); shutil.move(str(b.path), str(W / "other/Move.app")); b.path = W / "other/Move.app"; b.start(); time.sleep(7); show("started from the other folder", "b", only=b.id)
    b.stop(); time.sleep(.5); shutil.move(str(b.path), "/Applications/Move.app"); b.path = pathlib.Path("/Applications/Move.app"); b.start(); time.sleep(7); show("started from /Applications", "b", only=b.id)


main()

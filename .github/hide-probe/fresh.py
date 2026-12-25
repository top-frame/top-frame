"""An icon that shows while an allow-list is held is gone when the list ends. Is it its age, or the app it is filed under?"""
import re, subprocess, sys, time
sys.argv = sys.argv[:1]
from probe import App, W, bar, build, phase, say, sh
import probe


def look(name):
    probe.N += 1
    out = sh(["./look", "shots", f"{probe.N:03}-{name}"])
    return out.rsplit("from left: ", 1)[-1].split(" ")[0]


def entry(only):
    out = []
    for line in sh(["./prefs", "dump"]).splitlines():
        if "isAllowed" in line and only in line:
            m = re.search(r"location=(\{.*?\});menuItemLocations=(.*)$", line)
            ids = lambda t: re.findall(r'"_0"="?([^";{]+)"?;', t)
            out.append(f"{ids(m[1])} {'on' if 'isAllowed=1' in line else 'off'} {ids(m[2])}")
    return "; ".join(out)


def until(letter, seconds=14):
    t = time.time()
    while time.time() - t < seconds and letter not in look("wait"): time.sleep(.3)
    return time.time()


KNOWN = "x.a,x.b,x.normal"


def with_list(allowed, hold=2.0):
    p = subprocess.Popen(["./assess", f"on x 0,1,2,3,4,5,6,7,8 {KNOWN},{allowed}", f"wait {int(hold * 1000)}", "off x", "wait 300"], stdout=subprocess.PIPE, text=True)
    time.sleep(hold - .6); during = look("held"); p.wait(); time.sleep(1.8); return during, look("after")


def tell(what, want, during, after, only):
    ok = all(l in after for l in want); say(f"  {'ok  ' if ok else 'GONE'} {what}: during '{during}', after '{after}'   {entry(only)}")
    if not ok:
        time.sleep(4); say(f"         4 s later '{look('later')}'")
        _, again = with_list(ALL); say(f"         after another list '{again}'")
    return ok


ALL = ""


def main():
    global ALL
    say(sh("sw_vers")); build()
    base = [App("a", "BaseA", "x.a", "/Applications", "status", ""), App("b", "BaseB", "x.b", "/Applications", "status", "")]
    for x in base: x.make(); x.start()
    until("b"); time.sleep(32)
    say("base:", look("base"))
    n = 0
    for age in (3, 12, 34):
        phase(f"icons that are {age} s old")
        for flip in (False, True):
            n += 1
            j = App("j", f"Kid{n}", f"f{n}.child", "/Applications", "status", ""); i = App("i", f"Boss{n}", f"f{n}.host", "/Applications", "status", "", ProbeChild=f"/Applications/Kid{n}.app/Contents/MacOS/probe")
            c = App("c", f"Own{n}", f"f{n}.own", "/Applications", "status", "")
            for x in (i, j, c): x.make()
            i.start(); c.start(); until("j"); until("i"); born = until("c")
            if flip:
                time.sleep(1); sh(["./prefs", "set", i.id, "0"]); sh(["./prefs", "set", c.id, "0"]); time.sleep(1); off = look("off"); sh(["./prefs", "set", i.id, "1"]); sh(["./prefs", "set", c.id, "1"]); time.sleep(1); say(f"  switched off '{off}' and on '{look('on')}'")
            time.sleep(max(0, age - (time.time() - born)))
            ALL = f"{i.id},{j.id},{c.id}"; first = look("before")
            d, a = with_list(f"{j.id},{c.id}"); tell(f"{'was off, ' if flip else ''}before '{first}', list without the host", "ijc", d, a, f"f{n}.")
            d, a = with_list(f"{i.id},{j.id}"); tell(f"{'was off, ' if flip else ''}list without the third app", "ijc", d, a, f"f{n}.")
            for x in (i, j, c): x.stop()
            time.sleep(1)


main()

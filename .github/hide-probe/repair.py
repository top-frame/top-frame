"""Can an entry whose icon moved be put right, so that the app's own switch works again?"""
import pathlib, shutil, subprocess, sys, time
sys.argv = sys.argv[:1]
from probe import App, W, COLOURS, bar, build, phase, say, sh
import probe
import re


def order(name):
    probe.N += 1
    return sh(["./look", "shots", f"{probe.N:03}-{name}"]).rsplit("from left: ", 1)[-1].split(" ")[0]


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


def do(what, *args):
    out = sh(["./prefs", *args]); time.sleep(1.8)
    if "wrote" not in out: say("   !", what, out.splitlines()[-1])


def stale(n, letter):
    """An app that ran outside /Applications first and is in /Applications now."""
    a = App(letter, f"Stale{n}", f"s{n}.app", W / "loose", "status", ""); a.make(); a.start(); time.sleep(4); show("runs outside", letter, only=a.id); a.stop(); time.sleep(1)
    old = str(a.path / "Contents/MacOS/probe"); shutil.move(str(a.path), f"/Applications/Stale{n}.app"); a.path = pathlib.Path(f"/Applications/Stale{n}.app")
    a.start(); time.sleep(4); show("moved to /Applications", letter, only=a.id)
    do("off", "set", a.id, "0"); show("its switch off", letter, only=a.id); do("on", "set", a.id, "1")
    return a, old


def main():
    say(sh("sw_vers")); build()
    other = App("h", "Normal", "x.normal", "/Applications", "status", ""); other.make(); other.start()

    phase("1. stale path, the id is added"); a, old = stale(1, "a")
    do("add", "fix", a.id, "0", "add", a.id); show("id added and off", "a", "h", only=a.id)
    do("on", "set", a.id, "1"); show("on", "a", "h", only=a.id); do("off", "set", a.id, "0"); show("off", "a", "h", only=a.id)
    a.stop(); time.sleep(1); a.start(); time.sleep(5); show("started again while off", "a", only=a.id); do("on", "set", a.id, "1"); show("on", "a", only=a.id)
    a.stop(); time.sleep(1); a.start(); time.sleep(5); show("started again while on", "a", only=a.id); do("off", "set", a.id, "0"); show("off", "a", only=a.id); do("on", "set", a.id, "1")

    phase("2. stale path, the id and the program's path are added"); b, old = stale(2, "b"); exe = str(b.path / "Contents/MacOS/probe")
    do("add", "fix", b.id, "0", "add", b.id, exe); show("both added and off", "b", "h", only=b.id); do("on", "set", b.id, "1"); show("on", "b", only=b.id)
    b.stop(); time.sleep(1); b.start(); time.sleep(5); show("started again", "b", only=b.id); do("off", "set", b.id, "0"); show("off", "b", only=b.id); do("on", "set", b.id, "1")

    phase("3. stale path, the id replaces it; then the app runs outside again"); c, old = stale(3, "c")
    do("only", "fix", c.id, "0", "only", c.id); show("id only and off", "c", "h", only=c.id); do("on", "set", c.id, "1"); show("on", "c", only=c.id)
    c.stop(); time.sleep(1); shutil.move(str(c.path), str(W / "loose/Stale3.app")); c.path = W / "loose/Stale3.app"; c.start(); time.sleep(5); show("runs outside again", "c", only=c.id)
    do("off", "set", c.id, "0"); show("off", "c", only=c.id); do("on", "set", c.id, "1")

    phase("4. first in /Applications, then outside"); d = App("d", "First", "s4.app", "/Applications", "status", ""); d.make(); d.start(); time.sleep(4); show("in /Applications", "d", only=d.id); d.stop(); time.sleep(1)
    shutil.copytree(d.path, W / "loose/First.app"); d.path = W / "loose/First.app"; d.start(); time.sleep(5); show("a copy outside", "d", only=d.id)
    do("off", "set", d.id, "0"); show("off", "d", only=d.id); do("on", "set", d.id, "1")

    phase("5. the host's own icon is missing behind its switch")
    j = App("j", "Kid", "s5.child", "/Applications", "status", ""); i = App("i", "Boss", "s5.host", "/Applications", "status", "", ProbeChild="/Applications/Kid.app/Contents/MacOS/probe"); i.make(); j.make()
    i.start(); time.sleep(7); show("both run", "i", "j", only="s5.")
    do("fix", "fix", "s5.host", "1", "only", "s5.host"); do("new", "new", "s5.child"); show("separated", "i", "j", only="s5.")
    do("off", "set", "s5.host", "0"); show("host off", "i", "j", only="s5."); do("on", "set", "s5.host", "1")
    do("off", "set", "s5.child", "0"); show("child off", "i", "j", only="s5."); do("on", "set", "s5.child", "1")
    i.stop(); j.stop(); time.sleep(1); i.start(); time.sleep(7); show("both started again", "i", "j", only="s5.")
    do("off", "set", "s5.host", "0"); show("host off", "i", "j", only="s5."); do("on", "set", "s5.host", "1"); i.stop(); j.stop()

    phase("6. one app with three icons (e, f, g), on the bar for 50 s")
    m = App("e", "Three", "s6.app", "/Applications", "status", "", ProbeMore=f"{COLOURS['f']} {COLOURS['g']}"); m.make(); m.start(); time.sleep(5); say("  order at first:  ", order("three-start"))
    do("off", "set", m.id, "0"); say("  off:             ", order("three-off")); do("on", "set", m.id, "1"); say("  on, 9 s old:     ", order("three-on"))
    m.stop(); time.sleep(1); m.start(); time.sleep(50); say("  order after 50 s:", order("three-50"))
    for k in (1, 2, 3):
        do("off", "set", m.id, "0"); do("on", "set", m.id, "1"); say(f"  after hiding {k}x: ", order(f"three-{k}"))
    held = subprocess.Popen(["./assess", "on x 0,1,2,3,4,5,6,7,8 x.normal", "wait 2500", "off x", "wait 500"]); held.wait(); time.sleep(2); say("  after a list:    ", order("three-list"))

    phase("7. a pick is off, its app has quit; the app starts again: what does the list say in between?")
    a.stop(); time.sleep(1); say("  ", entries(a.id)); sh("sudo killall MenuBarAgent"); time.sleep(5); say("   menu bar started again:", entries("s"), "\n   order:", order("agent"))


main()

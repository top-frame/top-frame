"""Under which switch does macOS file an icon? `location` is the app of the entry, `menuItemLocations` whose icons it governs."""
import os, pathlib, plistlib, re, shutil, sys, threading, time
from probe import APPS, App, CASKS, INSTALL, W, bar, build, install, phase, say, sh
import probe


def short(place):
    return place.replace(str(W) + "/", "~w/").replace("/Contents/MacOS/", "//")


def entries():
    """[(location, allowed, [menuItemLocations])]"""
    out = []
    for line in sh(["./prefs", "dump"]).splitlines():
        if "isAllowed" not in line:
            continue
        m = re.search(r"location=(\{.*?\});menuItemLocations=(.*)$", line)
        if not m:
            out.append((line.strip()[:200], None, [])); continue
        find = lambda t: [a or b.replace("file://", "").replace("%20", " ") for a, b in re.findall(r'"_0"="?([^";{]+)"?;|relative="([^"]+)"', t)]
        out.append(((find(m[1]) or ["?"])[0], "isAllowed=1" in line, find(m[2])))
    return out


def text(e):
    return f"{short(e[0])} {'on' if e[1] else 'off'}: [{', '.join(short(x) for x in e[2])}]"


def state(title, only="r."):
    icons = {k: v for k, v in bar(re.sub(r"\W+", "-", title)[:40]).items() if k in "ij"}
    es = [text(e) for e in entries() if only in str(e)]
    say(f"  {title}: host icon {icons['i']}, child icon {icons['j']}"); [say("       ", e) for e in es]


def flip(location, on):
    """A path is matched by its end, as macOS stores it."""
    name = "/".join(location.split("/")[-4:]).replace(" ", "%20") if location.startswith("/") else location
    out = sh(["./prefs", "set", name, "1" if on else "0"])
    if "wrote" not in out:
        say("        !", out.splitlines()[-1].strip())


def each_switch(only):
    """Every entry of this pair off for a moment: which icons go?"""
    for loc, _, m in [e for e in entries() if only in str(e)]:
        flip(loc, False); time.sleep(1.5)
        icons = bar("off-" + loc.rsplit("/", 1)[-1][:30]); say(f"     off {short(loc)}: host icon {icons['i']}, child icon {icons['j']}")
        flip(loc, True); time.sleep(1.5)


def with_list(*ids):
    """An allow-list that knows everything but `ids`."""
    import subprocess
    known = [e[0] for e in entries() if not e[0].startswith("/")] + [i for a in PAIRS for i in (a[0].id, a[1].id)]
    allowed = ",".join(sorted(set(k for k in known if k not in ids)))
    held = subprocess.Popen(["./assess", f"on x 0,1,2,3,4,5,6,7,8 {allowed}", "wait 3500", "off x", "wait 500"], stdout=subprocess.PIPE, text=True)
    time.sleep(2.5); icons = bar("list-without-" + ids[0]); held.wait(); time.sleep(1.5)
    say(f"     list without {', '.join(ids)}: host icon {icons['i']}, child icon {icons['j']}")


PAIRS = []


def pair(n, inside=False, **keys):
    child = App("j", f"Child{n}", f"r{n}.child", f"/Applications/Host{n}.app/Contents/Helpers" if inside else "/Applications", "status", "")
    host = App("i", f"Host{n}", f"r{n}.host", "/Applications", "status", "", ProbeChild=str(child.path / "Contents/MacOS/probe"), **keys)
    host.make(); child.make()
    if inside:
        sh(["codesign", "-s", "-", "-f", str(host.path)])
    PAIRS.append((host, child))
    return host, child


def nochild(on):
    f = W / "log/nochild"
    f.write_text("") if on else f.unlink(missing_ok=True)


def stop(*apps):
    [a.stop() for a in apps]; time.sleep(1)


def pairs():
    phase("A. host with an icon starts the child at once"); h, c = pair(1); h.start(); time.sleep(6)
    state("both", "r1."); each_switch("r1."); with_list("r1.host"); with_list("r1.child")
    stop(h, c); nochild(True); h.start(); time.sleep(4); state("host again, alone", "r1."); each_switch("r1."); stop(h); nochild(False)
    c.start(); time.sleep(4); state("child alone", "r1."); each_switch("r1."); stop(c)

    phase("B. the child starts 6 s after the host's icon"); h, c = pair(2, ProbeDelay="6"); h.start(); time.sleep(4)
    state("host only", "r2."); time.sleep(6); state("both", "r2."); each_switch("r2."); with_list("r2.host"); with_list("r2.child"); stop(h, c)
    h.start(); time.sleep(12); state("both again", "r2."); stop(h, c)

    phase("C. the child ran by itself before"); h, c = pair(3); c.start(); time.sleep(4); state("child alone", "r3."); stop(c)
    h.start(); time.sleep(6); state("both", "r3."); each_switch("r3."); with_list("r3.host"); with_list("r3.child"); stop(h, c)
    c.start(); time.sleep(4); state("child alone again", "r3."); each_switch("r3."); stop(c)

    phase("D. a host without an icon"); h, c = pair(4, ProbeNoIcon="1"); h.start(); time.sleep(6)
    state("both", "r4."); each_switch("r4."); with_list("r4.child"); stop(h, c)

    phase("E. a helper inside the app, both with an icon"); h, c = pair(5, inside=True); h.start(); time.sleep(6)
    state("both", "r5."); each_switch("r5."); with_list("r5.host"); with_list("r5.child"); stop(h, c)


def moved():
    phase("F. an app that moves (its icon is 'host')")
    a = App("i", "Moved", "r6.moved", W / "loose", "status", ""); a.make(); a.start(); time.sleep(4); state("in one folder", "r6."); each_switch("r6."); stop(a)
    (W / "other").mkdir(exist_ok=True); shutil.move(str(a.path), str(W / "other/Moved.app")); a.path = W / "other/Moved.app"
    a.start(); time.sleep(4); state("in another folder", "r6."); each_switch("r6."); stop(a)
    shutil.copytree(a.path, "/Applications/Moved.app"); a.path = pathlib.Path("/Applications/Moved.app")
    a.start(); time.sleep(4); state("copied to /Applications", "r6."); each_switch("r6."); stop(a)
    a.path = W / "other/Moved.app"; a.start(); time.sleep(4); state("the old copy again", "r6."); each_switch("r6."); with_list("r6.moved"); stop(a)
    probe.sh("open -n -g /Applications/Moved.app"); time.sleep(4); state("the one in /Applications again", "r6."); each_switch("r6."); stop(a)
    exe = str(W / "other/Moved.app/Contents/MacOS/probe")
    import subprocess
    subprocess.Popen([exe], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL); time.sleep(4); state("the old copy, started as a program", "r6."); each_switch("r6."); stop(a)


def real(before):
    phase("G. real apps: which entries appear, and does switching those off take the icon?")
    probe.REAL = probe.N
    new = sorted(set(pathlib.Path("/Applications").glob("*.app")) - before)
    say("  installed:", ", ".join(p.stem for p in new)); say("  ", "; ".join(re.findall(r"RESULT (\S+ [^0].*)", INSTALL.read_text())) or "all installed")
    for path in new:
        try:
            info = plistlib.loads((path / "Contents/Info.plist").read_bytes())
        except Exception as e:
            say("  ", path, e); continue
        sh(["xattr", "-dr", "com.apple.quarantine", str(path)])
        old = {str(e[:1] + (e[2],)) for e in entries()}; bar(f"{path.stem}-0-before"); f0 = f"shots/{probe.N:03}-{path.stem}-0-before.png"
        sh(["open", "-g", str(path)]); time.sleep(13)
        fresh = [e for e in entries() if str(e[:1] + (e[2],)) not in old]
        procs = sorted({l.split(None, 1)[1] for l in sh(["pgrep", "-fl", str(path) + "/Contents/"]).splitlines() if len(l.split(None, 1)) > 1})
        bar(f"{path.stem}-1-start"); f1 = f"shots/{probe.N:03}-{path.stem}-1-start.png"
        for loc, _, m in fresh:
            flip(loc, False)
        time.sleep(1.5); bar(f"{path.stem}-2-off"); f2 = f"shots/{probe.N:03}-{path.stem}-2-off.png"
        for loc, _, m in fresh:
            flip(loc, True)
        time.sleep(1.5); bar(f"{path.stem}-3-on"); f3 = f"shots/{probe.N:03}-{path.stem}-3-on.png"
        alive = bool(sh(["pgrep", "-f", str(path) + "/Contents/"]))
        say(f"  {path.stem} ({info.get('CFBundleIdentifier')}) alive={alive}; icon appears: {sh(['./differ', f0, f1])}; off against before: {sh(['./differ', f0, f2])}; on again: {sh(['./differ', f1, f3])}")
        [say("       ", text(e)) for e in fresh]
        if any(e[2] != [e[0]] for e in fresh) or not fresh:
            [say("          runs:", p[:150]) for p in procs[:6]]
        sh(["pkill", "-9", "-f", str(path) + "/"]); time.sleep(1)


def main():
    say(sh("sw_vers"))
    before = set(pathlib.Path("/Applications").glob("*.app"))
    installer = threading.Thread(target=install); build(); installer.start()
    for step in (pairs, moved):
        try:
            step()
        except Exception as e:
            import traceback; say("STEP BROKE", step.__name__, traceback.format_exc()[-900:])
    before |= set(pathlib.Path("/Applications").glob("Host*.app")) | set(pathlib.Path("/Applications").glob("Child*.app")) | {pathlib.Path("/Applications/Moved.app")}
    installer.join(600)
    try:
        real(before)
    except Exception as e:
        import traceback; say("STEP BROKE real", traceback.format_exc()[-900:])
    (W / "strips").mkdir(exist_ok=True)
    for f in sorted((W / "shots").glob("*.png")):
        if probe.REAL and int(f.name[:3]) > probe.REAL:
            sh(["cp", str(f), str(W / "strips" / f"strip-{f.name}")])
    say(sh("SHOTS=strips ./sheet sheet.png; ls -la sheet.png"))
    say("BEGINPICTURES"); say(sh(["base64", "-b", "4000", "-i", "sheet.png"])); say("ENDPICTURES")


main()

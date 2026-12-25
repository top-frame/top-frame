"""What happens to an app when macOS hides its menu bar icon? Does it live on, does the icon come back, does it start?"""
import os, pathlib, plistlib, re, subprocess, sys, tempfile, threading, time

TOP = pathlib.Path(".github/hide-probe").resolve()
LOOK = pathlib.Path("scripts/hide-test/look.swift").resolve()
W = pathlib.Path(tempfile.mkdtemp(prefix="probe.", dir="/private/tmp"))
for d in ("shots", "log", "loose"):
    (W / d).mkdir()
os.chdir(W)
COLOURS = dict(a="ff0000", b="00c800", c="0050ff", d="ff00ff", e="ff9600", f="00ffff", g="ffff00", h="8c00ff", i="8c5a00", j="ff96c8")
os.environ["ICONS"] = " ".join(f"{k}={v}" for k, v in COLOURS.items())
START = time.strftime("%Y-%m-%d %H:%M:%S")


def say(*a):
    print(*a, flush=True)


def sh(cmd, timeout=120):
    try:
        r = subprocess.run(cmd, shell=isinstance(cmd, str), capture_output=True, text=True, errors="replace", timeout=timeout)
        return (r.stdout + r.stderr).strip()
    except subprocess.TimeoutExpired:
        return "TIMEOUT"


def build():
    (W / "status_app").mkdir()
    (W / "status_app/main.swift").write_text((TOP / "common.swift").read_text() + (TOP / "status.swift").read_text())
    (W / "extra.swift").write_text((TOP / "common.swift").read_text() + (TOP / "extra.swift").read_text())
    jobs = {
        "status": "swiftc -swift-version 5 -O -o status status_app/main.swift",
        "plain": "swiftc -swift-version 5 -O -parse-as-library -o plain extra.swift",
        "settings": "swiftc -swift-version 5 -O -parse-as-library -D SETTINGS -o settings extra.swift",
        "inserted": "swiftc -swift-version 5 -O -parse-as-library -D INSERTED -o inserted extra.swift",
        "look": f"swiftc -swift-version 5 -O -o look {LOOK}",
        "differ": f"swiftc -swift-version 5 -O -o differ {TOP}/differ.swift",
        "sheet": f"swiftc -swift-version 5 -O -o sheet {TOP}/sheet.swift",
        "prefs": f"clang -framework Cocoa -Wno-deprecated-declarations -o prefs {TOP}/prefs.m",
        "assess": f"clang -O1 -framework Cocoa -o assess {TOP}/assess.m",
    }
    out = {}
    threads = [threading.Thread(target=lambda n=n, c=c: out.__setitem__(n, sh(c, 400))) for n, c in jobs.items()]
    [t.start() for t in threads], [t.join() for t in threads]
    for n in jobs:
        if not (W / n).exists():
            say(f"BUILD FAILED {n}:", "\n".join(l for l in out[n].splitlines() if "error" in l)[:1500])


class App:
    def __init__(s, letter, name, id, folder, program, what, **keys):
        s.letter, s.name, s.id, s.program, s.what, s.keys = letter, name, id, program, what, keys
        s.path = pathlib.Path(folder) / f"{name}.app"

    def make(s):
        d = s.path / "Contents/MacOS"
        d.mkdir(parents=True, exist_ok=True)
        sh(["cp", str(W / s.program), str(d / "probe")])
        info = dict(
            CFBundleIdentifier=s.id, CFBundleName=s.name, CFBundleExecutable="probe", CFBundlePackageType="APPL", CFBundleVersion="1",
            CFBundleShortVersionString="1", LSUIElement=True, LSMinimumSystemVersion="14.0", IconColour=COLOURS[s.letter], ProbeLog=str(W / "log"), **s.keys)
        (s.path / "Contents/Info.plist").write_bytes(plistlib.dumps(info))
        sh(["codesign", "-s", "-", "-f", str(s.path)])

    def pid(s):
        out = sh(["pgrep", "-f", f"{s.name}.app/Contents/MacOS/"]).split()
        return out[0] if out and out[0].isdigit() else None

    def start(s):
        sh(["open", "-n", "-g", str(s.path)])

    def stop(s):
        sh(["pkill", "-9", "-f", f"{s.name}.app/Contents/MacOS/"])

    def log(s, lines=8):
        f = W / "log" / f"{s.id}.txt"
        text = f.read_text() if f.exists() else "(no log)"
        f.unlink(missing_ok=True)
        keep = [l for l in text.splitlines() if not re.match(r"^\d+\s+(probe|dyld)\s", l)]
        return "\n".join("        " + re.sub(r"\s+", " ", l)[:170] for l in keep[:lines])


APPS = [
    App("a", "Plain", "x.plain", "/Applications", "plain", "SwiftUI, only the icon"),
    App("b", "Loose", "x.loose", W / "loose", "plain", "SwiftUI, only the icon, outside /Applications"),
    App("c", "Extra", "x.settings", "/Applications", "settings", "SwiftUI, icon and a Settings scene"),
    App("d", "Inserted", "x.inserted", "/Applications", "inserted", "SwiftUI with isInserted"),
    App("e", "Both", "x.both", "/Applications", "status", "AppKit, removable and quits when removed", ProbeBehaviour="6"),
    App("f", "Quits", "x.quits", "/Applications", "status", "AppKit, quits when removed", ProbeBehaviour="4"),
    App("g", "Removable", "x.removable", "/Applications", "status", "AppKit, removable", ProbeBehaviour="2"),
    App("h", "Normal", "x.normal", "/Applications", "status", "AppKit, as most apps"),
]
CHILD = App("j", "Child", "x.child", "/Applications", "status", "AppKit, started by Host")
HOST = App("i", "Host", "x.host", "/Applications", "status", "AppKit, starts Child", ProbeChild="/Applications/Child.app/Contents/MacOS/probe")
N = 0


def bar(name):
    """Which coloured icons show, by letter."""
    global N
    N += 1
    out = sh(["./look", "shots", f"{N:03}-{name}"])
    tail = out.split(": ", 1)[-1]
    return {l: s == "+" for l, s in re.findall(r"(?:^| )([a-j])([+-])", tail)}


def switch(id, on):
    out = sh(["./prefs", "set", id, "1" if on else "0"])
    odd = [l for l in out.splitlines() if "not in the list" in l or "REFUSED" in l or "nothing" in l]
    if odd:
        say("        switch:", "; ".join(x.strip() for x in odd))


def cpu(pid):
    m = re.match(r"(?:(\d+):)?(\d+):([\d.]+)", sh(["ps", "-o", "cputime=", "-p", str(pid)]))
    return (int(m[1] or 0) * 3600 + int(m[2]) * 60 + float(m[3])) if m else None


def watch(app, pid, seconds):
    """How long the process lived, if it ended within that time, else None."""
    t = time.time()
    while time.time() - t < seconds:
        if app.pid() != pid:
            return round(time.time() - t, 1)
        time.sleep(0.1)
    return None


def alive_text(ended):
    return "LIVES" if ended is None else f"ENDED after {ended} s"


def phase(title):
    say(f"\n== {title}")


def one_by_one():
    phase("1. its switch goes off while it runs, and on again")
    for app in APPS:
        pid = app.pid()
        if not pid:
            say(f"  {app.letter} {app.what}: does not run"); continue
        app.log()
        before = cpu(pid)
        switch(app.id, False)
        ended = watch(app, pid, 4)
        after = cpu(pid) if ended is None else None
        now = bar(f"{app.letter}-off")
        gone = [l for l, s in now.items() if not s and l not in "ij"]
        switch(app.id, True); time.sleep(2)
        back = bar(f"{app.letter}-on")
        say(f"  {app.letter} {app.what}: {alive_text(ended)}, icons gone: {''.join(gone) or 'none'}, back after: {back.get(app.letter)}"
            + (f", CPU {after - before:.2f} s in 4 s" if None not in (before, after) else ""))
        say(app.log(16 if ended is not None else 6))
        if app.program == "inserted":
            say("        its own setting:", sh(["defaults", "read", app.id, "showInMenuBar"]) or "(untouched)")
        if app.pid() is None:
            app.start(); time.sleep(3)
            say(f"        started again with the switch on: runs={app.pid() is not None} icon={bar(app.letter + '-again').get(app.letter)}")


def start_while_off():
    phase("2. it starts while its switch is off")
    for app in APPS:
        app.stop(); time.sleep(0.5); app.log(); switch(app.id, False); time.sleep(0.5)
        app.start()
        t = time.time(); pid = None
        while time.time() - t < 4 and not (pid := app.pid()):
            time.sleep(0.1)
        ended = watch(app, pid, 6) if pid else 0
        now = bar(f"{app.letter}-started-off")
        switch(app.id, True); time.sleep(2)
        say(f"  {app.letter} {app.what}: {alive_text(ended)}, icon while off: {now.get(app.letter)}, after on: {bar(app.letter + '-then-on').get(app.letter)}")
        say(app.log(5))
        if app.pid() is None:
            app.start(); time.sleep(2)


def allow_list():
    phase("3. the allow-list of 5.0.3 (only x.normal may stay)")
    pids = {a.letter: a.pid() for a in APPS}; [a.log() for a in APPS]
    before = {a.letter: cpu(pids[a.letter]) for a in APPS if pids[a.letter]}
    held = subprocess.Popen(["./assess", "on x 0,1,2,3,4,5,6,7,8 x.normal", "wait 9000", "off x", "wait 1000"], stdout=subprocess.PIPE, text=True)
    time.sleep(6); now = bar("list-held")
    ended = {a.letter: a.pid() != pids[a.letter] for a in APPS}
    used = {a.letter: round(cpu(pids[a.letter]) - before[a.letter], 2) for a in APPS if not ended[a.letter] and pids[a.letter]}
    held.wait(); time.sleep(3); back = bar("list-gone")
    say("  icons while held:", now, "\n  icons after:     ", back, "\n  ended:           ", ended, "\n  CPU in 6 s:      ", used)
    for a in APPS:
        if ended[a.letter]:
            say(f"  {a.letter} {a.what}"); say(a.log(12)); a.start()
    say("  its own setting of d:", sh(["defaults", "read", "x.inserted", "showInMenuBar"]) or "(untouched)")
    time.sleep(2)
    phase("3b. they start while the allow-list is held")
    some = [a for a in APPS if a.letter in "abcde"]
    for a in some:
        a.stop(); a.log()
    held = subprocess.Popen(["./assess", "on x 0,1,2,3,4,5,6,7,8 x.normal", "wait 14000", "off x", "wait 1000"], stdout=subprocess.PIPE, text=True)
    time.sleep(1); [a.start() for a in some]; time.sleep(3)
    pids = {a.letter: a.pid() for a in some}; time.sleep(6)
    say("  started:", pids, "\n  after 6 s:", {a.letter: a.pid() == pids[a.letter] and a.pid() is not None for a in some}, "\n  icons:", bar("list-held-start"))
    held.wait(); time.sleep(3); say("  icons after:", bar("list-gone-start"))
    for a in some:
        if a.pid() is None:
            say(f"  {a.letter} {a.what}"); say(a.log(6)); a.start()
    time.sleep(2)


def together():
    phase("4. the allow-list first, then the switch: does that keep it alive?")
    some = [a for a in APPS if a.letter in "ace"]; [a.log() for a in some]
    pids = {a.letter: a.pid() for a in some}
    held = subprocess.Popen(["./assess", "on x 0,1,2,3,4,5,6,7,8 x.normal", "wait 9000", "off x", "wait 1000"], stdout=subprocess.PIPE, text=True)
    time.sleep(2); [switch(a.id, False) for a in some]; time.sleep(4)
    say("  alive with both:", {a.letter: a.pid() == pids[a.letter] for a in some})
    held.wait(); time.sleep(3)
    say("  alive after the list is gone:", {a.letter: a.pid() == pids[a.letter] for a in some}, "icons:", bar("both-then-switch"))
    [switch(a.id, True) for a in some]; time.sleep(2)
    say("  switches on again:", {a.letter: a.pid() == pids[a.letter] for a in some}, "icons:", bar("both-over"))
    for a in some:
        if a.pid() is None: a.start()
    time.sleep(3)
    phase("4b. off for a tenth of a second")
    for a in some:
        pid = a.pid(); switch(a.id, False); time.sleep(0.1); switch(a.id, True)
        say(f"  {a.letter} {a.what}: {alive_text(watch(a, pid, 3))}")


def shared():
    phase("5. one app starts another: whose switch takes which icon?")
    [a.stop() for a in APPS]; time.sleep(1)
    HOST.start(); time.sleep(5)
    say("  running: host", HOST.pid(), "child", CHILD.pid()); say(sh(["./prefs", "find", "x.host", "x.child"]))
    say("  both on:       ", {k: v for k, v in bar("host-child").items() if k in "ij"})
    for who, app in (("host", HOST), ("child", CHILD)):
        switch(app.id, False); time.sleep(2)
        say(f"  {who} off:", {k: v for k, v in bar(f"{who}-off").items() if k in "ij"}, "host alive", HOST.pid() is not None, "child alive", CHILD.pid() is not None)
        switch(app.id, True); time.sleep(2)
    HOST.stop(); CHILD.stop(); time.sleep(1); CHILD.start(); time.sleep(4)
    say("  now the child is started by itself, the host does not run"); say(sh(["./prefs", "find", "x.host", "x.child"]))
    switch("x.host", False); time.sleep(2); say("  host off: ", {k: v for k, v in bar("host-off-child-alone").items() if k in "ij"}); switch("x.host", True); time.sleep(1)
    switch("x.child", False); time.sleep(2); say("  child off:", {k: v for k, v in bar("child-off-alone").items() if k in "ij"}); switch("x.child", True)
    HOST.stop(); CHILD.stop()


CASKS = sys.argv[1:]
INSTALL = W / "install.txt"


def install():
    env = dict(os.environ, HOMEBREW_NO_AUTO_UPDATE="1", HOMEBREW_NO_INSTALL_CLEANUP="1", HOMEBREW_NO_ENV_HINTS="1", HOMEBREW_NO_ASK="1")
    with open(INSTALL, "w") as f:
        for c in CASKS:
            if c.count("/") == 2:
                subprocess.run(["brew", "tap", c.rsplit("/", 1)[0]], stdout=f, stderr=f, env=env, stdin=subprocess.DEVNULL)
            try:
                r = subprocess.run(["brew", "install", "--cask", c], stdout=f, stderr=f, env=env, stdin=subprocess.DEVNULL, timeout=240).returncode
            except Exception as e:
                r = e
            f.write(f"\nRESULT {c} {r}\n"); f.flush()


REAL = 0


def real_apps(before):
    global REAL
    REAL = N
    phase("6. real apps")
    new = sorted(set(pathlib.Path("/Applications").glob("*.app")) - before)
    say("  installed:", ", ".join(p.stem for p in new)); say("  ", "; ".join(re.findall(r"RESULT (\S+ [^0].*)", INSTALL.read_text())) or "all installed")
    for path in new:
        try:
            info = plistlib.loads((path / "Contents/Info.plist").read_bytes())
        except Exception as e:
            say("  ", path, e); continue
        id, program = info.get("CFBundleIdentifier"), info.get("CFBundleExecutable")
        sh(["xattr", "-dr", "com.apple.quarantine", str(path)])
        exe = path / "Contents/MacOS" / str(program)
        symbols = sorted(set(re.findall(r"_\$s7SwiftUI12MenuBarExtraV\S*", sh(["nm", "-u", str(exe)]))))
        deep = [l for l in sh(f"grep -rlaE 'SwiftUI12MenuBarExtraV' '{path}/Contents' 2>/dev/null | head -4").splitlines()]
        pat = str(path) + "/Contents/MacOS/" + str(program)
        pid = lambda: (sh(["pgrep", "-f", "^" + re.escape(pat)]).split() or [None])[0]
        sh(["open", "-g", str(path)]); time.sleep(7)
        p = pid()
        entry = [l for l in sh(["./prefs", "find", id]).splitlines() if "isAllowed" in l]
        a = f"{path.stem}-1-start"; bar(a); fa = f"shots/{N:03}-{a}.png"
        sh(["./prefs", "set", id, "0"]); t = time.time(); ended = None
        while time.time() - t < 4:
            if pid() != p:
                ended = round(time.time() - t, 1); break
            time.sleep(0.1)
        time.sleep(0.5); b = f"{path.stem}-2-off"; bar(b); fb = f"shots/{N:03}-{b}.png"
        sh(["./prefs", "set", id, "1"]); time.sleep(2); c = f"{path.stem}-3-on"; bar(c); fc = f"shots/{N:03}-{c}.png"
        say(f"  {path.stem} ({id}): started={p is not None} listed={len(entry)} {alive_text(ended) if p else ''}; off: {sh(['./differ', fa, fb])}; on again: {sh(['./differ', fa, fc])}")
        say("       SwiftUI icon:", ", ".join(s.replace("_$s7SwiftUI12MenuBarExtraV", "…") for s in symbols)[:400] or "not in the program", "| in:", ", ".join(d.replace(str(path) + "/Contents/", "") for d in deep)[:200] or "-")
        for l in entry[:2]:
            say("       ", l.strip()[:330])
        sh(["pkill", "-9", "-f", str(path) + "/"]); time.sleep(0.7)


def main():
    say(sh("sw_vers; which brew"))
    before = set(pathlib.Path("/Applications").glob("*.app"))
    installer = threading.Thread(target=install)
    build()
    ours = APPS + [HOST, CHILD]
    [a.make() for a in ours]; before |= {a.path for a in ours}
    installer.start()
    say("SwiftUI symbols by variant:")
    for v in ("plain", "settings", "inserted"):
        say("  ", v, sorted(set(re.findall(r"_\$s7SwiftUI12MenuBarExtraV\S*", sh(["nm", "-u", v])))))
    [a.start() for a in APPS]; time.sleep(8)
    say("start:", bar("start"), "running:", {a.letter: a.pid() is not None for a in APPS})
    say(sh(["./prefs", "find", "x.plain", "x.loose", "x.both"]))
    for step in (one_by_one, start_while_off, allow_list, together, shared):
        try:
            step()
        except Exception as e:
            say("STEP BROKE", step.__name__, repr(e))
    installer.join(420)
    try:
        real_apps(before)
    except Exception as e:
        say("STEP BROKE real_apps", repr(e))
    phase("7. what macOS says about it")
    say(sh(f"sudo log show --start '{START}' --info --debug --style compact --predicate 'processImagePath CONTAINS \"/Contents/MacOS/probe\" AND (eventMessage CONTAINS[c] \"terminat\" OR eventMessage CONTAINS[c] \"removal\" OR eventMessage CONTAINS[c] \"blocked\")' 2>/dev/null | cut -c1-260 | sort -k5 | uniq -c -f4 | head -40", 180))
    (W / "strips").mkdir()
    for f in sorted((W / "shots").glob("*.png")):
        if REAL and int(f.name[:3]) > REAL or re.search(r"-(start|list-held|both-then-switch|host-child|host-off)\.png$", f.name):
            sh(["cp", str(f), str(W / "strips" / f"strip-{f.name}")])
    say(sh("SHOTS=strips ./sheet sheet.png; ls -la sheet.png"))
    say("BEGINPICTURES"); say(sh(["base64", "-b", "4000", "-i", "sheet.png"])); say("ENDPICTURES")


if __name__ == "__main__":
    main()

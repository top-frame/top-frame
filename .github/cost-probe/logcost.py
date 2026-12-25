"""What three ways of reading macOS's log cost, next to not reading it, while another program logs 400 lines a second."""
import subprocess, time

START, END = "Create client element for Live Activity: ", "Releasing kept-alive live activity: "
P = f'process == "MenuBarAgent" AND category == "liveActivities" AND (eventMessage BEGINSWITH "{START}" OR eventMessage BEGINSWITH "{END}")'


def out(*a):
    return subprocess.run(a, capture_output=True, text=True).stdout


def seconds(pid):
    total = 0.0
    for p in out("ps", "-o", "cputime=", "-p", str(pid)).strip().split(":"):
        total = total * 60 + float(p or 0)
    return total


def daemons():
    return {n: sum(seconds(p) for p in out("pgrep", "-x", n).split()) for n in ("logd", "diagnosticd", "MenuBarAgent", "noise")}


noise = subprocess.Popen(["./noise"]); time.sleep(3)
agent = out("pgrep", "-x", "ControlCenter").split()
ways = {"none": None, "predicate": [], "process name": ["--process", "ControlCenter"], "process id": ["--process", agent[0]] if agent else None}
for name, more in ways.items():
    p = None
    if name != "none" and more is not None:
        p = subprocess.Popen(["/usr/bin/log", "stream", "--style", "ndjson", *more, "--predicate", P], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        time.sleep(4)
    a, mine, t = daemons(), seconds(p.pid) if p else 0, time.time()
    time.sleep(40)
    b, mine2, took = daemons(), seconds(p.pid) if p else 0, time.time() - t
    rss = out("ps", "-o", "rss=", "-p", str(p.pid)).strip() if p else "0"
    print(f"LOG {name}: " + ", ".join(f"{k} {(b[k] - a[k]) / took * 100:.2f}%" for k in a), f"log {(mine2 - mine) / took * 100:.2f}%, {int(rss or 0) // 1024} MB", flush=True)
    if p:
        p.terminate(); print("   said:", (p.stdout.read() or "")[:200].replace("\n", " | "))
noise.terminate()

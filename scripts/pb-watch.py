#!/usr/bin/env python3
"""Power bank session logger: record the whole run, then summarise how it did.

Samples the running Top Frame every --interval seconds into a JSONL file. It stops as soon as a
power bank session has started and finished (or when --hours elapse), then prints a summary:
how long it ran, how the battery moved, the peak CPU temperature, memory, and Low Power Mode.

Usage:
    pb-watch.py [--interval 30] [--hours 8] [--out FILE]
"""
import argparse, json, os, re, socket, subprocess, tempfile, time, datetime

SOCK = os.path.join(tempfile.gettempdir(), "topframe.sock")

def app_root():
    """The Top Frame bundle, found the way install.sh picks its copy: /Applications first, then ~/Applications."""
    for d in ("/Applications", os.path.expanduser("~/Applications")):
        for name in ("Top Frame.app", "Barwatch.app"):
            if os.path.isdir(os.path.join(d, name)):
                return os.path.join(d, name)
    return "/Applications/Top Frame.app"


APP_BIN = os.path.join(app_root(), "Contents/MacOS/barwatch")


def rpc(cmd, args=None, timeout=15):
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(timeout)
    s.connect(SOCK)
    s.sendall(json.dumps({"cmd": cmd, "args": args or {}}).encode() + b"\n")
    buf = b""
    while True:
        chunk = s.recv(65536)
        if not chunk:
            break
        buf += chunk
    s.close()
    return json.loads(buf)


def sh(cmd):
    try:
        return subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=10).stdout.strip()
    except Exception:  # noqa: BLE001
        return ""


def mobj(cmd):
    """Return the mtime-object dict from a socket call, or None."""
    try:
        return (rpc(cmd).get("ok"))
    except Exception:  # noqa: BLE001
        return None


def pmset_key(key):
    m = re.search(rf"^\s*{re.escape(key)}\s+(\S+)", sh("pmset -g"), re.M)
    return m.group(1) if m else None


def footprint_mb():
    pid = sh(f"ps -o pid= -p $(pgrep -f '{APP_BIN}' | head -1)").split()
    if not pid:
        return None
    out = sh(f"footprint -p {pid[0]}")
    m = re.search(r"phys_footprint:\s+([\d.]+)\s+(\w+)", out)
    if not m:
        return None
    v, u = float(m.group(1)), m.group(2).upper()
    return round({"GB": v * 1024, "MB": v, "KB": v / 1024, "B": v / 1048576}.get(u, v), 1)


def sample_light():
    """Cheap probe used while waiting: just whether the mode is on."""
    try:
        return {"t": datetime.datetime.now().isoformat(timespec="seconds"),
                "powerbank": bool((rpc("dash").get("ok") or {}).get("powerbank"))}
    except Exception:  # noqa: BLE001
        # Unknown, not "off": a single timeout must not end a running session (Astra F34).
        return {"t": datetime.datetime.now().isoformat(timespec="seconds"), "powerbank": None}


def sample():
    dash = (mobj("dash") or {})
    snap = dash.get("snap") or {}
    batt = snap.get("battery") or {}
    temps = snap.get("temps") or []
    cpu = snap.get("cpu_temp")
    for t in temps:
        if re.search(r"PMU|CPU|tdie", t.get("label", ""), re.I) and t.get("c") is not None:
            cpu = t["c"] if cpu is None else max(cpu, t["c"])
    bat_t = next((t.get("c") for t in temps if "battery" in t.get("label", "").lower()), None)
    return {
        "t": datetime.datetime.now().isoformat(timespec="seconds"),
        "powerbank": bool(dash.get("powerbank")),
        "awake": bool(dash.get("awake")),
        "percent": batt.get("percent"),
        "charging": batt.get("charging"),
        "on_ac": batt.get("on_ac"),
        "watts": round(batt["watts"], 2) if batt.get("watts") is not None else None,
        "minutes": batt.get("minutes"),
        "cpu_temp": cpu,
        "battery_temp": bat_t,
        "lpm": pmset_key("lowpowermode"),
        "sleepdisabled": pmset_key("SleepDisabled") or "0",
        "caffeinate": len([x for x in sh("pgrep -f 'caffeinate -'").split() if x.isdigit()]),
        "footprint_mb": footprint_mb(),
    }


def summarize(rows, log_lines, interval):
    on = [r for r in rows if r["powerbank"]]
    if not on:
        print("No power bank session was seen in this window.")
        return
    start, end = on[0], on[-1]
    try:
        ta = datetime.datetime.fromisoformat(start["t"])
        tb = datetime.datetime.fromisoformat(end["t"])
        hrs = (tb - ta).total_seconds() / 3600.0 + interval / 3600.0
    except Exception:  # noqa: BLE001
        hrs = None
    temps = [r["cpu_temp"] for r in on if r["cpu_temp"] is not None]
    fps = [r["footprint_mb"] for r in on if r["footprint_mb"] is not None]
    print("\nPower bank session summary")
    print(f"  ran            {start['t']}  ->  {end['t']}   (~{hrs:.2f} h)" if hrs else f"  ran {start['t']} -> {end['t']}")
    print(f"  samples        {len(on)} while the mode was on")
    print(f"  battery        {start['percent']}% -> {end['percent']}%   ({start['watts']} W at start)")
    if hrs and hrs > 0 and start["percent"] is not None and end["percent"] is not None:
        print(f"  drain          {(start['percent'] - end['percent']) / hrs:+.1f} % per hour")
    if temps:
        print(f"  CPU temp       min {min(temps):.1f}  avg {sum(temps)/len(temps):.1f}  max {max(temps):.1f} °C")
    if fps:
        print(f"  memory         avg {sum(fps)/len(fps):.0f} MB  max {max(fps):.0f} MB")
    lpm = [r["lpm"] for r in on]
    print(f"  Low Power Mode {on[0]['lpm']} -> on {lpm.count('1')}/{len(lpm)} samples")
    print(f"  sleep disabled {on[0]['sleepdisabled']}  caffeinate {on[-1]['caffeinate']}")
    if log_lines:
        print("  event log:")
        for x in log_lines:
            print(f"    {x}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--interval", type=int, default=30)
    ap.add_argument("--hours", type=float, default=8.0)
    ap.add_argument("--out", default=None)
    a = ap.parse_args()

    outdir = os.environ.get("PB_DOCTOR_DIR") or os.path.join(tempfile.gettempdir(), "topframe-doctor")
    os.makedirs(outdir, exist_ok=True)
    out = a.out or os.path.join(outdir, f"session-{datetime.datetime.now():%Y%m%d-%H%M%S}.jsonl")
    f = open(out, "a", buffering=1)

    seen_on = False
    rows = []
    base_log = (mobj("lid_status") or {}).get("log") or []
    deadline = time.time() + a.hours * 3600
    print(f"Watching for a power bank session (every {a.interval}s, up to {a.hours}h). log: {out}")
    checks = 0
    while time.time() < deadline:
        probe = sample_light()
        checks += 1
        if probe["powerbank"] is None:
            if checks % 20 == 0:
                print(f"{probe['t']}  probe failed, retrying… {checks} checks", flush=True)
            time.sleep(a.interval)
            continue
        if probe["powerbank"]:
            if not seen_on:
                seen_on = True
                print(f"{probe['t']}  power bank started", flush=True)
            s = sample()          # full sample while the mode runs
            rows.append(s)
            f.write(json.dumps(s) + "\n")
            print(f"{s['t']}  on  {s['percent']}%  {s['cpu_temp']} °C  LPM={s['lpm']}  mem={s['footprint_mb']} MB", flush=True)
        elif seen_on:
            s = sample()          # capture the state just after it stopped
            rows.append(s)
            f.write(json.dumps(s) + "\n")
            print(f"{s['t']}  power bank stopped  {s['percent']}%  LPM={s['lpm']}", flush=True)
            time.sleep(5)
            end_log = (mobj("lid_status") or {}).get("log") or []
            new = [x for x in end_log if x not in base_log]
            summarize(rows, new, a.interval)
            print(f"\n  full log: {out}")
            return
        else:
            if checks % 20 == 0:
                print(f"{probe['t']}  waiting… {checks} checks, mode still off", flush=True)
        time.sleep(a.interval)

    print(f"{a.hours}h elapsed with no completed power bank session. log: {out}")


if __name__ == "__main__":
    main()

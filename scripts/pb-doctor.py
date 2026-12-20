#!/usr/bin/env python3
"""Power bank doctor: snapshot everything that says how well the mode is doing.

Usage:
    pb-doctor.py [--label before|after|NAME] [--out FILE]

Prints a readable report and writes the same data as JSON so two runs can be compared.
Talks to the running Top Frame over its Unix socket; read-only, changes nothing.
"""
import argparse, json, os, socket, subprocess, sys, tempfile, time, datetime, re

SOCK = os.path.join(tempfile.gettempdir(), "topframe.sock")
SETTINGS = os.path.expanduser(
    "~/Library/Application Support/io.github.ollama123.barwatch/settings.json"
)
HELPER = "/Library/PrivilegedHelperTools/io.github.ollama123.barwatch.power.sh"


def app_root():
    """The Top Frame bundle, found the way install.sh picks its copy: /Applications first, then ~/Applications."""
    for d in ("/Applications", os.path.expanduser("~/Applications")):
        for name in ("Top Frame.app", "Barwatch.app"):
            if os.path.isdir(os.path.join(d, name)):
                return os.path.join(d, name)
    return "/Applications/Top Frame.app"


APP_BIN = os.path.join(app_root(), "Contents/MacOS/barwatch")
PLIST = os.path.join(app_root(), "Contents/Info.plist")


def rpc(cmd, args=None, timeout=20):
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
        return subprocess.run(
            cmd, shell=True, capture_output=True, text=True, timeout=15
        ).stdout.strip()
    except Exception as e:  # noqa: BLE001
        return f"<error: {e}>"


def pmset_key(key):
    out = sh("pmset -g")
    m = re.search(rf"^\s*{re.escape(key)}\s+(\S+)", out, re.M)
    return m.group(1) if m else None


def footprint_mb(pid):
    out = sh(f"footprint -p {pid}")
    m = re.search(r"phys_footprint:\s+(\d+)\s+(\w+)", out)
    if not m:
        return None
    val = int(m.group(1))
    unit = m.group(2).upper()
    if unit.startswith("GB"):
        return round(val * 1024, 1)
    if unit.startswith("MB"):
        return round(val, 1)
    if unit.startswith("KB"):
        return round(val / 1024, 2)
    if unit.startswith("B"):
        return round(val / 1048576, 2)
    return None


def cpu_pct(pid):
    # %CPU from ps is an average since launch; good enough as a coarse figure.
    out = sh(f"ps -o %cpu= -p {pid}")
    try:
        return float(out)
    except ValueError:
        return None


def compare(path_a, path_b):
    with open(path_a) as fa, open(path_b) as fb:
        A, B = json.load(fa), json.load(fb)

    def get(d, *keys):
        for k in keys:
            if d is None:
                return None
            d = d.get(k)
        return d

    rows = []

    def add(name, av, bv, good=None, unit=""):
        rows.append((name, av, bv, good, unit))

    add("app version", A.get("version"), B.get("version"))
    add("powerbank on", get(A, "mode", "powerbank"), get(B, "mode", "powerbank"))
    add("battery %", get(A, "battery", "percent"), get(B, "battery", "percent"))
    add("battery cycles", get(A, "battery", "cycles"), get(B, "battery", "cycles"))
    add("battery health", get(A, "battery", "health"), get(B, "battery", "health"))
    add("CPU temp °C", A.get("cpu_temp_c"), B.get("cpu_temp_c"))
    add("battery temp °C", A.get("battery_temp_c"), B.get("battery_temp_c"))
    add("Low Power Mode", get(A, "power", "lowpowermode"), get(B, "power", "lowpowermode"))
    add("SleepDisabled", get(A, "power", "sleepdisabled"), get(B, "power", "sleepdisabled"))
    add("caffeinate procs", len(get(A, "power", "caffeinate_pids") or []),
        len(get(B, "power", "caffeinate_pids") or []))
    add("memory MB", get(A, "process", "footprint_mb"), get(B, "process", "footprint_mb"))
    add("app cpu %", get(A, "process", "cpu_pct"), get(B, "process", "cpu_pct"))
    add("webkit children", get(A, "process", "webkit_children"),
        get(B, "process", "webkit_children"))

    print(f"Power bank doctor — compare")
    print(f"  A: {A.get('label')} @ {A.get('when')}")
    print(f"  B: {B.get('label')} @ {B.get('when')}")
    print()
    print(f"  {'metric':<20} {'before':>14} {'after':>14}")
    print(f"  {'-'*20} {'-'*14} {'-'*14}")
    for name, av, bv, _good, _u in rows:
        print(f"  {name:<20} {str(av):>14} {str(bv):>14}")

    # Battery drain rate if both snapshots carry it
    a_pct, b_pct = get(A, "battery", "percent"), get(B, "battery", "percent")
    try:
        ta = datetime.datetime.fromisoformat(A["when"])
        tb = datetime.datetime.fromisoformat(B["when"])
        hrs = (tb - ta).total_seconds() / 3600.0
        if hrs > 0 and a_pct is not None and b_pct is not None:
            drain = (a_pct - b_pct) / hrs
            print(f"\n  over {hrs:.2f} h the battery moved {a_pct}% -> {b_pct}%  ({drain:+.1f} %/h)")
    except Exception:  # noqa: BLE001
        pass

    # Any lid-log lines added between the two runs
    la = (get(A, "mode", "lid") or {}).get("log") or []
    lb = (get(B, "mode", "lid") or {}).get("log") or []
    new = [x for x in lb if x not in la]
    if new:
        print("\n  new lid/powerbank log lines:")
        for x in new:
            print(f"    {x}")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--label", default="now")
    ap.add_argument("--out", default=None)
    ap.add_argument("--compare", nargs=2, metavar=("A", "B"),
                    help="Diff two saved snapshots and exit")
    a = ap.parse_args()

    if a.compare:
        return compare(a.compare[0], a.compare[1])

    now = datetime.datetime.now()
    rep = {"label": a.label, "when": now.isoformat(timespec="seconds")}

    # ---- app state over RPC
    try:
        dash = rpc("dash").get("ok") or {}
    except Exception as e:  # noqa: BLE001
        dash = {}
        rep["rpc_error"] = str(e)
    try:
        lid = rpc("lid_status").get("ok")
    except Exception:  # noqa: BLE001
        lid = None
    try:
        settings = rpc("settings_get").get("ok") or {}
    except Exception:  # noqa: BLE001
        settings = {}

    snap = dash.get("snap") or {}
    batt = snap.get("battery") or {}
    cyc = snap.get("cycles") or {}
    temps = snap.get("temps") or []

    rep["version"] = dash.get("version")
    rep["mode"] = {
        "powerbank": bool(dash.get("powerbank")),
        "awake": bool(dash.get("awake")),
        "awake_left_s": dash.get("awake_left"),
        "awake_why": dash.get("awake_why"),
        "paused": bool(dash.get("paused")),
        "timer_s": (dash.get("timer") or [None])[0] if dash.get("timer") else None,
        "lid": lid,
    }
    rep["powerbank_settings"] = settings.get("powerbank")
    rep["awake_settings"] = {
        k: (settings.get("awake") or {}).get(k)
        for k in ("display", "lid", "low_battery", "max_temp_c", "on_power")
    }
    rep["battery"] = {
        k: batt.get(k)
        for k in ("percent", "charging", "plugged", "on_ac", "full", "minutes",
                  "watts", "adapter_watts", "cycles", "health", "temp_c")
    }
    rep["cycles"] = {
        k: cyc.get(k)
        for k in ("actual_cycles", "design_cycles", "used_pct", "saved_cycles",
                  "per_30d", "today_saved", "tracked_days", "since")
    }

    # CPU temperature: the snapshot carries it when a dashboard or the CPU-temperature module is
    # open; otherwise read the sensor list the app already gathered.
    cpu_temp = snap.get("cpu_temp")
    for t in temps:
        if re.search(r"PMU|CPU|tdie", t.get("label", ""), re.I) and t.get("c") is not None:
            cpu_temp = t["c"] if cpu_temp is None else max(cpu_temp, t["c"])
    bat_temp = next((t.get("c") for t in temps if "battery" in t.get("label", "").lower()), None)
    rep["cpu_temp_c"] = cpu_temp
    rep["battery_temp_c"] = bat_temp
    rep["temps"] = [{"label": t.get("label"), "c": t.get("c")} for t in temps]

    # ---- macOS power state
    rep["power"] = {
        "lowpowermode": pmset_key("lowpowermode"),
        "sleepdisabled": pmset_key("SleepDisabled") or "0",
        "disablesleep": pmset_key("disablesleep"),
        "caffeinate_pids": [int(x) for x in sh("pgrep -f 'caffeinate -'").split() if x.isdigit()],
    }
    rep["power"]["on_battery"] = sh("pmset -g batt | head -1")

    # ---- process
    pids = [int(x) for x in sh(f'pgrep -f "{APP_BIN}"').split() if x.isdigit()]
    main_pid = pids[0] if pids else None
    rep["process"] = {
        "pids": pids,
        "footprint_mb": footprint_mb(main_pid) if main_pid else None,
        "cpu_pct": cpu_pct(main_pid) if main_pid else None,
        "webkit_children": len([x for x in sh("pgrep -f 'Top Frame.app'").split() if x.isdigit()]) - len(pids),
        "uptime": sh(f"ps -o etime= -p {main_pid}").strip() if main_pid else None,
    }

    # ---- install
    helper = open(HELPER).read() if os.path.exists(HELPER) else ""
    helper_lines = helper.splitlines()
    rep["install"] = {
        "app_version": sh(f"plutil -extract CFBundleShortVersionString raw -o - '{PLIST}'"),
        "archs": sh(f"lipo -archs '{APP_BIN}'"),
        "helper_present": os.path.exists(HELPER),
        "helper_lowpowermode": "lowpowermode" in helper,
        "helper_comment": helper_lines[1] if len(helper_lines) > 1 else "",
    }

    # ---- compare against the previous snapshot of the same label, if kept
    outdir = os.environ.get("PB_DOCTOR_DIR") or os.path.join(tempfile.gettempdir(), "topframe-doctor")
    os.makedirs(outdir, exist_ok=True)
    out = a.out or os.path.join(
        outdir, f"{a.label}-{now.strftime('%Y%m%d-%H%M%S')}.json"
    )
    with open(out, "w") as f:
        json.dump(rep, f, indent=2, sort_keys=True)

    # ---- readable report
    print(f"Power bank doctor — {a.label} — {rep['when']}")
    print(f"  app          {rep['install']['app_version']}  ({rep['install']['archs']})")
    m = rep["mode"]
    print(f"  mode         powerbank={m['powerbank']} awake={m['awake']} paused={m['paused']} lid={m['lid']['action'] if m['lid'] else '?'} armed={m['lid']['armed'] if m['lid'] else '?'}")
    b = rep["battery"]
    print(f"  battery      {b['percent']}%  {b['watts']} W  {b['minutes']} min  cycles={b['cycles']} health={b['health']}")
    print(f"  temps        CPU {rep['cpu_temp_c']} °C  battery {rep['battery_temp_c']} °C")
    p = rep["power"]
    print(f"  power        LPM={p['lowpowermode']} SleepDisabled={p['sleepdisabled']} caffeinate={len(p['caffeinate_pids'])}  ({p['on_battery']})")
    pr = rep["process"]
    print(f"  process      footprint={pr['footprint_mb']} MB  cpu={pr['cpu_pct']}%  webkit_children={pr['webkit_children']}  up={pr['uptime']}")
    pb = rep["powerbank_settings"] or {}
    print(f"  pb settings  floor={pb.get('min_battery')}%  max_temp={pb.get('max_temp_c')}°C  screen_off={pb.get('screen_off')} slow={pb.get('slow_updates')} lpm={pb.get('low_power')} notify={pb.get('notify')}")
    c = rep["cycles"] or {}
    print(f"  cycles       {c.get('actual_cycles')} used · {c.get('saved_cycles')} saved on AC · since {c.get('since')}")
    print(f"  -> {out}")


if __name__ == "__main__":
    main()

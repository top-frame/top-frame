#!/usr/bin/env python3
"""Power bank doctor: snapshot everything that says how well the mode is doing.

Usage:
    pb-doctor.py [--label before|after|NAME] [--out FILE]

Prints a readable report and writes the same data as JSON so two runs can be compared.
Talks to the running Top Frame over its Unix socket; read-only, changes nothing.
"""
import argparse
import datetime
import json
import os

from pb_app import APP_BIN, OUT_DIR, app_root, battery_temp, caffeinate_count, cpu_temp, footprint_mb, pmset_key, processes, rpc, sh

HELPER = "/Library/PrivilegedHelperTools/io.github.ollama123.barwatch.power.sh"
PLIST = os.path.join(app_root(), "Contents/Info.plist")


def cpu_pct(pid):
    # %CPU from ps is an average over up to a minute; good enough as a coarse figure.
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
            d = (d or {}).get(k)
        return d

    rows = [(name, get(A, *keys), get(B, *keys)) for name, *keys in (
        ("app version", "version"),
        ("powerbank on", "mode", "powerbank"),
        ("battery %", "battery", "percent"),
        ("battery cycles", "battery", "cycles"),
        ("battery health", "battery", "health"),
        ("CPU temp °C", "cpu_temp_c"),
        ("battery temp °C", "battery_temp_c"),
        ("Low Power Mode", "power", "lowpowermode"),
        ("SleepDisabled", "power", "sleepdisabled"),
        ("caffeinate procs", "power", "caffeinate"),
        ("memory MB", "process", "footprint_mb"),
        ("app cpu %", "process", "cpu_pct"),
        ("open windows", "process", "windows"),
    )]

    print("Power bank doctor — compare")
    print(f"  A: {A.get('label')} @ {A.get('when')}")
    print(f"  B: {B.get('label')} @ {B.get('when')}")
    print()
    print(f"  {'metric':<20} {'before':>14} {'after':>14}")
    print(f"  {'-'*20} {'-'*14} {'-'*14}")
    for name, av, bv in rows:
        print(f"  {name:<20} {str(av):>14} {str(bv):>14}")

    # Battery drain rate if both snapshots carry it
    a_pct, b_pct = get(A, "battery", "percent"), get(B, "battery", "percent")
    hrs = (datetime.datetime.fromisoformat(B["when"]) - datetime.datetime.fromisoformat(A["when"])).total_seconds() / 3600
    if hrs > 0 and a_pct is not None and b_pct is not None:
        print(f"\n  over {hrs:.2f} h the battery moved {a_pct}% -> {b_pct}%  ({(a_pct - b_pct) / hrs:+.1f} %/h)")

    # Any lid-log lines added between the two runs
    la = get(A, "mode", "lid", "log") or []
    new = [x for x in get(B, "mode", "lid", "log") or [] if x not in la]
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
    state = {}
    for cmd in ("dash", "lid_status", "settings_get"):
        try:
            state[cmd] = rpc(cmd) or {}
        except (OSError, ValueError) as e:
            state[cmd] = {}
            rep.setdefault("rpc_error", str(e))
    dash, lid, settings = state["dash"], state["lid_status"], state["settings_get"]

    snap = dash.get("snap") or {}
    batt = snap.get("battery") or {}
    cyc = snap.get("cycles") or {}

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

    # The temperatures the app read for itself: they are there while something in it shows them.
    rep["cpu_temp_c"] = cpu_temp(snap)
    rep["battery_temp_c"] = battery_temp(snap)
    rep["temps"] = [{"label": t.get("label"), "c": t.get("c")} for t in snap.get("temps") or []]

    # ---- macOS power state
    rep["power"] = {
        "lowpowermode": snap.get("low_power"),
        "sleepdisabled": pmset_key("SleepDisabled") or "0",
        "caffeinate": caffeinate_count(),
    }
    rep["power"]["on_battery"] = sh("pmset -g batt | head -1")

    # ---- process
    main_pid, windows = processes()
    rep["process"] = {
        "pid": main_pid,
        "footprint_mb": footprint_mb(main_pid),
        "cpu_pct": cpu_pct(main_pid) if main_pid else None,
        "windows": len(windows),
        "uptime": sh(f"ps -o etime= -p {main_pid}").strip() if main_pid else None,
    }

    # ---- install
    if os.path.exists(HELPER):
        with open(HELPER, encoding="utf-8", errors="replace") as f:
            helper = f.read()
    else:
        helper = ""
    helper_lines = helper.splitlines()
    rep["install"] = {
        "app_version": sh(f"plutil -extract CFBundleShortVersionString raw -o - '{PLIST}'"),
        "archs": sh(f"lipo -archs '{APP_BIN}'"),
        "helper_present": os.path.exists(HELPER),
        "helper_lowpowermode": "lowpowermode" in helper,
        "helper_comment": helper_lines[1] if len(helper_lines) > 1 else "",
    }

    os.makedirs(OUT_DIR, exist_ok=True)
    out = a.out or os.path.join(OUT_DIR, f"{a.label}-{now:%Y%m%d-%H%M%S}.json")
    with open(out, "w", encoding="utf-8") as f:
        json.dump(rep, f, indent=2, sort_keys=True)

    # ---- readable report
    print(f"Power bank doctor — {a.label} — {rep['when']}")
    if "rpc_error" in rep:
        print(f"  Top Frame did not answer: {rep['rpc_error']}")
    print(f"  app          {rep['install']['app_version']}  ({rep['install']['archs']})")
    m = rep["mode"]
    print(f"  mode         powerbank={m['powerbank']} awake={m['awake']} paused={m['paused']} lid={lid.get('action')} armed={lid.get('armed')}")
    b = rep["battery"]
    print(f"  battery      {b['percent']}%  {b['watts']} W  {b['minutes']} min  cycles={b['cycles']} health={b['health']}")
    print(f"  temps        CPU {rep['cpu_temp_c']} °C  battery {rep['battery_temp_c']} °C")
    p = rep["power"]
    print(f"  power        LPM={p['lowpowermode']} SleepDisabled={p['sleepdisabled']} caffeinate={p['caffeinate']}  ({p['on_battery']})")
    pr = rep["process"]
    print(f"  process      footprint={pr['footprint_mb']} MB  cpu={pr['cpu_pct']}%  windows={pr['windows']}  up={pr['uptime']}")
    pb = rep["powerbank_settings"] or {}
    print(f"  pb settings  floor={pb.get('min_battery')}%  max_temp={pb.get('max_temp_c')}°C  screen_off={pb.get('screen_off')} slow={pb.get('slow_updates')} lpm={pb.get('low_power')} notify={pb.get('notify')}")
    c = rep["cycles"] or {}
    print(f"  cycles       {c.get('actual_cycles')} used · {c.get('saved_cycles')} saved on AC · since {c.get('since')}")
    print(f"  -> {out}")


if __name__ == "__main__":
    main()

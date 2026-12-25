#!/usr/bin/env python3
"""Power bank session logger: record the whole run, then summarise how it did.

Samples the running Top Frame every --interval seconds into a JSONL file. It stops as soon as a
power bank session has started and finished, when --hours elapse, or with Ctrl-C, and then prints a
summary: how long it ran, how the battery moved, the peak CPU temperature, memory, and Low Power Mode.

Usage:
    pb-watch.py [--interval 30] [--hours 8] [--out FILE]
"""
import argparse
import datetime
import json
import os
import time

from pb_app import OUT_DIR, ask, battery_temp, caffeinate_count, cpu_temp, footprint_mb, pmset_key, processes


def now():
    return datetime.datetime.now().isoformat(timespec="seconds")


def sample(dash):
    snap = dash.get("snap") or {}
    batt = snap.get("battery") or {}
    return {
        "t": now(),
        "powerbank": bool(dash.get("powerbank")),
        "awake": bool(dash.get("awake")),
        "percent": batt.get("percent"),
        "charging": batt.get("charging"),
        "on_ac": batt.get("on_ac"),
        "watts": round(batt["watts"], 2) if batt.get("watts") is not None else None,
        "minutes": batt.get("minutes"),
        "cpu_temp": cpu_temp(snap),
        "battery_temp": battery_temp(snap),
        "low_power": snap.get("low_power"),
        "sleepdisabled": pmset_key("SleepDisabled") or "0",
        "caffeinate": caffeinate_count(),
        "footprint_mb": footprint_mb(processes()[0]),
    }


def summarize(rows, log_lines, interval):
    on = [r for r in rows if r["powerbank"]]
    if not on:
        print("No power bank session was seen in this window.")
        return
    start, end = on[0], on[-1]
    ran = datetime.datetime.fromisoformat(end["t"]) - datetime.datetime.fromisoformat(start["t"])
    hours = (ran.total_seconds() + interval) / 3600
    temps = [r["cpu_temp"] for r in on if r["cpu_temp"] is not None]
    memory = [r["footprint_mb"] for r in on if r["footprint_mb"] is not None]
    print("\nPower bank session summary")
    print(f"  ran            {start['t']}  ->  {end['t']}   (~{hours:.2f} h)")
    print(f"  samples        {len(on)} while the mode was on")
    print(f"  battery        {start['percent']}% -> {end['percent']}%   ({start['watts']} W at start)")
    if start["percent"] is not None and end["percent"] is not None:
        print(f"  drain          {(start['percent'] - end['percent']) / hours:+.1f} % per hour")
    if temps:
        print(f"  CPU temp       min {min(temps):.1f}  avg {sum(temps) / len(temps):.1f}  max {max(temps):.1f} °C")
    if memory:
        print(f"  memory         avg {sum(memory) / len(memory):.0f} MB  max {max(memory):.0f} MB")
    print(f"  Low Power Mode on in {sum(bool(r['low_power']) for r in on)}/{len(on)} samples")
    print(f"  sleep disabled {start['sleepdisabled']}  caffeinate {end['caffeinate']}")
    if log_lines:
        print("  event log:")
        for line in log_lines:
            print(f"    {line}")


def lid_log():
    return (ask("lid_status") or {}).get("log") or []


def watch(rows, out, interval, hours):
    """Fills `rows` until a session has come and gone. False when the hours ran out before that."""
    deadline = time.monotonic() + hours * 3600
    checks = 0
    while time.monotonic() < deadline:
        dash = ask("dash")
        checks += 1
        if dash is not None and (dash.get("powerbank") or rows):
            s = sample(dash)
            if not rows:
                print(f"{s['t']}  power bank started", flush=True)
            rows.append(s)
            out.write(json.dumps(s) + "\n")
            state = "on" if s["powerbank"] else "power bank stopped"
            print(f"{s['t']}  {state}  {s['percent']}%  {s['cpu_temp']} °C  LPM={s['low_power']}  mem={s['footprint_mb']} MB", flush=True)
            if not s["powerbank"]:
                time.sleep(5)  # the app writes its last log lines
                return True
        elif checks % 20 == 0:
            # No answer is unknown, not "off": a single timeout must not end a running session (Astra F34).
            print(f"{now()}  {'no answer, retrying' if dash is None else 'waiting, mode still off'}… {checks} checks", flush=True)
        time.sleep(interval)
    return False


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--interval", type=int, default=30)
    ap.add_argument("--hours", type=float, default=8.0)
    ap.add_argument("--out", default=None)
    a = ap.parse_args()
    if a.interval <= 0:
        ap.error("--interval must be a positive number of seconds")
    if a.hours <= 0:
        ap.error("--hours must be positive")

    os.makedirs(OUT_DIR, exist_ok=True)
    path = a.out or os.path.join(OUT_DIR, f"session-{datetime.datetime.now():%Y%m%d-%H%M%S}.jsonl")
    before, rows = lid_log(), []
    print(f"Watching for a power bank session (every {a.interval}s, up to {a.hours}h). log: {path}")
    with open(path, "a", buffering=1, encoding="utf-8") as out:
        try:
            if not watch(rows, out, a.interval, a.hours):
                print(f"{a.hours}h elapsed with no completed power bank session.")
        except KeyboardInterrupt:
            print("\nStopped.")
    summarize(rows, [line for line in lid_log() if line not in before], a.interval)
    print(f"\n  full log: {path}")


if __name__ == "__main__":
    main()

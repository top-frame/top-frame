"""What pb-doctor.py and pb-watch.py share: the running Top Frame, its socket, and macOS's own tools."""
import json
import os
import re
import socket
import subprocess
import tempfile

SOCK = os.environ.get("TOPFRAME_SOCK") or os.path.join(tempfile.gettempdir(), "topframe.sock")
OUT_DIR = os.environ.get("PB_DOCTOR_DIR") or os.path.join(tempfile.gettempdir(), "topframe-doctor")
PROTOCOL = 1  # the `PROTOCOL` of src-tauri/src/rpc.rs


def app_root():
    """The Top Frame bundle, found the way install.sh picks its copy: /Applications first, then ~/Applications."""
    for d in ("/Applications", os.path.expanduser("~/Applications")):
        for name in ("Top Frame.app", "Barwatch.app"):
            if os.path.isdir(os.path.join(d, name)):
                return os.path.join(d, name)
    return "/Applications/Top Frame.app"


APP_BIN = os.path.join(app_root(), "Contents/MacOS/barwatch")


def rpc(cmd, timeout=20):
    """What the running app answers to `cmd`. Raises when it does not answer, or refuses."""
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.settimeout(timeout)
        s.connect(SOCK)
        s.sendall(json.dumps({"v": PROTOCOL, "cmd": cmd, "args": {}}).encode() + b"\n")
        # An answer is one line; the app keeps the connection open for the next request.
        with s.makefile("rb") as answers:
            reply = json.loads(answers.readline())
    if "ok" not in reply:
        raise OSError(reply.get("err", "no answer"))
    return reply["ok"]


def ask(cmd):
    """Like `rpc`, but `None` when there is no answer."""
    try:
        return rpc(cmd)
    except (OSError, ValueError):
        return None


def sh(cmd):
    try:
        return subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=15).stdout.strip()
    except (OSError, subprocess.SubprocessError):
        return ""


def pmset_key(key):
    m = re.search(rf"^\s*{re.escape(key)}\s+(\S+)", sh("pmset -g"), re.M)
    return m.group(1) if m else None


def caffeinate_count():
    return len(sh("pgrep -x caffeinate").split())


def processes():
    """The process in the menu bar (`None` when it does not run) and those of its open windows."""
    main, windows = None, []
    for line in sh("ps -axo pid=,args=").splitlines():
        pid, _, args = line.strip().partition(" ")
        if args.startswith(f"{APP_BIN} --ui"):
            windows.append(int(pid))
        elif args in (APP_BIN, f"{APP_BIN} --show"):
            main = int(pid)
    return main, windows


def footprint_mb(pid):
    """The memory Activity Monitor shows for a process."""
    m = re.search(r"footprint:\s+([\d.]+)\s+([KMG]?B)", sh(f"footprint {pid}"), re.I) if pid else None
    return m and round(float(m.group(1)) * {"B": 2**-20, "KB": 2**-10, "MB": 1, "GB": 2**10}[m.group(2).upper()], 2)


def cpu_temp(snap):
    """The hottest CPU sensor of a snapshot, in °C."""
    temps = [t["c"] for t in snap.get("temps") or [] if t.get("c") is not None and re.search(r"PMU|CPU|tdie", t.get("label", ""), re.I)]
    return max([t for t in (snap.get("cpu_temp"), *temps) if t is not None], default=None)


def battery_temp(snap):
    return next((t.get("c") for t in snap.get("temps") or [] if "battery" in t.get("label", "").lower()), None)

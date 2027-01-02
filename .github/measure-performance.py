"""Measure native tray footprint or headless dashboard performance."""

from pathlib import Path
import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time


def native(source):
    manifest = source / "src-tauri/Cargo.toml"
    target = Path(os.environ.get("RUNNER_TEMP", tempfile.gettempdir())) / "top-frame-regression-target"
    cargo = shutil.which("cargo") or str(Path.home() / ".cargo/bin/cargo")
    env = {**os.environ, "CARGO_TARGET_DIR": str(target)}
    subprocess.run([cargo, "build", "--manifest-path", str(manifest), "--release",
                    "--features", "custom-protocol", "--locked"],
                   cwd=source, env=env, stdout=sys.stderr, check=True)
    binary = target / "release/barwatch"
    return tray_metrics(binary)


def tray_metrics(binary):
    subprocess.run([binary, "--version"], stdout=sys.stderr, check=True)
    env = os.environ.copy()
    sections = subprocess.check_output(["xcrun", "size", "-m", binary], text=True)
    code_bytes = int(re.search(r"^\s*Section __text: (\d+)", sections, re.M)[1])

    with tempfile.TemporaryDirectory(prefix="tf-perf-", dir="/tmp") as temp:
        root = Path(temp)
        (root / "settings.json").write_text(json.dumps({
            "schema": 6, "bar": ["cpu"], "ping_hosts": ["127.0.0.1"],
            "dns_probe": False, "captive_check": False, "update_check": False,
            "ui_keep_s": 0, "hide": {"enabled": False}, "net_apps": False, "vpn_geo": False,
        }))
        env.update(TOPFRAME_CONFIG_DIR=temp, TOPFRAME_SOCK=str(root / "probe.sock"),
                   TOPFRAME_NO_WELCOME="1", TOPFRAME_ISOLATED="1", MallocSpaceEfficient="1")
        with subprocess.Popen([binary], env=env, stdout=sys.stderr) as tray:
            try:
                time.sleep(12)
                samples = []
                for _ in range(3):
                    footprint = subprocess.check_output(
                        ["footprint", "-f", "bytes", "-p", str(tray.pid)], text=True, timeout=20,
                    )
                    measured = re.search(r"^\s*Footprint:\s*([0-9,]+)", footprint, re.M)
                    if tray.poll() is not None or not measured:
                        raise RuntimeError("Could not measure the live tray's physical footprint.")
                    samples.append(int(measured[1].replace(",", "")))
                    time.sleep(2)
            finally:
                if tray.poll() is None:
                    tray.terminate()
                    try:
                        tray.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        tray.kill()
    return {"metrics": {"app_text_bytes": code_bytes, "idle_footprint_bytes": statistics.median(samples)}}


if __name__ == "__main__":
    mode, root = sys.argv[1:]
    if mode == "browser":
        browser = Path(__file__).with_name("scroll-performance.cjs")
        subprocess.run(["node", browser, root], check=True)
    else:
        print(json.dumps(native(Path(root))))

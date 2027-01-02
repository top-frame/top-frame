"""Compare benchmark results for two revisions measured on the same runner."""

import html
import json
import math
import os
from pathlib import Path
import subprocess
import sys
import tempfile

RATIONALE = ".github/performance-rationale.json"
INPUTS = {
    "banish": ("Package.swift", "Sources", "Resources", "Scripts/build-app.sh"),
    "native": ("src-tauri", "ui", "plugins"),
    "browser": ("ui", "playwright.config.cjs", "package.json", "package-lock.json"),
}
# Absolute allowance and relative allowance. Code and compressed UI bytes are exact.
TOLERANCE = {
    "app_text_bytes": (0, 0),
    "cli_text_bytes": (0, 0),
    "dashboard_gzip_bytes": (0, 0),
    "cli_peak_rss_bytes": (2 * 1024**2, 0.10),
    "render_peak_rss_bytes": (8 * 1024**2, 0.10),
    "render_elapsed_ms": (1000, 0.12),
    "idle_footprint_bytes": (2 * 1024**2, 0.12),
    "scroll_p95_ms": (4, 0.20),
    "slow_frame_pct": (2, 0.25),
}


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def rationale(revision):
    result = subprocess.run(
        ["git", "show", f"{revision}:{RATIONALE}"],
        capture_output=True, text=True,
    )
    return json.loads(result.stdout) if result.returncode == 0 else {}


def measure(root, mode):
    task = Path(__file__).resolve().with_name("measure-performance.py")
    result = subprocess.check_output([sys.executable, str(task), mode, str(root)], text=True)
    return json.loads(result)


def compare(base, current, approved, previous):
    failures = []
    explanations = []
    rows = ["| Metric | Base | Current | Change | Assessment |",
            "| --- | ---: | ---: | ---: | --- |"]
    if set(base["metrics"]) != set(current["metrics"]):
        raise ValueError("Base and candidate produced different metric sets.")
    for name, value in current["metrics"].items():
        old = base["metrics"][name]
        if not (math.isfinite(old) and math.isfinite(value) and min(old, value) >= 0):
            raise ValueError(f"Invalid metric {name}.")
        delta = value - old
        absolute, relative = TOLERANCE[name]
        allowed = max(absolute, old * relative)
        outcome = "Improved" if delta < -allowed else "Within tolerance"
        if delta > allowed:
            entry = approved.get(name, {})
            reason = entry.get("reason", "").strip()
            budget = entry.get("max_increase")
            if (entry != previous.get(name) and len(reason) >= 20
                    and isinstance(budget, (int, float)) and math.isfinite(budget)
                    and delta <= budget):
                outcome = "Documented increase"
                explanations.append(
                    f"- `{name}` (+{delta:g}, allowed +{budget:g}): "
                    + html.escape(" ".join(reason.split()))
                )
            else:
                outcome = "Unexplained increase"
                failures.append(name)
        rows.append(f"| {name} | {old:,} | {value:,} | {delta:+,} | {outcome} |")
    if explanations:
        rows.extend(["", "### Documented changes", "", *explanations])
    missing = sorted(set(base.get("screens", [])) - set(current.get("screens", [])))
    if missing:
        rows.extend(["", "Missing fixture screens: " + ", ".join(missing)])
        failures.append("fixture screen coverage")
    return rows, failures


def main():
    mode, base, folder = sys.argv[1:]
    output = Path(folder)
    output.mkdir(parents=True, exist_ok=True)
    head = git("rev-parse", "HEAD")
    base = git("rev-parse", base or "HEAD^")
    failures = []
    changed = git("diff", "--name-only", base, head, "--", *INPUTS[mode])
    if os.environ.get("GITHUB_EVENT_NAME") == "pull_request" and not changed:
        summary = "No measured application inputs changed. Existing feature checks still run.\n"
        (output / "report.md").write_text(summary)
    else:
        with tempfile.TemporaryDirectory(prefix="performance-") as scratch:
            if base == head or not changed:
                current = baseline = measure(Path.cwd(), mode)
            else:
                checkout = Path(scratch) / "base"
                subprocess.run(["git", "worktree", "add", "--detach", str(checkout), base], check=True)
                try:
                    baseline = measure(checkout, mode)
                    current = measure(Path.cwd(), mode)
                finally:
                    subprocess.run(["git", "worktree", "remove", "--force", str(checkout)], check=True)
        rows, failures = compare(baseline, current, rationale(head), rationale(base))
        summary = f"## {mode.title()} performance\n\nBase `{base}` · candidate `{head}`\n\n"
        summary += "\n".join(rows) + "\n"
        (output / "report.md").write_text(summary)
        (output / "measurements.json").write_text(json.dumps(
            {"base": base, "head": head, "baseline": baseline, "current": current,
             "failures": failures}, indent=2,
        ) + "\n")
    with open(os.environ.get("GITHUB_STEP_SUMMARY", os.devnull), "a") as stream:
        stream.write(summary + "\n")
    if failures:
        raise SystemExit("Performance gate failed: " + ", ".join(failures))


if __name__ == "__main__":
    main()

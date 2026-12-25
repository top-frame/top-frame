"""The bundled plugins, run without a Mac: small stand-ins answer for the macOS commands."""
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import tempfile
import textwrap
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

PLUGINS = Path(__file__).resolve().parents[1] / "plugins"
MAC_ONLY = "ioreg|stat|date|sysctl|vm_stat|memory_pressure"

# The forms of BSD `date` and `stat` the plugins use. FAKE_NOW is the time in seconds.
DATE = """
import calendar, os, sys, time
args, now = sys.argv[1:], int(os.environ["FAKE_NOW"])
if args[0] == "-j":
    assert args[1] == "-f"
    now, args = int(time.mktime(time.strptime(args[3], args[2]))), args[4:]
elif args[0] == "-r":
    # Both forms occur in the plugins: an epoch value and a file whose mtime is the reference.
    now, args = (int(args[1]) if args[1].isdigit() else int(os.stat(args[1]).st_mtime)), args[2:]
print(time.strftime(args[0][1:].replace("%s", str(now)), time.localtime(now)))
"""
STAT = """
import os, sys
assert sys.argv[1] == "-f"
try:
    found = os.stat(sys.argv[3])
except OSError:
    sys.exit(1)
print({"%z": found.st_size, "%m": int(found.st_mtime)}[sys.argv[2]])
"""

BATTERY = """
+-o AppleSmartBattery  <class AppleSmartBattery, id 0x100000a5b, registered, matched, active>
    {
      "ExternalConnected" = No
      "BatteryData" = {"Voltage"=11842,"CycleCount"=84,"DesignCapacity"=5103,"FullChargeCapacity"=4711}
      "Temperature" = 3080
      "FullyCharged" = No
      "DesignCycleCount9C" = 1000
      "AppleRawMaxCapacity" = 4711
      "MaxCapacity" = 100
      "CycleCount" = 84
      "CurrentCapacity" = 83
      "IsCharging" = No
      "DesignCapacity" = 5103
      "AdapterDetails" = {"FamilyCode"=0}
    }
"""


class PluginCase(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="topframe-plugins-"))
        self.addCleanup(shutil.rmtree, self.root)
        self.bin, self.cache, self.data = (self.root / n for n in ("bin", "cache dir", "data"))
        for folder in (self.bin, self.cache, self.data):
            folder.mkdir()
        self.command("date", DATE)
        self.command("stat", STAT)

    def command(self, name, python):
        path = self.bin / name
        path.write_text(f"#!{sys.executable}\n{python}", encoding="utf-8")
        path.chmod(0o755)

    def answers(self, name, text):
        self.command(name, f"import sys\nsys.stdout.write({text!r})\n")

    def run_plugin(self, plugin, now=1_800_000_000, tz="UTC", swap=(), **env):
        source = PLUGINS / plugin / f"{plugin}.sh"
        text = re.sub(rf"/(?:usr/)?s?bin/({MAC_ONLY})\b", r"\1", source.read_text(encoding="utf-8"))
        for old, new in swap:
            self.assertIn(old, text)
            text = text.replace(old, new)
        copy = self.root / source.name
        copy.write_text(text, encoding="utf-8")
        env = {"PATH": f"{self.bin}:/usr/bin:/bin", "HOME": str(self.cache), "TOPFRAME_CACHE": str(self.cache),
               "TZ": tz, "FAKE_NOW": str(now), **env}
        # The app allows a plugin 32 open files (`cap_resources` in plugins.rs).
        done = subprocess.run(["sh", str(copy)], env=env, cwd=self.cache, capture_output=True, encoding="utf-8", timeout=30,
                              preexec_fn=lambda: resource.setrlimit(resource.RLIMIT_NOFILE, (32, 32)))
        self.assertEqual((done.returncode, done.stderr), (0, ""), done.stdout)
        return done.stdout.splitlines()


class BatteryPlusTests(PluginCase):
    DAY = 86_400
    MIDNIGHT = 20_833 * DAY  # a midnight in UTC

    def setUp(self):
        super().setUp()
        self.answers("ioreg", BATTERY)

    def record(self, samples):
        """Appends `(ts, charge)` or `(ts, charge, app, cpu)` the way the app does, a file per UTC day."""
        for ts, charge, *top in samples:
            row = {"ts": ts, "cpu": 12.5, "gpu": 3.0, "mem": 9 << 30, "read": 1.5, "write": 0.0, "down": 1.0, "up": 0.5,
                   "battery": charge, "temp": 48.2, "system_watts": 14.2, "charger_watts": 0.0, "marks": []}
            if top:
                row["top"] = {"cpu": [{"pid": 7, "name": top[0], "parent_pid": 1, "group_pid": 7, "group_name": top[0],
                                       "start_secs": 1_799_000_000, "cpu": top[1], "mem": 1 << 20, "io": 0.0}], "mem": [], "disk": []}
            with open(self.data / f"dvr-{ts // self.DAY}.jsonl", "a", encoding="utf-8") as out:
                out.write(json.dumps(row, separators=(",", ":"), ensure_ascii=False) + "\n")

    def rows(self, **kw):
        lines = self.run_plugin("battery-plus", TOPFRAME_CONFIG_DIR=str(self.data), **kw)
        return lines, dict(line.split(": ", 1) for line in lines[2:])

    def night(self, last=60.0):
        steps = range(self.MIDNIGHT - 3600, self.MIDNIGHT + 7 * 3600 + 1, 600)
        lost = (92.0 - last) / (len(steps) - 1)
        return [(ts, round(92.0 - i * lost, 3), "backupd" if i == 9 else "Café Player", 71.6 if i == 9 else 12.0) for i, ts in enumerate(steps)]

    def test_live_values(self):
        lines, row = self.rows()
        self.assertEqual(lines[:2], ["83% ↓ 31°", "---"])
        self.assertEqual((row["Charge"], row["Health"], row["Cycles"]), ("83% (on battery)", "92%", "84 of 1000"))
        self.assertEqual((row["Battery temperature"], row["Charger"]), ("30.8 °C", "no adapter"))
        self.assertIn("nothing recorded yet", row["Overnight drain"])

        self.answers("ioreg", BATTERY.replace('"ExternalConnected" = No', '"ExternalConnected" = Yes').replace(
            '{"FamilyCode"=0}', '{"FamilyCode"=1,"Watts"=96,"Name"="96W"}').replace('"MaxCapacity" = 100', '"MaxCapacity" = 5000').replace(
            '"CurrentCapacity" = 83', '"CurrentCapacity" = 995'))
        lines, row = self.rows()
        self.assertEqual(lines[0], "20% AC 31°", "a Mac that counts in mAh")
        self.assertEqual(row["Charger"], "96 W")

        self.answers("ioreg", "")
        self.assertEqual(self.run_plugin("battery-plus")[0], "No battery")

    def test_the_night_and_who_was_busy(self):
        self.record(self.night())
        (self.data / "battery_cycles.json").write_text(
            '{"version":1,"days":{"2027-01-14":{"batt_s":99.0},"2027-01-15":{"energy_wh":1.0,"ac_s":3.5,"batt_s":11520.75,"cycles":1}}}')
        _, row = self.rows(now=self.MIDNIGHT + 12 * 3600)
        self.assertEqual(row["Overnight drain"], "4.0% per hour (23:00-07:00)")
        self.assertEqual(row["Busiest app then"], "backupd (71% CPU)")
        self.assertEqual(row["On battery today"], "3h 12m")

    def test_a_recording_is_read_only_once(self):
        now = self.MIDNIGHT + 12 * 3600
        self.record(self.night())
        first, _ = self.rows(now=now)
        # Nothing is left of what was read: only additions may be looked at from here on.
        for file in self.data.glob("dvr-*.jsonl"):
            file.write_text(" " * (file.stat().st_size - 1) + "\n")
        self.assertEqual(self.rows(now=now)[0], first)
        self.record((now - 60 + i * 10, 97.0) for i in range(7))
        self.assertEqual(self.rows(now=now)[1]["At 95% or more today"], "1m")

        # An addition that was cut short, or a recording that was deleted, starts again.
        kept = self.cache / f"samples-{self.MIDNIGHT // self.DAY}"
        kept.write_text(kept.read_text().rsplit("@", 1)[0])
        self.assertEqual(self.rows(now=now)[1]["At 95% or more today"], "1m")
        for file in self.data.glob("dvr-*.jsonl"):
            file.unlink()
        self.assertIn("nothing recorded yet", self.rows(now=now)[1]["Overnight drain"])
        self.record([(now - 20, 99.0), (now - 10, 99.0)])
        self.assertEqual(self.rows(now=now)[1]["At 95% or more today"], "10s")

    def test_today_is_the_local_day(self):
        # 20:00 in New York is already the next day in UTC, where the app starts a new file.
        midnight = self.MIDNIGHT + 5 * 3600
        now = midnight + 20 * 3600
        self.record((ts, 100.0) for ts in range(midnight - 7200, now, 10))
        _, row = self.rows(now=now, tz="America/New_York")
        self.assertEqual(row["At 95% or more today"], "19h 59m")

    def test_a_night_on_the_charger_is_not_a_drain(self):
        # Two hours on battery in the evening must not be sold as last night's drain.
        self.record((ts, 90.0 - i * 0.1) for i, ts in enumerate(range(self.MIDNIGHT + 9 * 3600, self.MIDNIGHT + 11 * 3600, 60)))
        self.assertEqual(self.rows(now=self.MIDNIGHT + 12 * 3600)[1]["Overnight drain"], "6.0% per hour over 1h 59m")
        for file in (*self.data.glob("*"), *self.cache.glob("*")):
            file.unlink()
        self.record((ts, 80.0) for ts in range(self.MIDNIGHT - 3600, self.MIDNIGHT + 7 * 3600 + 1, 600))
        self.record((ts, 90.0 - i * 0.1) for i, ts in enumerate(range(self.MIDNIGHT + 9 * 3600, self.MIDNIGHT + 11 * 3600, 60)))
        self.assertEqual(self.rows(now=self.MIDNIGHT + 12 * 3600)[1]["Overnight drain"], "none (23:00-07:00)")


class SystemTests(PluginCase):
    def test_gpu_load(self):
        self.answers("ioreg", """
+-o AGXAcceleratorG15X  <class AGXAcceleratorG15X, id 0x1000004c1, registered, matched, active>
    {
      "model" = "Apple M3 Max"
      "PerformanceStatistics" = {"In use system memory (driver)"=0,"Alloc system memory"=9e9,"Tiler Utilization %"=4,"Renderer Utilization %"=11,"Device Utilization %"=12,"In use system memory"=714000000}
      "gpu-core-count" = 40
    }
""")
        self.assertEqual(self.run_plugin("gpu-load"), ["GPU 12%", "---", "GPU: Apple M3 Max (40 cores)", "Utilisation: 12%",
                                                       "Renderer: 11%", "Tiler: 4%", "In use memory: 681 MB"])
        self.answers("ioreg", '"model" = <"AMD Radeon Pro 5500M">\n"PerformanceStatistics" = {"In use system memory"=1500000000}\n')
        self.assertEqual(self.run_plugin("gpu-load"), ["GPU n/a", "---", "GPU: AMD Radeon Pro 5500M", "Utilisation: not reported",
                                                       "Renderer: not reported", "Tiler: not reported", "In use memory: 1.4 GB"])

    def test_memory_pressure(self):
        self.answers("memory_pressure", "The system has 17179869184 (1048576 pages with a page size of 16384).\nSystem-wide memory free percentage: 54%\n")
        self.answers("vm_stat", textwrap.dedent("""\
            Mach Virtual Memory Statistics: (page size of 16384 bytes)
            Pages free:                               20000.
            Pages wired down:                        150000.
            Anonymous pages:                         400000.
            Pages occupied by compressor:              9000.
            """))
        self.answers("sysctl", "hw.memsize: 17179869184\n")
        self.assertEqual(self.run_plugin("memory-pressure"), ["Mem 54% free", "---", "Free: 54%", "Total: 16.0 GB", "Wired: 2.3 GB",
                                                              "Compressed: 141 MB", "App memory: 6.1 GB"])
        self.answers("memory_pressure", "")
        self.assertEqual(self.run_plugin("memory-pressure")[0], "Mem 1% free", "free pages over the total")
        self.answers("vm_stat", "")
        self.assertEqual(self.run_plugin("memory-pressure")[0], "Mem n/a")

    def test_core_groups_use_the_names_macos_gives_them(self):
        values = {"machdep.cpu.brand_string": "Apple M5 Max", "hw.ncpu": "18", "hw.perflevel0.physicalcpu": "6", "hw.perflevel1.physicalcpu": "12",
                  "hw.perflevel0.name": "Super", "hw.perflevel1.name": "Performance", "hw.memsize": str(48 << 30), "hw.model": "Mac17,1"}
        self.command("sysctl", f"import sys\nvalues = {values!r}\nprint(values[sys.argv[2]]) if sys.argv[2] in values else sys.exit(1)\n")
        self.assertIn("CPU cores: 18 (6 super, 12 performance)", self.run_plugin("cpu-arch"))
        del values["hw.perflevel0.name"], values["hw.perflevel1.name"]
        self.command("sysctl", f"import sys\nvalues = {values!r}\nprint(values[sys.argv[2]]) if sys.argv[2] in values else sys.exit(1)\n")
        self.assertIn("CPU cores: 18 (6 performance, 12 efficiency)", self.run_plugin("cpu-arch"))

    def test_the_chip_fits_the_menu_bar(self):
        for chip, title in [("Intel(R) Core(TM) i7-8700B CPU @ 3.20GHz", "Core i7-8700B"), ("Apple M3 Max", "Apple M3 Max"),
                            ("Intel(R) Xeon(R) CPU E5-2697 v2 @ 2.70GHz", "Xeon E5-2697 v2")]:
            self.command("sysctl", f"import sys\nprint({chip!r}) if sys.argv[2] == 'machdep.cpu.brand_string' else sys.exit(1)\n")
            rows = self.run_plugin("cpu-arch")
            self.assertEqual((rows[0], rows[2]), (title, f"Chip: {chip}"))


@unittest.skipUnless(shutil.which("jq"), "needs jq")
class CryptoTests(PluginCase):
    def curl_swap(self):
        return [("/usr/bin/curl", str(self.bin / "curl"))]

    def test_empty_response_is_not_a_good_price_or_a_cache_write(self):
        self.answers("curl", "")
        rows = self.run_plugin("crypto-price", swap=self.curl_swap())
        self.assertEqual(rows[:2], ["Crypto ?", "---"])
        self.assertFalse((self.cache / "crypto-price.json").exists())

    def test_empty_response_keeps_the_last_good_prices(self):
        payload = json.dumps({"bitcoin": {"usd": 65000.12, "usd_24h_change": 1.234},
                              "ethereum": {"usd": 3500.5, "usd_24h_change": -2.34}})
        self.answers("curl", payload)
        fresh = self.run_plugin("crypto-price", swap=self.curl_swap())
        self.assertEqual(fresh[0], "BTC +1.2%")
        self.assertEqual(fresh[2], "Bitcoin: $65,000 · +1.2%")

        self.answers("curl", "")
        offline = self.run_plugin("crypto-price", swap=self.curl_swap())
        self.assertEqual(offline[:4], fresh[:4])
        self.assertTrue(offline[-2].startswith("Offline. Prices from "))
        self.assertEqual(json.loads((self.cache / "crypto-price.json").read_text()), json.loads(payload))


@unittest.skipUnless(shutil.which("jq"), "needs jq")
class EmptyResponseTests(PluginCase):
    def curl_swap(self):
        return [("/usr/bin/curl", str(self.bin / "curl"))]

    def test_github_ci_empty_200_is_an_outage_not_a_blank_row(self):
        self.answers("curl", "\n200")
        rows = self.run_plugin("github-ci", swap=self.curl_swap())
        self.assertEqual(rows, ["CI offline", "---", "GitHub did not answer"])

    def test_github_notifications_empty_200_is_an_outage(self):
        self.answers("curl", "\n200")
        rows = self.run_plugin("github-notifications", GITHUB_TOKEN="token", swap=self.curl_swap())
        self.assertEqual(rows, ["GitHub offline", "---", "GitHub did not answer"])

    def test_stocks_empty_response_is_not_a_list_of_unknown_symbols(self):
        self.answers("curl", "")
        rows = self.run_plugin("stocks-watch", swap=self.curl_swap())
        self.assertEqual(rows, ["Stocks offline", "---", "Yahoo Finance did not answer (offline, or too many requests)"])

    def test_daylight_empty_forecast_is_an_outage(self):
        self.command("curl", """import sys
if '-G' in sys.argv[1:]:
    print('{\"results\":[{\"latitude\":52.5,\"longitude\":13.4,\"name\":\"Berlin\",\"country\":\"Germany\"}]}')
""")
        rows = self.run_plugin("daylight", DAYLIGHT_LOCATION="Berlin", swap=self.curl_swap())
        self.assertEqual(rows, ["Daylight offline", "---", "Open-Meteo did not answer"])


@unittest.skipUnless(shutil.which("jq"), "needs jq")
class GitHubTokenTests(PluginCase):
    def test_token_cannot_inject_curl_config(self):
        for plugin, reply, title, url_count in [
            ("github-ci", '{"workflow_runs":[]}', "CI none", 2),
            ("github-notifications", "[]", "GitHub 0", 1),
        ]:
            with self.subTest(plugin=plugin):
                seen = self.root / f"seen-{plugin}"
                self.command("curl", """import os, sys
open(os.environ["SEEN"], "w").write(sys.stdin.read())
sys.stdout.write(os.environ["REPLY"] + "\\n200")
""")
                token = 'abc"\nurl = "https://evil.example'
                rows = self.run_plugin(plugin, GITHUB_TOKEN=token, SEEN=str(seen), REPLY=reply,
                                       swap=[("/usr/bin/curl", str(self.bin / "curl"))])
                self.assertEqual(rows[0], title)
                config = seen.read_text(encoding="utf-8")
                lines = config.splitlines()
                self.assertEqual(len(lines), url_count)
                for line in lines:
                    self.assertTrue(line.startswith("header = ") or line.startswith('url = "https://api.github.com/'), line)
                self.assertNotIn(token, "\n".join(rows))


@unittest.skipUnless(shutil.which("jq"), "needs jq")
class PiHoleTests(PluginCase):
    def test_url_cannot_inject_curl_config_or_rows(self):
        self.command("curl", """import os, sys
with open(os.environ["SEEN"], "a") as out:
    out.write(sys.stdin.read() + "\\nCALL\\n")
""")
        url = 'http://pi.hole"\nurl = "https://evil.example'
        rows = self.run_plugin("pihole-stats", PIHOLE_URL=url, SEEN=str(self.root / "seen"),
                               swap=[("/usr/bin/curl", str(self.bin / "curl"))])
        self.assertEqual(rows[0], "Pi-hole offline")
        self.assertEqual(len(rows), 3)
        lines = (self.root / "seen").read_text(encoding="utf-8").splitlines()
        self.assertEqual(len([line for line in lines if line.startswith("url = ")]), 1)
        self.assertNotIn('url = "https://evil.example/admin/api.php?summaryRaw&auth="', lines)

    def test_session_id_cannot_inject_curl_config(self):
        self.command("curl", r"""import os, sys, json
args, data = sys.argv[1:], sys.stdin.read()
with open(os.environ["SEEN"], "a") as out:
    out.write(json.dumps([args, data]) + "\n")
if "--data-binary" in args:
    out = json.dumps({"session": {"sid": "abc\"\nurl = \"https://evil.example"}})
elif any("blocking" in arg for arg in args):
    out = '{"blocking":true}'
elif any("summary" in arg for arg in args):
    out = '{"queries":{"blocked":1,"total":2,"percent_blocked":50}}'
else:
    out = ""
sys.stdout.write(out)
""")
        rows = self.run_plugin("pihole-stats", PIHOLE_URL="http://pi.hole", PIHOLE_TOKEN="password",
                               SEEN=str(self.root / "seen"), swap=[("/usr/bin/curl", str(self.bin / "curl"))])
        self.assertEqual(rows[0], "Blocked 1")
        records = [json.loads(line) for line in (self.root / "seen").read_text(encoding="utf-8").splitlines()]
        for args, data in records:
            if "-K" in args:
                self.assertEqual(len(data.splitlines()), 1)
                self.assertTrue(data.startswith("header = "))


@unittest.skipUnless(shutil.which("jq"), "needs jq")
class HackerNewsTests(PluginCase):
    def test_non_numeric_story_ids_never_reach_curl_config(self):
        self.command("curl", """import os, sys, json
args = sys.argv[1:]
if any("topstories" in arg for arg in args):
    print(json.dumps(["1\\nurl = \\\"https://evil.example"]))
else:
    with open(os.environ["SEEN"], "a") as out:
        out.write(sys.stdin.read())
""")
        rows = self.run_plugin("hackernews", SEEN=str(self.root / "seen"), swap=[("/usr/bin/curl", str(self.bin / "curl"))])
        self.assertEqual(rows, ["HN offline", "---", "Hacker News did not answer"])
        self.assertFalse((self.root / "seen").exists())

    def test_numeric_story_ids_still_render(self):
        self.command("curl", """import sys, json
args = sys.argv[1:]
if any("topstories" in arg for arg in args):
    print(json.dumps([1, 2]))
else:
    print(json.dumps({"id": 1, "title": "One | test", "score": 10, "url": "https://example.com/1"}) +
          "\\n" + json.dumps({"id": 2, "title": "Two", "score": 5, "url": "https://example.com/2"}))
""")
        rows = self.run_plugin("hackernews", swap=[("/usr/bin/curl", str(self.bin / "curl"))])
        self.assertEqual(rows, ["HN 10", "---", "One · test · 10 points · 0 comments | href=https://example.com/1",
                                "Two · 5 points · 0 comments | href=https://example.com/2",
                                "Open Hacker News | href=https://news.ycombinator.com/"])


FEED = """<?xml version="1.0" encoding="%s"?>
<rss version="2.0"><channel><title>Café Zürich</title><item><title>5 &lt; 6 &amp; Größe &gt; "Maß"</title>
<link>https://example.com/1</link><pubDate>Mon, 21 Dec 2026 10:00:00 EST</pubDate></item></channel></rss>"""


class Server(ThreadingHTTPServer):
    request_queue_size = 64
    daemon_threads = True


class Site(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    pages = {}
    delay = 0

    def do_GET(self):
        time.sleep(self.delay)
        page = self.pages.get(self.path.split("?")[0])
        self.send_response(404 if page is None else 200)
        self.send_header("Content-Length", str(len(page or b"")))
        self.end_headers()
        self.wfile.write(page or b"")

    def log_message(self, *_):
        pass


@unittest.skipUnless(os.access("/usr/bin/curl", os.X_OK) and os.access("/usr/bin/perl", os.X_OK) and shutil.which("jq"), "needs curl, perl and jq")
class WebTests(PluginCase):
    def setUp(self):
        super().setUp()
        server = Server(("127.0.0.1", 0), Site)
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.host = f"127.0.0.1:{server.server_port}"

    def test_feeds_in_every_common_encoding(self):
        for name, encoding in [("UTF-8", "utf-8"), ("ISO-8859-1", "latin-1"), ("windows-1252", "cp1252"), ("UTF-16", "utf-16"),
                               ("utf-8", "utf-8-sig"), ("UTF-8", "cp1252"), ("x-unknown", "utf-8")]:
            with self.subTest(name=name, encoding=encoding):
                Site.pages = {"/feed": (FEED % name).encode(encoding)}
                rows = self.run_plugin("rss-unread", RSS_URL=f"http://{self.host}/feed")
                self.assertEqual(rows[2], "Café Zürich")
                self.assertEqual(rows[-1], '5 < 6 & Größe > "Maß" · 21 Dec | href=https://example.com/1')

    def test_every_formula_is_asked_about(self):
        brew = self.root / "homebrew"
        Site.pages, Site.delay = {}, 0.1  # as slow as a real server, so that many transfers are open at once
        self.addCleanup(setattr, Site, "delay", 0)
        for i in range(60):
            name = f"formula{i:02}"
            keg = brew / "Cellar" / name / "1.0"
            keg.mkdir(parents=True)
            (keg / "INSTALL_RECEIPT.json").write_text('{"installed_on_request": true, "source": {"tap": "homebrew/core"}}')
            (brew / "opt").mkdir(exist_ok=True)
            (brew / "opt" / name).symlink_to(f"../Cellar/{name}/1.0")
            Site.pages[f"/{name}.json"] = json.dumps({"versions": {"stable": "1.1" if i == 7 else "1.0"}, "revision": 0}).encode()
        rows = self.run_plugin("brew-outdated", swap=[("/opt/homebrew", str(brew)), ("https://formulae.brew.sh/api/formula", f"http://{self.host}")])
        self.assertEqual(rows[:4], ["Brew 1", "---", "1 of 60 formulae have an update", "formula07 1.0 → 1.1"])

    def test_json_value(self):
        Site.pages = {"/v.json": b'{"a":{"b":21.5,"empty":"","list":[{"n":7}]}}'}

        def value(path):
            return self.run_plugin("json-api", JSON_API_URL=f"http://me:hush9@{self.host}/v.json?key=abc", JSON_API_PATH=path, JSON_API_UNIT="°")

        self.assertEqual(value("a.b"), ["21.5°", "---", "Value: 21.5°", "Path: a.b", f"URL: http://{self.host}/v.json"])
        self.assertEqual(value(".a.list[0].n")[0], "7°", "a path written for jq")
        self.assertEqual(value("a.empty")[0], "(empty)°")
        query = self.run_plugin("json-api", JSON_API_URL=f"http://{self.host}/v.json?filter[status]=ok&in={{a,b}}", JSON_API_PATH="a.b")
        self.assertEqual(query[0], "21.5", "brackets and braces in the URL are not a curl pattern")
        self.assertEqual(value("a.none"), ["JSON ?", "---", "Path: a.none", f"No value at that path in http://{self.host}/v.json"])

    def test_json_null_is_a_value_not_a_missing_path(self):
        Site.pages = {"/v.json": b'{"a":null,"items":[null]}'}
        for path in ("a", "items.0"):
            with self.subTest(path=path):
                rows = self.run_plugin("json-api", JSON_API_URL=f"http://{self.host}/v.json", JSON_API_PATH=path)
                self.assertEqual(rows[:3], ["null", "---", "Value: null"])

    def test_json_unit_cannot_inject_rows(self):
        Site.pages = {"/v.json": b'{"value":21.5}'}
        rows = self.run_plugin("json-api", JSON_API_URL=f"http://{self.host}/v.json", JSON_API_PATH="value",
                               JSON_API_UNIT="units\n---\ninjected | href=https://evil")
        self.assertEqual(rows, ["21.5units --- injected / href=https://evil", "---",
                                "Value: 21.5units --- injected / href=https://evil", "Path: value",
                                f"URL: http://{self.host}/v.json"])

    def test_json_path_cannot_inject_rows(self):
        Site.pages = {"/v.json": b'{"value":21.5}'}
        rows = self.run_plugin("json-api", JSON_API_URL=f"http://{self.host}/v.json",
                               JSON_API_PATH="missing\n---\ninjected | href=https://evil")
        self.assertEqual(rows, ["JSON ?", "---", "Path: missing --- injected / href=https://evil",
                                f"No value at that path in http://{self.host}/v.json"])


@unittest.skipUnless(shutil.which("node"), "needs Node.js")
class AskMyMacTests(PluginCase):
    def test_the_key_and_the_question_stay_out_of_the_process_list(self):
        self.command("curl", 'import json, os, sys\nopen(os.environ["SEEN"], "w").write(json.dumps([sys.argv[1:], sys.stdin.read()]))\n'
                             'print(json.dumps({"choices": [{"message": {"content": "Because of backupd."}}]}))\n')
        script = self.root / "ask.cjs"
        source = (PLUGINS / "ask-my-mac/ask-my-mac.cjs").read_text(encoding="utf-8")
        script.write_text(source.replace('"/usr/bin/curl"', json.dumps(str(self.bin / "curl"))), encoding="utf-8")
        (self.data / "battery_history.jsonl").write_text('{"date":"2026-01-02","health":91,"cycles":123}\n')
        question = 'Why was "it" loud?\\ Really'
        env = {**os.environ, "SEEN": str(self.root / "seen"), "ASK_QUESTION": question, "ASK_PROVIDER": "openai", "ASK_MODEL": "m",
               "ASK_BASE_URL": "https://ai.example/v1/", "ASK_API_KEY": "sk-hush-hush", "TOPFRAME_CONFIG_DIR": str(self.data)}
        out = subprocess.run(["node", str(script)], env=env, capture_output=True, encoding="utf-8", timeout=30).stdout.splitlines()
        self.assertEqual((out[0], out[3]), ("Ask My Mac", "Because of backupd."))
        args, config = json.loads((self.root / "seen").read_text())
        self.assertNotIn("hush", " ".join(args))
        self.assertNotIn("loud", " ".join(args))
        options = dict(re.findall(r'^([a-z-]+) = "((?:\\.|[^"\\])*)"$', config, re.M))
        self.assertEqual((options["url"], options["header"]), ("https://ai.example/v1/chat/completions", "authorization: Bearer sk-hush-hush"))
        body = json.loads(re.sub(r"\\(.)", r"\1", options["data-binary"]))
        self.assertTrue(body["messages"][1]["content"].endswith("Question: " + question))


if __name__ == "__main__":
    unittest.main()

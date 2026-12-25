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
    now, args = int(args[1]), args[2:]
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


SAMPLE = '{"bitcoin":{"usd":44801,"usd_24hr_change":-3.9},"ethereum":{"usd":1473,"usd_24hr_change":-4.8}}'


class CryptoPriceTests(PluginCase):
    # CoinGecko names the 24-hour change usd_24hr_change (with an "r"); a wrong field name made the
    # percentage vanish and left the long "Change over 24 hours" line as the menu-bar title.
    def setUp(self):
        super().setUp()

    def answers_curl(self, text):
        # `answers` already wraps the body in `import sys; sys.stdout.write(<text>)`.
        self.answers("curl", text)

    def offline_curl(self):
        self.command("curl", "import sys\nsys.exit(22)\n")
        # The plugin asks `date -r <file>` for the cache's age; the shared fake reads seconds, so
        # drop the "-r <file>" pair before formatting.
        self.command("date", 'import os, sys, time\nargs = sys.argv[1:]\n'
                             'if args and args[0] == "-r":\n    args = args[2:]\n'
                             'print(time.strftime(args[0][1:].replace("%s", str(int(os.environ["FAKE_NOW"]))), time.localtime(int(os.environ["FAKE_NOW"]))))\n')

    def out(self, coin=None, **kw):
        swap = [("/usr/bin/curl", str(self.bin / "curl"))]
        env = {"CRYPTO_COIN": coin} if coin else {}
        return self.run_plugin("crypto-price", swap=swap, **{**env, **kw})

    def test_the_change_reaches_the_menu_bar(self):
        self.answers_curl(SAMPLE)
        rows = self.out()
        self.assertEqual(rows[0], "BTC -3.9%", "the title is short and carries the change")
        self.assertEqual(rows[2], "Bitcoin: $44,801 · -3.9% | color=red")
        self.assertEqual(rows[3], "Ether: $1,473 · -4.8% | color=red")
        self.assertEqual(self.out(coin="ETH")[0], "ETH -4.8%")

    def test_offline_uses_the_cache_and_marks_it(self):
        # A good answer is cached; a failed request then shows it, marked old, with a short title.
        self.answers_curl(SAMPLE)
        self.out()
        self.offline_curl()
        rows = self.out()
        self.assertEqual(rows[0], "BTC -3.9%")
        self.assertIn("Offline. Prices from", rows[4])
        # The cache is not truncated to empty by the failed request.
        self.assertGreater(len((self.cache / "crypto-price.json").read_text()), 0)

    def test_offline_without_a_cache_says_so(self):
        self.offline_curl()
        self.assertEqual(self.out()[0], "Crypto ?")


if __name__ == "__main__":
    unittest.main()

import contextlib
import importlib.util
import io
import unittest
from pathlib import Path
from unittest import mock

_spec = importlib.util.spec_from_file_location("pb_watch", Path(__file__).with_name("pb-watch.py"))
pb_watch = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pb_watch)


def row(t, percent):
    return {"t": t, "powerbank": True, "percent": percent, "watts": 5.0, "cpu_temp": 40.0,
            "lpm": "0", "sleepdisabled": "0", "caffeinate": 0, "footprint_mb": 100.0}


class FootprintTests(unittest.TestCase):
    def footprint(self, output):
        def fake_sh(cmd):
            return "123" if cmd.startswith("ps ") else output
        with mock.patch.object(pb_watch, "sh", side_effect=fake_sh):
            return pb_watch.footprint_mb()

    def test_converts_units_to_mb(self):
        self.assertEqual(self.footprint("phys_footprint: 512 KB"), 0.5)
        self.assertEqual(self.footprint("phys_footprint: 1.5 GB"), 1536.0)
        self.assertEqual(self.footprint("phys_footprint: 1048576 B"), 1.0)
        self.assertEqual(self.footprint("phys_footprint: 64.0 MB"), 64.0)

    def test_none_without_value(self):
        self.assertIsNone(self.footprint("no footprint here"))


class SummaryTests(unittest.TestCase):
    def summary(self, interval):
        rows = [row("2026-12-18T10:00:00", 80), row("2026-12-18T10:10:00", 75)]
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            pb_watch.summarize(rows, [], interval)
        return buf.getvalue()

    def test_session_length_uses_sampling_interval(self):
        self.assertIn("~0.19 h", self.summary(90))
        self.assertIn("~0.67 h", self.summary(1800))


if __name__ == "__main__":
    unittest.main()

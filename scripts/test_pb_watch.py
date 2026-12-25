import contextlib
import importlib.util
import io
import unittest
from pathlib import Path
from unittest import mock

import pb_app

_spec = importlib.util.spec_from_file_location("pb_watch", Path(__file__).with_name("pb-watch.py"))
pb_watch = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pb_watch)


def row(t, percent):
    return {"t": t, "powerbank": True, "percent": percent, "watts": 5.0, "cpu_temp": 40.0,
            "low_power": False, "sleepdisabled": "0", "caffeinate": 0, "footprint_mb": 100.0}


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

    def test_a_timeout_does_not_end_the_session(self):
        answers = [{"powerbank": False}, {"powerbank": True}, None, {"powerbank": True}, {"powerbank": False}]
        rows, out = [], io.StringIO()
        with mock.patch.object(pb_watch, "ask", side_effect=answers), mock.patch.object(pb_watch.time, "sleep"), \
                mock.patch.object(pb_app, "sh", return_value=""), contextlib.redirect_stdout(io.StringIO()):
            self.assertTrue(pb_watch.watch(rows, out, 30, 1))
        self.assertEqual([r["powerbank"] for r in rows], [True, True, False])
        self.assertEqual(len(out.getvalue().splitlines()), 3)

    def test_rejects_non_positive_interval_and_hours(self):
        for args in (["pb-watch.py", "--interval", "0"], ["pb-watch.py", "--interval", "-5"], ["pb-watch.py", "--hours", "0"]):
            with mock.patch("sys.argv", args), contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as cm:
                    pb_watch.main()
                self.assertEqual(cm.exception.code, 2)


if __name__ == "__main__":
    unittest.main()

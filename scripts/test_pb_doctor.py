import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path

_spec = importlib.util.spec_from_file_location("pb_doctor", Path(__file__).with_name("pb-doctor.py"))
pb_doctor = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pb_doctor)


def snapshot(label, when, percent):
    return {"label": label, "when": when, "version": "3.0.1", "battery": {"percent": percent}}


class CompareTests(unittest.TestCase):
    def compare(self, a, b):
        with tempfile.TemporaryDirectory() as d:
            pa, pb = Path(d, "a.json"), Path(d, "b.json")
            pa.write_text(json.dumps(a))
            pb.write_text(json.dumps(b))
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                pb_doctor.compare(str(pa), str(pb))
            return buf.getvalue()

    def test_prints_drain_rate(self):
        out = self.compare(snapshot("before", "2026-12-18T10:00:00", 80),
                           snapshot("after", "2026-12-18T11:00:00", 70))
        self.assertIn("over 1.00 h the battery moved 80% -> 70%  (+10.0 %/h)", out)

    def test_skips_drain_when_battery_missing(self):
        out = self.compare(snapshot("before", "2026-12-18T10:00:00", None),
                           snapshot("after", "2026-12-18T11:00:00", 70))
        self.assertNotIn("%/h", out)


if __name__ == "__main__":
    unittest.main()

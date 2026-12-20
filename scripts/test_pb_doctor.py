import contextlib
import importlib.util
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

_spec = importlib.util.spec_from_file_location("pb_doctor", Path(__file__).with_name("pb-doctor.py"))
pb_doctor = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pb_doctor)


def snapshot(label, when, percent):
    return {"label": label, "when": when, "version": "3.0.1", "battery": {"percent": percent}}


class FootprintTests(unittest.TestCase):
    def test_converts_units_to_mb(self):
        cases = {"phys_footprint: 2 GB": 2048.0, "phys_footprint: 300 MB": 300.0,
                 "phys_footprint: 512 KB": 0.5, "phys_footprint: 1048576 B": 1.0}
        for output, expected in cases.items():
            with self.subTest(output=output), mock.patch.object(pb_doctor, "sh", return_value=output):
                self.assertEqual(pb_doctor.footprint_mb(42), expected)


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

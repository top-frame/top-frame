import json
import re
import socketserver
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

import pb_app


class App(socketserver.StreamRequestHandler):
    """Answers like `handle` in rpc.rs: a line each way, only this protocol, and the connection stays open."""

    def handle(self):
        for line in self.rfile:
            request = json.loads(line)
            if request.get("v") != 1:
                reply = {"err": "version"}
            elif request["cmd"] == "dash":
                reply = {"ok": {"powerbank": True}}
            else:
                reply = {"err": "unknown command"}
            self.wfile.write(json.dumps(reply).encode() + b"\n")


class SocketTests(unittest.TestCase):
    def test_asks_the_running_app(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(pb_app, "SOCK", f"{folder}/app.sock"):
            self.assertIsNone(pb_app.ask("dash"), "the app is not running")
            with socketserver.ThreadingUnixStreamServer(pb_app.SOCK, App) as server:
                threading.Thread(target=server.serve_forever, daemon=True).start()
                self.addCleanup(server.shutdown)
                self.assertEqual(pb_app.rpc("dash", timeout=5), {"powerbank": True})
                with self.assertRaisesRegex(OSError, "unknown command"):
                    pb_app.rpc("nope", timeout=5)
                server.shutdown()

    def test_speaks_the_protocol_of_this_app(self):
        rust = Path(__file__).resolve().parents[1].joinpath("src-tauri/src/rpc.rs").read_text(encoding="utf-8")
        self.assertEqual(re.findall(r"const PROTOCOL: u64 = (\d+);", rust), [str(pb_app.PROTOCOL)])


class ProcessTests(unittest.TestCase):
    def test_converts_units_to_mb(self):
        cases = {"phys_footprint: 2 GB": 2048.0, "phys_footprint: 1.5 GB": 1536.0, "phys_footprint: 300 MB": 300.0,
                 "phys_footprint: 512 KB": 0.5, "phys_footprint: 1048576 B": 1.0, "no footprint here": None,
                 "barwatch [123]: 64-bit    Footprint: 64 MB (16384 bytes per page)": 64.0}
        for output, expected in cases.items():
            with self.subTest(output=output), mock.patch.object(pb_app, "sh", return_value=output):
                self.assertEqual(pb_app.footprint_mb(42), expected)
        self.assertIsNone(pb_app.footprint_mb(None), "the app is not running")

    def test_tells_the_menu_bar_process_from_its_windows(self):
        ps = "\n".join([f"  11 {pb_app.APP_BIN} --ui popover --keep 5", f"  12 {pb_app.APP_BIN}", f"  13 {pb_app.APP_BIN} mcp",
                        f"  14 /bin/sh -c {pb_app.APP_BIN}"])
        with mock.patch.object(pb_app, "sh", return_value=ps):
            self.assertEqual(pb_app.processes(), (12, [11]))


if __name__ == "__main__":
    unittest.main()

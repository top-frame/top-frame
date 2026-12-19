import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
MAIN = ROOT / "src-tauri" / "src" / "main.rs"
PAGE = ROOT / "web" / "content" / "cli.md"


def command_table():
    source = MAIN.read_text(encoding="utf-8")
    table = re.search(r"const COMMANDS: &\[&str\] = &\[(.*?)\];", source, re.S)
    if not table:
        raise AssertionError("COMMANDS table not found in main.rs")
    return re.findall(r'"([^"]+)"', table.group(1))


class CliReferenceTests(unittest.TestCase):
    def test_every_command_in_main_rs_is_documented(self):
        page = PAGE.read_text(encoding="utf-8")
        commands = command_table()
        self.assertGreater(len(commands), 10)
        missing = [cmd for cmd in commands if f"topframe {cmd}" not in page]
        self.assertEqual(missing, [], "commands missing from web/content/cli.md")


if __name__ == "__main__":
    unittest.main()

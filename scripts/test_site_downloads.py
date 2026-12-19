import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
RELEASE = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
INDEX = (ROOT / "web" / "templates" / "index.html").read_text(encoding="utf-8")
SITE = (ROOT / "web" / "static" / "site.js").read_text(encoding="utf-8")


class SiteDownloadNamesTests(unittest.TestCase):
    def test_checksum_files_are_published_by_release(self):
        for name in ("SHA256SUMS-windows.txt", "SHA256SUMS-linux.txt"):
            with self.subTest(name=name):
                self.assertIn(name, RELEASE)
                self.assertIn(name, INDEX)

    def test_installer_names_match_release(self):
        for suffix in ("Windows-x64-setup.exe", "Linux-x86_64.AppImage"):
            with self.subTest(suffix=suffix):
                self.assertIn(suffix, RELEASE)
                self.assertIn(suffix, SITE)

    def test_every_checksum_hint_has_a_known_platform(self):
        hints = re.findall(r'data-checksum="(\w+)"', INDEX)
        self.assertEqual(sorted(hints), ["linux", "windows"])


if __name__ == "__main__":
    unittest.main()

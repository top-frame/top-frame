import tempfile
import unittest
from pathlib import Path

from pages_release import REQUIRED_ASSETS, check_cask, release_version, set_config_version


def release(version="2.5.2"):
    names = [template.format(version=version) for template in REQUIRED_ASSETS]
    assets = [{"name": name} for name in names]
    for asset in assets:
        if asset["name"].endswith("-macOS.dmg"):
            asset["digest"] = "sha256:" + "a" * 64
    return {"tag_name": "v" + version, "draft": False, "prerelease": False, "assets": assets}


class PagesReleaseTests(unittest.TestCase):
    def test_accepts_complete_published_release(self):
        self.assertEqual(release_version(release()), "2.5.2")

    def test_rejects_drafts_prereleases_and_incomplete_assets(self):
        for values, message in (
            ({"draft": True}, "published"),
            ({"prerelease": True}, "published"),
            ({"assets": []}, "missing required download assets"),
        ):
            item = release()
            item.update(values)
            with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                release_version(item)

    def test_rejects_invalid_tag(self):
        item = release()
        item["tag_name"] = "release-2.5.2"
        with self.assertRaisesRegex(ValueError, "invalid release tag"):
            release_version(item)

    def test_updates_exactly_one_pages_version(self):
        with tempfile.TemporaryDirectory() as temp:
            config = Path(temp) / "config.toml"
            config.write_text('version = "2.1.2"\n', encoding="utf-8")
            set_config_version(config, "2.5.2")
            self.assertEqual(config.read_text(encoding="utf-8"), 'version = "2.5.2"\n')
            config.write_text('version = "2.1.2"\nversion = "2.1.3"\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "found 2"):
                set_config_version(config, "2.5.2")

    def test_cask_check_needs_only_the_dmg(self):
        item = {"tag_name": "v2.5.2", "draft": False, "prerelease": False,
                "assets": [{"name": "Top-Frame-2.5.2-macOS.dmg", "digest": "sha256:" + "a" * 64}]}
        self.assertEqual(release_version(item, assets=False), "2.5.2")
        with tempfile.TemporaryDirectory() as temp:
            cask = Path(temp) / "top-frame.rb"
            cask.write_text('version "2.5.2"\nsha256 "' + "a" * 64 + '"\n', encoding="utf-8")
            check_cask(cask, "2.5.2", item)

    def test_cask_must_match_version_and_release_digest(self):
        item = release()
        with tempfile.TemporaryDirectory() as temp:
            cask = Path(temp) / "top-frame.rb"
            cask.write_text('version "2.5.2"\nsha256 "' + "a" * 64 + '"\n', encoding="utf-8")
            check_cask(cask, "2.5.2", item)
            cask.write_text('version "2.5.1"\nsha256 "' + "a" * 64 + '"\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "latest published release"):
                check_cask(cask, "2.5.2", item)
            cask.write_text('version "2.5.2"\nsha256 "' + "b" * 64 + '"\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "checksum does not match"):
                check_cask(cask, "2.5.2", item)


if __name__ == "__main__":
    unittest.main()

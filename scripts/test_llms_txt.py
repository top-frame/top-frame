import importlib.util
import tempfile
import unittest
from pathlib import Path

_spec = importlib.util.spec_from_file_location("llms_txt", Path(__file__).with_name("llms_txt.py"))
llms_txt = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(llms_txt)


def guide(title, blurb, order):
    return f'+++\ntitle = "{title}"\ndescription = "d"\n[extra]\nllms_title = "{title}"\nllms_blurb = "{blurb}"\nllms_order = {order}\n+++\n\nBody.\n'


class LlmsTxtTests(unittest.TestCase):
    def test_committed_file_matches_generated_output(self):
        self.assertEqual(llms_txt.build(), (llms_txt.WEB / "static" / "llms.txt").read_text(encoding="utf-8"))

    def test_entries_follow_order_and_removal_drops_them(self):
        with tempfile.TemporaryDirectory() as d:
            web = Path(d)
            (web / "content").mkdir()
            (web / "config.toml").write_text('base_url = "https://example.test/site"\n', encoding="utf-8")
            (web / "llms-head.txt").write_text("# Site\n\n", encoding="utf-8")
            (web / "content" / "b.md").write_text(guide("Second", "two", 2), encoding="utf-8")
            (web / "content" / "a.md").write_text(guide("First", "one", 1), encoding="utf-8")
            text = llms_txt.build(web)
            self.assertIn("## Guides\n\n- [First](https://example.test/site/a/): one\n- [Second](https://example.test/site/b/): two\n", text)
            (web / "content" / "a.md").unlink()
            self.assertNotIn("First", llms_txt.build(web))

    def test_guide_without_llms_fields_fails(self):
        with tempfile.TemporaryDirectory() as d:
            web = Path(d)
            (web / "content").mkdir()
            (web / "content" / "x.md").write_text('+++\ntitle = "X"\n+++\n', encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "llms_title"):
                llms_txt.guides(web / "content")


if __name__ == "__main__":
    unittest.main()

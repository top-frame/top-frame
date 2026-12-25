"""The dashboard has to keep working on macOS 12, the oldest system the app claims (the
`minimumSystemVersion` in src-tauri/tauri.conf.json). A Mac at 12.0–12.2 ships WebKit 15.0–15.3, and a
missing method there throws instead of falling back, so this test reads the UI the way that browser would:
the three JavaScript APIs that only arrived in 15.4 must not be called, and the CSS that only arrived
later must have a fallback.

It is a plain text check: no browser, so it runs in the CI step that runs every scripts/test_*.py."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UI = ROOT / "ui"
CONFIG = ROOT / "src-tauri" / "tauri.conf.json"

# WebKit 15.4 (Safari 15.4, macOS 12.3): what the two shims at the top of ui/app.js stand in for.
BANNED_JS = {
    "structuredClone(": re.compile(r"(?<![\w.$])structuredClone\s*\("),
    "Object.hasOwn(": re.compile(r"Object\.hasOwn\s*\("),
    ".at(": re.compile(r"\.at\("),
}
# A line may still call the browser's own function inside the shim that defines the fallback.
SHIM_LINE = re.compile(r'typeof structuredClone === "function"\s*\?\s*structuredClone\(v\)')

COLOR_MIX = re.compile(r"color-mix\(")
ROOT_BLOCK = re.compile(r"^:root \{(.*?)^\}", re.S | re.M)
DECLARATION = re.compile(r"(--[\w-]+)\s*:\s*([^;]+);")
FALLBACK_BLOCK = re.compile(r"@supports not \(color: color-mix\(.*?\n\}\n", re.S)
FALLBACK_ROOT = re.compile(r"\n  :root \{(.*?)\n  \}", re.S)
FOCUS_FALLBACK = re.compile(r"@supports not selector\(:focus-visible\)")


def strip_comments(text):
    """Drops // line comments, keeping strings. Enough for the rules here: a comment is not a call."""
    out = []
    for line in text.splitlines():
        quote = None
        kept = []
        for i, ch in enumerate(line):
            if quote:
                if ch == quote and line[i - 1] != "\\":
                    quote = None
            elif ch in "\"'`":
                quote = ch
            elif ch == "/" and line[i + 1 : i + 2] == "/":
                break
            kept.append(ch)
        out.append("".join(kept))
    return "\n".join(out)


def scripts():
    return {path.name: path.read_text(encoding="utf-8") for path in sorted(UI.glob("*.js"))}


def stylesheet():
    return (UI / "style.css").read_text(encoding="utf-8")


def declared(block):
    return {name: value.strip() for name, value in DECLARATION.findall(block)}


class DashboardWebKitTests(unittest.TestCase):
    def test_scripts_do_not_call_web_apis_newer_than_macos_12(self):
        for name, text in scripts().items():
            code = strip_comments(text)
            for api, pattern in BANNED_JS.items():
                with self.subTest(script=name, api=api):
                    for line in code.splitlines():
                        if pattern.search(line) and SHIM_LINE.search(line):
                            continue
                        self.assertIsNone(
                            pattern.search(line),
                            f"{name} calls {api}, which macOS 12.0–12.2 has no WebKit for: use the shim at the "
                            f"top of the file (clone/hasOwn/at) instead. Line: {line.strip()[:120]}",
                        )

    def test_the_shims_are_there_for_that_fallback(self):
        app = (UI / "app.js").read_text(encoding="utf-8")
        for helper in ("const hasOwn = ", "const at = ", "const clone = ", "typeof structuredClone ==="):
            with self.subTest(helper=helper):
                self.assertIn(helper, app)
        # The mock backend runs in the reader's browser on the website's demo pages too.
        mock = (UI / "mock.js").read_text(encoding="utf-8")
        self.assertIn("const at = ", mock)
        self.assertIn("const clone = ", mock)

    def test_the_oldest_system_is_the_one_this_guards(self):
        self.assertIn('"minimumSystemVersion": "12.0"', CONFIG.read_text(encoding="utf-8"))

    def test_every_colour_mixed_token_has_a_fallback(self):
        css = stylesheet()
        block = FALLBACK_BLOCK.search(css)
        self.assertIsNotNone(block, "style.css needs the @supports not (color: color-mix(...)) block")
        root = FALLBACK_ROOT.search(block[0])
        self.assertIsNotNone(root, "the color-mix fallback has no :root block")
        plain = declared(root[1])
        mixed = {name for name, value in declared(ROOT_BLOCK.search(css)[1]).items() if COLOR_MIX.search(value)}
        self.assertGreaterEqual(len(mixed), 10, "the derived colour tokens moved: update this test")
        for name in sorted(mixed):
            with self.subTest(token=name):
                self.assertIn(name, plain, f"{name} is a color-mix() and needs a plain colour in the fallback")
                self.assertNotIn("color-mix", plain[name], f"{name} cannot fall back to another color-mix()")

    def test_a_keyboard_user_keeps_a_focus_ring_without_focus_visible(self):
        css = stylesheet()
        self.assertIn(":focus-visible", css)
        self.assertTrue(FOCUS_FALLBACK.search(css), "style.css needs the @supports not selector(:focus-visible) block")


if __name__ == "__main__":
    unittest.main()

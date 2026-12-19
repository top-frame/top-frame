import re
import unittest
from pathlib import Path

THEMES_CSS = Path(__file__).resolve().parent.parent / "ui" / "themes.css"
BLOCK = re.compile(r'html\[data-theme="([^"]+)"\]\s*\{([^}]*)\}')
VAR = re.compile(r"--(bg|panel|bar|fg2)\s*:\s*([^;]+);")
RGBA = re.compile(r"rgba\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)")
HEX = re.compile(r"#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})\b")


def parse_color(value):
    """Return (r, g, b, alpha) for an rgba() or hex colour, or None for anything else."""
    m = RGBA.search(value)
    if m:
        return (int(m[1]), int(m[2]), int(m[3]), float(m[4]) if m[4] else 1.0)
    m = HEX.search(value)
    if m:
        h = m[1] if len(m[1]) == 6 else "".join(c * 2 for c in m[1])
        return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 1.0)
    return None


def luminance(rgb):
    def channel(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    r, g, b = (channel(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def composite(fg, surface):
    r, g, b, alpha = fg
    return tuple(round(alpha * f + (1 - alpha) * s) for f, s in zip((r, g, b), surface))


def theme_colours(css):
    themes = {}
    for name, body in BLOCK.findall(css):
        vars_ = {key: parse_color(value) for key, value in VAR.findall(body)}
        if vars_:
            themes.setdefault(name, {}).update(vars_)
    return themes


class ThemeContrastTests(unittest.TestCase):
    def test_secondary_text_reaches_4_5_to_1_on_every_surface(self):
        themes = theme_colours(THEMES_CSS.read_text(encoding="utf-8"))
        self.assertTrue(themes, "no themes parsed from ui/themes.css")
        for name, vars_ in sorted(themes.items()):
            for surface in ("bg", "panel", "bar"):
                with self.subTest(theme=name, surface=surface):
                    self.assertIsNotNone(vars_.get(surface), "surface colour not declared in the theme block")
                    self.assertIsNotNone(vars_.get("fg2"), "--fg2 not declared in the theme block")
                    surface_rgb = vars_[surface][:3]
                    text = composite(vars_["fg2"], surface_rgb)
                    self.assertGreaterEqual(contrast(text, surface_rgb), 4.5)


if __name__ == "__main__":
    unittest.main()

import re
import unittest
from pathlib import Path

UI = Path(__file__).resolve().parent.parent / "ui"
DECLARATION = re.compile(r"--([\w-]+)\s*:\s*([^;]+);")
BLOCK = re.compile(r'html\[data-theme="([^"]+)"\]\s*\{([^}]*)\}')
VAR = re.compile(r"var\(--([\w-]+)\)")
HEX = re.compile(r"#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})")
RGBA = re.compile(r"rgba?\(([^)]*)\)")
MIX = re.compile(r"color-mix\(in srgb, (.+?) ([\d.]+)%, (.+)\)")

# The accent colours macOS offers (System Settings › Appearance). The default theme uses the Mac's own.
ACCENTS = {"blue": "#007aff", "purple": "#a550a7", "pink": "#f74f9e", "red": "#ff5257",
           "orange": "#f7821b", "yellow": "#ffc600", "green": "#62ba46", "graphite": "#8c8c8c"}

# Text colour, the wash it may sit on, and the surfaces under both.
TEXT = [("fg2", None, ("bg", "panel", "bar", "box", "sidebar")), ("fg2", "well", ("panel", "box")),
        ("sel-t", None, ("panel", "box")), ("sel-t", "sel", ("panel", "box", "sidebar", "bar"))]
for state in ("ok", "warn", "bad"):
    TEXT += [(f"{state}-t", None, ("panel", "box", "bar")), (f"{state}-t", f"{state}-w", ("panel", "box"))]
TEXT.append(("bad-t", "well", ("panel", "box")))  # a button that deletes something


def declarations(css):
    return {name: value.strip() for name, value in DECLARATION.findall(css)}


def parse_color(value, names):
    """(r, g, b, alpha) of a hex or rgb(a) colour, `transparent`, a var() or a color-mix() of those."""
    value = value.strip()
    if value == "transparent":
        return (0, 0, 0, 0)
    if m := VAR.fullmatch(value):
        return parse_color(names[m[1]], names)
    if m := HEX.fullmatch(value):
        h = m[1] if len(m[1]) == 6 else "".join(c * 2 for c in m[1])
        return (int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16), 1)
    if m := RGBA.fullmatch(value):
        parts = [float(p) for p in m[1].split(",")]
        return (*parts[:3], parts[3] if len(parts) > 3 else 1)
    if m := MIX.fullmatch(value):
        a, share, b = parse_color(m[1], names), float(m[2]) / 100, parse_color(m[3], names)
        alpha = share * a[3] + (1 - share) * b[3]
        return (*((share * a[3] * x + (1 - share) * b[3] * y) / alpha for x, y in zip(a[:3], b[:3])), alpha)
    raise ValueError(f"cannot read the colour {value!r}")


def luminance(rgb):
    def channel(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    r, g, b = (channel(c) for c in rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contrast(a, b):
    hi, lo = sorted((luminance(a), luminance(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def composite(color, surface):
    return tuple(color[3] * c + (1 - color[3]) * s for c, s in zip(color, surface))


def palettes():
    """Every set of variables a page can have: the default in light and dark with each accent, and every theme."""
    style, themes = ((UI / name).read_text(encoding="utf-8") for name in ("style.css", "themes.css"))
    light = declarations(re.search(r"^:root \{(.*?)^\}", style, re.S | re.M)[1])
    dark = {**light, **declarations(re.search(r"^@media \(prefers-color-scheme: dark\) \{\s*:root \{(.*?)\}", style, re.S | re.M)[1])}
    found = {f"system {scheme}, {name} accent": {**base, "accent": accent}
             for scheme, base in (("light", light), ("dark", dark)) for name, accent in ACCENTS.items()}
    for name, body in BLOCK.findall(themes):
        colours = declarations(body)
        if scheme := re.search(r"color-scheme: (light|dark)", body):
            found[name] = {**(dark if scheme[1] == "dark" else light), **colours}
        elif colours and f"{name} light" not in found:  # follows the Mac: a light block, then what dark changes
            found[f"{name} light"], found[f"{name} dark"] = {**light, **colours}, {**dark, **colours}
        elif colours:
            found[f"{name} dark"].update(colours)
    return found


class ThemeContrastTests(unittest.TestCase):
    def test_every_theme_declares_its_own_surfaces_and_secondary_text(self):
        blocks = BLOCK.findall((UI / "themes.css").read_text(encoding="utf-8"))
        fixed = {name: declarations(body) for name, body in blocks if "color-scheme" in body}
        self.assertEqual(len(fixed), 37)
        for name, colours in fixed.items():
            with self.subTest(theme=name):
                self.assertLessEqual({"bg", "panel", "bar", "fg", "fg2", "accent", "ok", "warn", "bad"}, colours.keys())

    def test_text_reaches_4_5_to_1_on_every_surface(self):
        sets = palettes()
        self.assertEqual(len(sets), 37 + 2 * len(ACCENTS) + 4)
        for theme, names in sorted(sets.items()):
            for text, wash, surfaces in TEXT:
                for surface in surfaces:
                    with self.subTest(theme=theme, text=text, wash=wash, surface=surface):
                        under = parse_color(f"var(--{surface})", names)[:3]
                        if wash:
                            under = composite(parse_color(f"var(--{wash})", names), under)
                        self.assertGreaterEqual(contrast(composite(parse_color(f"var(--{text})", names), under), under), 4.5)

    def test_increase_contrast_strengthens_every_theme(self):
        css = (UI / "themes.css").read_text(encoding="utf-8")
        more = css.split("@media (prefers-contrast: more)")[1].split("{")[3].split("}")[0]
        stronger = {name: value.removesuffix("!important").strip() for name, value in declarations(more).items()}
        self.assertEqual(stronger.keys(), {"fg2", "fg3", "edge"})
        for theme, names in sorted(palettes().items()):
            if theme.startswith("contrast"):
                continue  # black or white already
            for surface in ("bg", "panel", "bar", "box", "sidebar"):
                under = parse_color(f"var(--{surface})", names)[:3]

                def ratio(name, using):
                    return contrast(composite(parse_color(f"var(--{name})", using), under), under)

                with self.subTest(theme=theme, surface=surface):
                    self.assertGreater(ratio("fg2", {**names, **stronger}), ratio("fg2", names))
                    self.assertGreaterEqual(ratio("edge", {**names, **stronger}), 3)  # WCAG 1.4.11: the edge of a control


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Write web/static/llms.txt: the hand-written head, then one entry per guide page.

Each guide's entry comes from its own frontmatter ([extra] llms_title, llms_blurb, llms_order), so
adding, renaming or removing a guide changes the file on the next run without a manual edit.
The Pages workflow runs this before the Zola build; test_llms_txt.py fails when the committed file is stale.

Usage:
    llms_txt.py            write web/static/llms.txt
    llms_txt.py --check    exit 1 if web/static/llms.txt is out of date
"""
import argparse
import sys
import tomllib
from pathlib import Path

WEB = Path(__file__).resolve().parents[1] / "web"
REQUIRED = ("llms_title", "llms_blurb", "llms_order")


def frontmatter(path):
    parts = path.read_text(encoding="utf-8").split("+++", 2)
    if len(parts) < 3 or parts[0].strip():
        raise ValueError(f"{path}: missing +++ frontmatter")
    return tomllib.loads(parts[1])


def guides(content_dir):
    found = []
    for path in sorted(content_dir.glob("*.md")):
        if path.name.startswith("_"):
            continue
        extra = frontmatter(path).get("extra", {})
        missing = [key for key in REQUIRED if key not in extra]
        if missing:
            raise ValueError(f"{path}: [extra] needs {', '.join(missing)} for llms.txt")
        found.append((extra["llms_order"], path.stem, extra["llms_title"], extra["llms_blurb"]))
    return [(slug, title, blurb) for _, slug, title, blurb in sorted(found)]


def render(head, base_url, entries):
    lines = [f"- [{title}]({base_url}/{slug}/): {blurb}" for slug, title, blurb in entries]
    return head + "## Guides\n\n" + "\n".join(lines) + "\n"


def build(web=WEB):
    config = tomllib.loads((web / "config.toml").read_text(encoding="utf-8"))
    head = (web / "llms-head.txt").read_text(encoding="utf-8")
    return render(head, config["base_url"], guides(web / "content"))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    text = build()
    target = WEB / "static" / "llms.txt"
    if a.check:
        if target.read_text(encoding="utf-8") != text:
            print(f"{target} is out of date: run scripts/llms_txt.py", file=sys.stderr)
            return 1
        return 0
    target.write_text(text, encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())

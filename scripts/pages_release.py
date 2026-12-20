#!/usr/bin/env python3
"""Resolve Pages downloads and verify the Homebrew cask against a published release."""

from __future__ import annotations

import argparse
import json
import re
from pathlib import Path


REQUIRED_ASSETS = (
    "Top-Frame-{version}-macOS.dmg",
    "Top-Frame-{version}-macOS.zip",
    "Top-Frame-{version}-Windows-x64-setup.exe",
    "Top-Frame-{version}-Windows-x64.msi",
    "Top-Frame-{version}-Linux-amd64.deb",
    "Top-Frame-{version}-Linux-x86_64.AppImage",
    "SHA256SUMS.txt",
    "SHA256SUMS-windows.txt",
    "SHA256SUMS-linux.txt",
)


def release_version(release: dict, assets: bool = True) -> str:
    if release.get("draft") or release.get("prerelease"):
        raise ValueError("latest release must be published and not a prerelease")
    tag = release.get("tag_name", "")
    match = re.fullmatch(r"v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)", tag)
    if not match:
        raise ValueError(f"invalid release tag: {tag!r}")
    version = match.group(1)
    if assets:
        names = {asset.get("name") for asset in release.get("assets", [])}
        missing = [template.format(version=version) for template in REQUIRED_ASSETS if template.format(version=version) not in names]
        if missing:
            raise ValueError("release is missing required download assets: " + ", ".join(missing))
    return version


def set_config_version(config: Path, version: str) -> None:
    text = config.read_text(encoding="utf-8")
    updated, count = re.subn(r'(?m)^version = "[^"]+"$', f'version = "{version}"', text)
    if count != 1:
        raise ValueError(f"expected exactly one version setting in {config}, found {count}")
    config.write_text(updated, encoding="utf-8")


def check_cask(cask: Path, version: str, release: dict) -> None:
    text = cask.read_text(encoding="utf-8")
    version_match = re.search(r'(?m)^\s*version "([^"]+)"\s*$', text)
    checksum_match = re.search(r'(?m)^\s*sha256 "([0-9a-fA-F]{64})"\s*$', text)
    if not version_match or not checksum_match:
        raise ValueError(f"{cask} must declare one version and one SHA-256")
    if version_match.group(1) != version:
        raise ValueError(f"{cask} pins {version_match.group(1)}, latest published release is {version}")
    asset_name = f"Top-Frame-{version}-macOS.dmg"
    asset = next((item for item in release.get("assets", []) if item.get("name") == asset_name), None)
    digest = asset.get("digest", "") if asset else ""
    expected = digest.removeprefix("sha256:").lower()
    if not re.fullmatch(r"[0-9a-f]{64}", expected):
        raise ValueError(f"GitHub did not provide a SHA-256 digest for {asset_name}")
    if checksum_match.group(1).lower() != expected:
        raise ValueError(f"{cask} checksum does not match {asset_name}")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--release-json", required=True, type=Path)
    parser.add_argument("--config", type=Path, help="set the Pages download version")
    parser.add_argument("--check-cask", type=Path, help="verify a cask matches the latest release and DMG digest")
    args = parser.parse_args()
    if args.config is None and args.check_cask is None:
        parser.error("provide --config, --check-cask, or both")
    release = json.loads(args.release_json.read_text(encoding="utf-8"))
    # The cask check needs only the DMG digest; the Pages download config needs every asset.
    version = release_version(release, assets=args.config is not None)
    if args.config:
        set_config_version(args.config, version)
    if args.check_cask:
        check_cask(args.check_cask, version, release)
    print(f"Published release metadata verified: v{version}")


if __name__ == "__main__":
    main()

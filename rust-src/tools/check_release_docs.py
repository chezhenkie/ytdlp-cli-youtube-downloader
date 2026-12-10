#!/usr/bin/env python3
"""Gate the release documents staged into a bundle.

The v2.15.0 assets shipped a THIRD-PARTY-NOTICES.md without the yt-dlp
asset rows and a README/setup text that named a Start Menu uninstaller.
This check runs on the staged tree before the archive is built: the
notices must name all five yt-dlp zips with the sha256 pins bundles.yml
declares, the README must
carry the Settings > Apps removal text, and the setup's after-install
text must point at unins000.exe. Prints PASS/FAIL lines and exits 1 on
any failure.

Usage: python rust-src/tools/check_release_docs.py <stage> [--after FILE]
"""
import argparse
import re
import sys
from pathlib import Path

YTDLP_ASSETS = (
    "yt-dlp_win.zip",
    "yt-dlp_win_arm64.zip",
    "yt-dlp_linux.zip",
    "yt-dlp_linux_aarch64.zip",
    "yt-dlp_macos.zip",
)

# The bundles.yml env pin naming each asset, in the same order.
YTDLP_PIN_NAMES = (
    "YTDLP_WIN_ZIP_SHA256",
    "YTDLP_WIN_ARM64_ZIP_SHA256",
    "YTDLP_LINUX_ZIP_SHA256",
    "YTDLP_LINUX_ARM64_ZIP_SHA256",
    "YTDLP_MACOS_ZIP_SHA256",
)

DEFAULT_BUNDLES = (
    Path(__file__).resolve().parents[2] / ".github" / "workflows" / "bundles.yml"
)

REMOVAL_TEXT = "Settings > Apps"
INSTALL_FOLDER_TEXT = "uninstaller in the install folder"
SETUP_REMOVAL_TEXT = "unins000.exe"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("stage", help="staged bundle folder")
    ap.add_argument(
        "--after",
        default="rust-src/packaging/installer-after.txt",
        help="the setup's after-install text",
    )
    ap.add_argument(
        "--bundles",
        default=str(DEFAULT_BUNDLES),
        help="bundles.yml holding the YTDLP_*_ZIP_SHA256 pins",
    )
    args = ap.parse_args()
    stage = Path(args.stage)
    failures = []

    bundles = Path(args.bundles)
    pins = {}
    if not bundles.is_file():
        failures.append("bundles.yml is missing: %s" % bundles)
    else:
        pin_text = bundles.read_text(encoding="utf-8")
        for name in YTDLP_PIN_NAMES:
            match = re.search(
                r"(?m)^\s*" + re.escape(name) + r":\s*([0-9a-f]{64})\s*$", pin_text
            )
            if not match:
                failures.append("bundles.yml lacks the %s pin" % name)
            else:
                pins[name] = match.group(1)

    notices = stage / "THIRD-PARTY-NOTICES.md"
    if not notices.is_file():
        failures.append("THIRD-PARTY-NOTICES.md is missing")
    else:
        text = notices.read_text(encoding="utf-8")
        for asset, pin_name in zip(YTDLP_ASSETS, YTDLP_PIN_NAMES):
            match = re.search(
                re.escape(asset) + r"[^\n]*\n\s*sha256 ([0-9a-f]{64})\b", text
            )
            if not match:
                failures.append("notices lack %s with its sha256" % asset)
            elif pin_name in pins and match.group(1) != pins[pin_name]:
                failures.append(
                    "notices digest for %s does not match the %s pin in bundles.yml"
                    % (asset, pin_name)
                )

    readme = stage / "README.md"
    if not readme.is_file():
        failures.append("README.md is missing")
    else:
        text = readme.read_text(encoding="utf-8")
        if REMOVAL_TEXT not in text:
            failures.append("README lacks %r" % REMOVAL_TEXT)
        if INSTALL_FOLDER_TEXT not in text:
            failures.append("README lacks %r" % INSTALL_FOLDER_TEXT)
        if "Start Menu uninstaller" in text:
            failures.append("README still names the Start Menu uninstaller")

    after = Path(args.after)
    if not after.is_file():
        failures.append("after-install text is missing: %s" % after)
    else:
        text = after.read_text(encoding="utf-8")
        if SETUP_REMOVAL_TEXT not in text:
            failures.append("after-install text lacks %r" % SETUP_REMOVAL_TEXT)
        if "uninstaller in the Start Menu" in text:
            failures.append("after-install text still names the Start Menu uninstaller")

    for failure in failures:
        print("FAIL: %s" % failure)
    if failures:
        print("VERDICT FAIL: %s (%d failure(s))" % (stage, len(failures)))
        return 1
    print("VERDICT PASS: %s" % stage)
    return 0


if __name__ == "__main__":
    sys.exit(main())

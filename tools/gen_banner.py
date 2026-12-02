#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Checks the README banner (ADR-0050): docs/assets/occur-banner.svg.

The banner is a single hand-maintained SVG. This tool verifies it is present
and carries the first-party headers; `--check` is the form used by CI.
"""

import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BANNER = ROOT / "docs" / "assets" / "occur-banner.svg"
HEADERS = (
    "SPDX-License-Identifier: Apache-2.0",
    "Copyright (C) 2026 Deep Mehta",
)


def main(argv):
    if not BANNER.is_file():
        print(f"missing banner: {BANNER.relative_to(ROOT)}", file=sys.stderr)
        return 1
    text = BANNER.read_text(encoding="utf-8")
    missing = [h for h in HEADERS if h not in text]
    if missing:
        print("banner is missing: " + ", ".join(missing), file=sys.stderr)
        return 1
    print("banner check passed")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

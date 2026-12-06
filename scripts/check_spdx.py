#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""ADR-0022: every first-party source and doc file carries
`SPDX-License-Identifier: Apache-2.0` and the notice
`Copyright (C) 2026 Deep Mehta` in its first lines.
Run with --fix to add whichever line is missing."""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TAG = "SPDX-License-Identifier: Apache-2.0"
COPYRIGHT = "Copyright (C) 2026 Deep Mehta"
SKIP_DIRS = {"vendor", "target", ".git", "spec", "corpus", "artifacts", "node_modules", "__pycache__", "pkg", "book", ".cache"}
SKIP_FILES = {"LICENSE", "LICENSE.sha256", "Cargo.lock"}
COMMENT = {
    ".rs": "// {}", ".toml": "# {}", ".py": "# {}", ".sh": "# {}", ".yml": "# {}", ".yaml": "# {}",
    ".c": "/* {} */", ".h": "/* {} */", ".mjs": "// {}", ".js": "// {}", ".md": "<!-- {} -->", ".svg": "<!-- {} -->",
    ".json": None, ".txt": None,
}


def files():
    for p in ROOT.rglob("*"):
        if not p.is_file():
            continue
        rel = p.relative_to(ROOT)
        if any(part in SKIP_DIRS for part in rel.parts[:-1]) or p.name in SKIP_FILES:
            continue
        if rel.parts[0] == "docs" and len(rel.parts) > 1 and rel.parts[1] == "book" and p.suffix != ".toml":
            continue
        if p.suffix in COMMENT and COMMENT[p.suffix] is not None:
            yield p


def main():
    fix = "--fix" in sys.argv
    bad = []
    for p in files():
        text = p.read_text(encoding="utf-8")
        head = "\n".join(text.splitlines()[:4])
        if TAG in head and COPYRIGHT in head:
            continue
        if not fix:
            bad.append(str(p.relative_to(ROOT)))
            continue
        lines = text.split("\n")
        at = 1 if lines and lines[0].startswith("#!") else 0
        if TAG not in head:
            lines.insert(at, COMMENT[p.suffix].format(TAG))
        idx = next(i for i, l in enumerate(lines[:5]) if TAG in l)
        if COPYRIGHT not in head:
            lines.insert(idx + 1, COMMENT[p.suffix].format(COPYRIGHT))
        with open(p, "w", encoding="utf-8", newline="\n") as f:
            f.write("\n".join(lines))
    if bad:
        print("missing SPDX or copyright header:\n  " + "\n  ".join(sorted(bad)))
        sys.exit(1)
    print("SPDX and copyright check passed")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""ADR-0045: every ADR is in docs/adr/README.md, every test file it links
exists, every ADR has the six sections, and every ADR number is referenced
as `ADR-NNNN` somewhere outside docs/ and the generator (code, tests,
manifests, scripts, CI)."""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ADR_DIR = ROOT / "docs" / "adr"
SECTIONS = ["## Status", "## Context", "## Decision", "## Consequences", "## Tests", "## Sources"]
SCAN_SUFFIXES = {".rs", ".toml", ".py", ".sh", ".yml", ".c", ".h", ".mjs"}
SKIP = {"vendor", "target", ".git", "docs", "spec", "corpus", "artifacts"}
GENERATORS = {"tools/adr_data.py", "tools/build_docs.py"}


def main():
    errors = []
    index = (ADR_DIR / "README.md").read_text(encoding="utf-8")
    adrs = sorted(p for p in ADR_DIR.glob("[0-9][0-9][0-9][0-9]-*.md") if not p.name.startswith("0000"))
    referenced = set()
    for p in ROOT.rglob("*"):
        rel = p.relative_to(ROOT)
        if not p.is_file() or p.suffix not in SCAN_SUFFIXES or any(x in SKIP for x in rel.parts):
            continue
        if str(rel) in GENERATORS or rel.name == "check_adrs.py":
            continue
        referenced.update(re.findall(r"ADR-(\d{4})", p.read_text(encoding="utf-8", errors="replace")))
    for p in adrs:
        num = p.name[:4]
        text = p.read_text(encoding="utf-8")
        if p.name not in index:
            errors.append(f"{p.name}: not in docs/adr/README.md")
        for s in SECTIONS:
            if s not in text:
                errors.append(f"{p.name}: missing section {s}")
        tests = re.findall(r"\]\(\.\./\.\./([^)]+)\)", text.split("## Tests", 1)[1].split("## Sources", 1)[0])
        if not tests:
            errors.append(f"{p.name}: links no test file")
        for t in tests:
            if not (ROOT / t).is_file():
                errors.append(f"{p.name}: linked test {t} does not exist")
        if num not in referenced:
            errors.append(f"{p.name}: ADR-{num} is not referenced from code, tests, manifests or scripts")
    if errors:
        print("\n".join(errors))
        sys.exit(1)
    print(f"ADR check passed: {len(adrs)} ADRs, all indexed, linked to existing tests, and referenced from code")


if __name__ == "__main__":
    main()

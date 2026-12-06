#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Optional: fetch the MPL-2.0 case sets (libical, mozilla, ical.js) of the
shipmonk/rrule corpus into conformance/v1/.cache/, which is gitignored.

These sets are never vendored into this repository. Each download is
checked against the SHA-256 pinned in sources.toml ([[mpl]] entries) and
deleted when it does not match. The checked files are converted with the
same code as the vendored sets (build.py) into .cache/cases/*.jsonl, where
`runner.py --with-mpl` finds them. All MPL-2.0 cases are Tier B
(convention probes: what each library does).

Usage: fetch_mpl.py [--offline]   (--offline: only re-check and convert
                                   files already in .cache/raw/)
"""
import hashlib
import json
import sys
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
CACHE = HERE / ".cache"
sys.path.insert(0, str(HERE))
import build  # noqa: E402


def main():
    offline = "--offline" in sys.argv[1:]
    manifest = build.load_manifest()
    (CACHE / "raw").mkdir(parents=True, exist_ok=True)
    (CACHE / "cases").mkdir(parents=True, exist_ok=True)
    bad = 0
    for m in manifest["mpl"]:
        raw = CACHE / "raw" / f"{m['name']}.json"
        if not offline:
            url = f"{m['base']}/{m['commit']}/{m['file']}"
            with urllib.request.urlopen(url, timeout=60) as r:
                raw.write_bytes(r.read())
        if not raw.exists():
            print(f"{m['name']}: not in the cache (run without --offline)")
            bad += 1
            continue
        got = hashlib.sha256(raw.read_bytes()).hexdigest()
        if got != m["sha256"]:
            print(f"{m['name']}: sha256 {got} is not the pinned {m['sha256']}; deleted")
            raw.unlink()
            bad += 1
            continue
        cases = build.from_cases_json(m["name"], raw)
        for c in cases:
            c["tier"] = "B"
        if len(cases) != m["cases"]:
            print(f"{m['name']}: {len(cases)} cases, sources.toml says {m['cases']}")
            bad += 1
            continue
        out = CACHE / "cases" / f"{m['name']}.jsonl"
        out.write_text("".join(json.dumps(c, ensure_ascii=True, sort_keys=True) + "\n" for c in cases),
                       encoding="utf-8", newline="\n")
        print(f"{m['name']}: {len(cases)} cases ({m['license']}), sha256 ok -> {out.relative_to(HERE)}")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()

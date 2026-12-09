#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Score the occur CLI against the expected results of the shipmonk/rrule
corpus under each compatibility preset.

Unlike run.py and triage.py (round 6), this script applies no rewrite to a
case: no COUNT+1 emulation of a DTSTART policy, no lenient UNTIL, no added
RSCALE and no --union. A case passes only when `occur --compat PRESET`
gives exactly the source's expected instances (or rejects input the source
rejects). The counts per source and preset are what docs/compat.md and
docs/incompatibilities.md report.

Usage: score.py OCCUR_BIN OUT_JSON [CORPUS_ROOT ...]
  CORPUS_ROOT defaults to crates/occur-icu/tests/corpus/shipmonk (the
  vendored MIT, BSD-3-Clause and Apache-2.0 sets). A shipmonk/rrule
  checkout at the pinned commit (tests/Corpus/data) adds the MPL-2.0 sets,
  which are never vendored.
  SCORE_PRESETS (comma-separated) picks the presets; "none" passes no
  --compat flag, for a CLI built before the compatibility presets existed.
"""
import glob
import json
import os
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

PRESETS = os.environ.get(
    "SCORE_PRESETS", "strict,libical,dateutil,rust-rrule,rrule-js,shipmonk,rfc8984"
).split(",")
TIMEOUT = 60
HERE = Path(__file__).resolve().parent
DEFAULT_ROOT = HERE.parent.parent / "crates" / "occur-icu" / "tests" / "corpus" / "shipmonk"

RX_DATE = re.compile(r"^(\d{4})-(\d\d)-(\d\d)$")
RX_DT = re.compile(
    r"^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})"
    r"(Z|[+-][0-9]{2}:[0-9]{2}(?::[0-9]{2})?)?(?:\[(.+)\])?$"
)


def occur(binary, text, limit, preset):
    # "none" runs without --compat (a CLI from before the compatibility presets).
    args = [binary, "--limit", str(limit)] + ([] if preset == "none" else ["--compat", preset])
    try:
        p = subprocess.run(args, input=text.encode(), capture_output=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return "timeout", []
    out = p.stdout.decode().split("\n")[:-1] if p.stdout else []
    return p.returncode, out


def norm_out(s):
    """occur output -> (corpus-form wall value, offset '+HHMM' or None)"""
    m = RX_DATE.match(s)
    if m:
        return ("".join(m.groups()), None)
    m = RX_DT.match(s)
    if not m:
        return (s, None)
    y, mo, d, h, mi, se, off, zone = m.groups()
    wall = f"{y}{mo}{d}T{h}{mi}{se}"
    if off == "Z" and zone is None:
        return (wall + "Z", None)
    if off and zone:
        return (wall, off[:3] + off[4:6])
    return (wall, None)


def same(got, exp):
    m = re.match(r"^(\d{8}T\d{6})([+-]\d{4})$", exp)
    ew, eo = (m.group(1), m.group(2)) if m else (exp, None)
    return got[0] == ew and (eo is None or got[1] == eo)


def key(v):
    return re.sub(r"\D", "", v[:15]).ljust(14, "0")


def case_status(binary, preset, c):
    text, exp = c["recurrence"], c["expected"]
    start_at, truncated = c.get("startAt"), c.get("truncated", False)
    limit = 100000 if start_at else len(exp) + 5
    rc, out = occur(binary, text, limit, preset)
    if c.get("expectedError"):
        return "pass" if rc == 2 else ("accepts" if rc == 0 else f"rc{rc}")
    if rc != 0:
        return "rejected" if rc == 2 else f"rc{rc}"
    got = [norm_out(x) for x in out]
    if start_at:
        got = [g for g in got if key(g[0]) >= key(start_at)]
        exp = [e for e in exp if key(e) >= key(start_at)]
    if truncated:
        ok = len(got) >= len(exp) and all(same(g, e) for g, e in zip(got, exp))
    else:
        ok = len(got) == len(exp) and all(same(g, e) for g, e in zip(got, exp))
    return "pass" if ok else "fail"


def invalid_status(binary, preset, c):
    if c.get("recurrence") is not None:
        text = c["recurrence"]
    else:
        rule = c["rule"]
        m = re.search(r"UNTIL=([0-9T]+Z?)", rule)
        if m and len(m.group(1)) == 8:
            ds = "DTSTART;VALUE=DATE:19970902"
        elif m and not m.group(1).endswith("Z"):
            ds = "DTSTART:19970902T090000"
        else:
            ds = "DTSTART:19970902T090000Z"
        text = ds + "\nRRULE:" + rule
    rc, _ = occur(binary, text, 5, preset)
    return "pass" if rc == 2 else ("accepts" if rc == 0 else f"rc{rc}")


def ref_status(binary, preset, c):
    m = re.match(r"DTSTART:(\S+) RRULE:(\S+)$", c["case"])
    ds = m.group(1).replace("-", "").replace(":", "")
    rule = re.sub(r"UNTIL=([0-9:T-]+)",
                  lambda u: "UNTIL=" + u.group(1).replace("-", "").replace(":", ""), m.group(2))
    exp = [e.replace("-", "").replace(":", "") for e in c["expected"]]
    cb = c["completeBefore"]
    rc, out = occur(binary, f"DTSTART:{ds}\nRRULE:{rule}", len(exp) + 5 if cb is None else 5000, preset)
    if rc != 0:
        return "rejected" if rc == 2 else f"rc{rc}"
    got = [norm_out(x)[0] for x in out]
    if cb:
        cbk = cb.replace("-", "").replace(":", "")
        got = [g for g in got if g < cbk]
    return "pass" if got == exp else "fail"


def bug_status(binary, preset, c):
    rc, out = occur(binary, f"DTSTART:{c['dtstart']}\nRRULE:{c['rule']}", 6, preset)
    if rc != 0:
        return "rejected" if rc == 2 else f"rc{rc}"
    got = [norm_out(x)[0] for x in out]
    return "pass" if got[: len(c["rfc"])] == c["rfc"] and len(got) >= len(c["rfc"]) else "fail"


def jobs_for(root):
    root = Path(root)
    data = root / "tests" / "Corpus" / "data" if (root / "tests").exists() else root
    for f in sorted(glob.glob(str(data / "*" / "cases.json"))):
        src = os.path.basename(os.path.dirname(f))
        d = json.load(open(f))
        if src == "libical-known-bugs":
            for c in d["cases"]:
                yield src, c["id"], bug_status, c
            continue
        for c in d["cases"]:
            yield src, c["id"], case_status, c
    for f in sorted(glob.glob(str(data / "*" / "invalid.json"))):
        src = os.path.basename(os.path.dirname(f)) + "/invalid"
        for c in json.load(open(f))["cases"]:
            yield src, c["id"], invalid_status, c
    ref = root / "tests" / "Reference" / "data" / "naive-snapshot.json"
    if not ref.exists():
        ref = data / "jscalendar-reference" / "naive-snapshot.json"
    if ref.exists():
        for c in json.load(open(ref)):
            yield "jscalendar-reference", f"ref-{c['seed']}", ref_status, c


def main():
    binary, out = sys.argv[1], sys.argv[2]
    roots = sys.argv[3:] or [str(DEFAULT_ROOT)]
    seen, jobs = set(), []
    for r in roots:
        for src, cid, fn, c in jobs_for(r):
            if cid in seen:
                continue
            seen.add(cid)
            jobs.append((src, cid, fn, c))
    results = {}
    with ThreadPoolExecutor(max_workers=8) as ex:
        for preset in PRESETS:
            futs = [(src, cid, ex.submit(fn, binary, preset, c)) for src, cid, fn, c in jobs]
            results[preset] = {cid: (src, f.result()) for src, cid, f in futs}
    json.dump(results, open(out, "w"), indent=0, sort_keys=True)
    sources = sorted({src for src, _, _, _ in jobs})
    print("source".ljust(26) + "cases " + " ".join(p.rjust(10) for p in PRESETS))
    for s in sources + ["TOTAL"]:
        n = sum(1 for src, _, _, _ in jobs if s in (src, "TOTAL"))
        row = [sum(1 for src, st in results[p].values() if s in (src, "TOTAL") and st == "pass")
               for p in PRESETS]
        print(s.ljust(26) + str(n).rjust(5) + " " + " ".join(str(v).rjust(10) for v in row))


if __name__ == "__main__":
    main()

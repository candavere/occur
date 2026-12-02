#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Vendor the permissively licensed shipmonk/rrule corpus sets and freeze
Occur's outcome on each case (round 6).

Copies the MIT, BSD-3-Clause and Apache-2.0 case sets, each with its NOTICE
and licence files, from a shipmonk/rrule checkout at the pinned commit into
crates/occur-icu/tests/corpus/shipmonk/, with shipmonk's own LICENSE.md
(MIT) for its JSCalendar reference snapshot and known-bug list. The MPL-2.0
sets (libical, mozilla, ical.js) are never copied; run them from a scratch
checkout with run.py.

Then writes outcomes.tsv: one row per vendored case with the exact input
Occur is given, how many instances to skip and take, Occur's output (or
`err`), and the round 6 class and reason from triage.py. The Rust test
crates/occur-icu/tests/corpus_shipmonk.rs replays every row through the
library and fails on any difference, so a change in behaviour on any corpus
case must be triaged and re-frozen on purpose.

Usage: freeze.py OCCUR_BIN CORPUS_ROOT TRIAGE_JSON
  (TRIAGE_JSON is triage.py's triage.json for the same OCCUR_BIN)
"""
import glob
import json
import os
import shutil
import sys
from pathlib import Path

OCCUR, CORPUS, TRIAGE = sys.argv[1], Path(sys.argv[2]), sys.argv[3]
HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
OUT = ROOT / "crates" / "occur-icu" / "tests" / "corpus" / "shipmonk"
PIN = "7d02138af277eefe95f8751228997f43efb90184"

# Sources and their licences, as each data/<source>/cases.json states it.
PERMISSIVE = {
    "rfc5545-examples": "BSD-3-Clause",
    "rfc7529-examples": "BSD-3-Clause",
    "sabre": "BSD-3-Clause",
    "rust-rrule": "MIT",
    "ical.net": "MIT",
    "php-rrule": "MIT",
    "dateutil": "Apache-2.0 AND BSD-3-Clause",
    "lib-recur": "Apache-2.0",
    "pycalendar": "Apache-2.0",
}
NOT_VENDORED = {"libical", "mozilla", "ical.js"}  # MPL-2.0

src = open(HERE / "run.py").read().split("jobs = []")[0]
g = {"__name__": "freeze"}
argv = sys.argv
sys.argv = [None, OCCUR, str(CORPUS), os.devnull]
exec(src, g)
sys.argv = argv
occur, key = g["occur"], g["key"]

KNOWN_BUGS = [
    {"id": "libical-bug-" + str(i + 1), "name": n, "dtstart": d, "rule": r, "rfc": e}
    for i, (n, d, r, e) in enumerate(g["BUGS"])
]


def esc(t):
    assert "\t" not in t and "\\n" not in t, t
    return t.replace("\n", "\\n")


def outcome(text, union, limit, start_at=None, cut_before=None, keep=None):
    res = occur(text, limit, union)
    if res["rc"] != 0:
        return 0, 0, "err"
    got = res["out"]
    skip = 0
    if start_at:
        skip = sum(1 for x in got if key(g["norm_out"](x)[0]) < key(start_at))
    rest = got[skip:]
    if cut_before:
        rest = [x for x in rest if g["norm_out"](x)[0] < cut_before]
    if keep is not None:
        rest = rest[:keep]
    return skip, len(rest), "ok:" + ",".join(rest)


def main():
    triage = {(x["source"], x["id"]): x for x in json.load(open(TRIAGE))}
    if OUT.exists():
        shutil.rmtree(OUT)
    OUT.mkdir(parents=True)
    shutil.copy(CORPUS / "LICENSE.md", OUT / "LICENSE-shipmonk-rrule.md")
    rows = []
    for d in sorted((CORPUS / "tests/Corpus/data").iterdir()):
        name = d.name
        if name in NOT_VENDORED:
            continue
        assert name in PERMISSIVE, f"unreviewed source {name}"
        dest = OUT / name
        dest.mkdir()
        for f in sorted(d.iterdir()):
            if f.is_file():
                shutil.copy(f, dest / f.name)
        for kind in ("cases", "invalid"):
            p = d / f"{kind}.json"
            if not p.exists():
                continue
            data = json.load(open(p))
            assert data["license"] == PERMISSIVE[name], (name, data["license"])
            for c in data["cases"]:
                srcname = name if kind == "cases" else name + "/invalid"
                t = triage[(srcname, c["id"])]
                if kind == "cases":
                    text = c["recurrence"]
                    union = sum(1 for l in text.split("\n") if l.startswith("RRULE")) > 1
                    exp = c["expected"]
                    sa = c.get("startAt")
                    limit = 100000 if sa else len(exp) + 5
                    keep = len([e for e in exp if not sa or key(e) >= key(sa)]) + 5
                    skip, take, out = outcome(text, union, limit, start_at=sa, keep=keep)
                else:
                    r = g["invalid_case"](srcname, c)
                    text, union = r["text"], r["text"].count("RRULE") > 1
                    skip, take, out = outcome(text, union, 5)
                rows.append((c["id"], name, PERMISSIVE[name], text, union, skip, take, out, t["category"], t["why"]))
    ref = json.load(open(CORPUS / "tests/Reference/data/naive-snapshot.json"))
    (OUT / "jscalendar-reference").mkdir()
    shutil.copy(CORPUS / "tests/Reference/data/naive-snapshot.json", OUT / "jscalendar-reference" / "naive-snapshot.json")
    for c in ref:
        r = g["ref_case"](c)
        # Scored as run.py scores it: with RSCALE=GREGORIAN added (the snapshot
        # writes SKIP without RSCALE, which RFC 7529 forbids).
        text = r["text"].replace("RRULE:", "RRULE:RSCALE=GREGORIAN;", 1) if "SKIP=" in r["text"] else r["text"]
        cb = c["completeBefore"]
        cbk = cb.replace("-", "").replace(":", "") if cb else None
        n = len(r["exp"]) + 5
        skip, take, out = outcome(text, False, n if cb is None else 5000, cut_before=cbk, keep=n)
        t = triage[("jscalendar-reference", r["id"])]
        rows.append((r["id"], "jscalendar-reference", "MIT", text, False, skip, take, out, t["category"], t["why"]))
    (OUT / "libical-known-bugs").mkdir()
    json.dump(
        {
            "source": f"shipmonk/rrule tests/Differential/LibicalKnownBugsTest.php at {PIN}",
            "license": "MIT",
            "cases": KNOWN_BUGS,
        },
        open(OUT / "libical-known-bugs" / "cases.json", "w"),
        indent=1,
    )
    for b in KNOWN_BUGS:
        text = f"DTSTART:{b['dtstart']}\nRRULE:{b['rule']}"
        skip, take, out = outcome(text, False, 6)
        t = triage[("libical-known-bugs", b["name"])]
        rows.append((b["id"], "libical-known-bugs", "MIT", text, False, skip, take, out, t["category"], t["why"]))
    with open(OUT / "outcomes.tsv", "w", encoding="utf-8", newline="\n") as f:
        f.write(
            f"# Occur's frozen outcome on the vendored shipmonk/rrule corpus (commit {PIN}),\n"
            "# written by tools/shipmonk-corpus/freeze.py. Columns: id, source, licence,\n"
            "# input (content lines, \\n-separated), union (several RRULEs), skip, take,\n"
            "# outcome (ok:instances or err), round 6 class, reason.\n"
        )
        for r in rows:
            f.write("\t".join([r[0], r[1], r[2], esc(r[3]), "1" if r[4] else "0", str(r[5]), str(r[6]), r[7], r[8], r[9]]) + "\n")
    print(f"froze {len(rows)} cases into {OUT.relative_to(ROOT)}")


main()

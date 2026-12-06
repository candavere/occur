#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Language-agnostic runner for the conformance/v1 suite.

The implementation under test is any command that speaks the adapter
protocol in README.md: it reads one JSON request per line on stdin and
writes one JSON response per line on stdout (in any order; responses carry
the request id). The runner starts the command once per preset, sends
every case, compares each answer with the case's expectation, and prints
pass counts per tier, source and preset.

Python standard library only, Python 3.8 or later.

Usage:
  runner.py --impl "python3 conformance/v1/adapters/occur_cli.py --bin target/release/occur"
            [--presets strict,libical,...] [--tier A,B,C] [--source NAME,...]
            [--with-mpl] [--json OUT.json] [--timeout SECONDS]
            [--require A:strict,C:strict]

--require TIER:PRESET makes the run exit 1 when any case of that tier
fails under that preset (the rubric's normative claims). Without it the run
exits 0 once every case was answered, whatever the pass counts.
Exit 2: usage error, a case file that does not match the schema, or an
implementation that did not answer every case.
"""
import argparse
import glob
import json
import os
import re
import shlex
import subprocess
import sys
import threading
from pathlib import Path

HERE = Path(__file__).resolve().parent
DEFAULT_PRESETS = "strict"
KINDS = {"instances", "error"}
ERRORS = {"reject", "limit", "any"}
INSTANCE = re.compile(r"^\d{8}(T\d{6}(Z|[+-]\d{4}(\d\d)?)?)?$")


def fail(msg):
    print(f"runner: {msg}", file=sys.stderr)
    sys.exit(2)


def validate(c, where):
    """The schema.json rules a runner relies on, checked without a JSON
    Schema library."""
    need = ["v", "id", "source", "license", "tier", "input", "expect"]
    for k in need:
        if k not in c:
            fail(f"{where}: missing {k}")
    if c["v"] != 1 or c["tier"] not in ("A", "B", "C"):
        fail(f"{where}: bad v or tier")
    e = c["expect"]
    if e.get("kind") not in KINDS:
        fail(f"{where}: bad expect.kind")
    if e["kind"] == "error" and e.get("error") not in ERRORS:
        fail(f"{where}: bad expect.error")
    if e["kind"] == "instances":
        if not isinstance(e.get("complete"), bool):
            fail(f"{where}: expect.complete must be true or false")
        for v in e["instances"]:
            if not INSTANCE.match(v):
                fail(f"{where}: bad instance {v!r}")
        if e.get("or_error") not in (None, "limit"):
            fail(f"{where}: bad expect.or_error")


def load_cases(with_mpl):
    files = sorted(glob.glob(str(HERE / "cases" / "*.jsonl")))
    if with_mpl:
        files += sorted(glob.glob(str(HERE / ".cache" / "cases" / "*.jsonl")))
    cases, seen = [], set()
    for f in files:
        for n, line in enumerate(open(f, encoding="utf-8"), 1):
            if not line.strip():
                continue
            c = json.loads(line)
            validate(c, f"{os.path.basename(f)}:{n}")
            if c["id"] in seen:
                fail(f"duplicate id {c['id']}")
            seen.add(c["id"])
            cases.append(c)
    return cases


def wall_key(v):
    """Digits of the wall-clock part, padded: comparable across DATE and
    DATE-TIME values."""
    return re.sub(r"\D", "", v[:15]).ljust(14, "0")


def same(got, exp):
    """An expected value without an offset compares the wall clock (and the
    Z of a UTC value); one with an offset must match it exactly."""
    m = re.match(r"^(\d{8}T\d{6})([+-]\d{4,6})$", exp)
    if not m:
        g = re.match(r"^(\d{8}T\d{6})[+-]\d{4,6}$", got)
        return (g.group(1) if g else got) == exp
    return got == exp


def limit_for(e):
    if e["kind"] != "instances":
        return 5
    if e.get("from") or e.get("before") or e.get("through"):
        return 100000 if e.get("from") else 5000
    return len(e["instances"]) + 5


def judge(case, resp):
    e = case["expect"]
    st = resp.get("status")
    if st == "unsupported":
        return "unsupported"
    if e["kind"] == "error":
        if st != "error":
            return "accepts" if st == "ok" else "fail"
        return "pass" if e["error"] == "any" or resp.get("error") == e["error"] else "wrong-error"
    if st == "error":
        if e.get("or_error") and resp.get("error") == e["or_error"]:
            return "pass"
        return "rejected" if resp.get("error") == "reject" else "error"
    if st != "ok":
        return "fail"
    got = list(resp.get("instances") or [])
    exp = list(e["instances"])
    if e.get("from"):
        k = wall_key(e["from"])
        got = [g for g in got if wall_key(g) >= k]
        exp = [x for x in exp if wall_key(x) >= k]
    if e.get("before"):
        k = wall_key(e["before"])
        got = [g for g in got if wall_key(g) < k]
    if e.get("through"):
        k = wall_key(e["through"])
        got = [g for g in got if wall_key(g) <= k]
    if e["complete"]:
        ok = len(got) == len(exp)
    else:
        ok = len(got) >= len(exp)
    return "pass" if ok and all(same(g, x) for g, x in zip(got, exp)) else "fail"


def run_preset(impl, preset, cases, timeout):
    proc = subprocess.Popen(shlex.split(impl), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.PIPE, text=True, encoding="utf-8")

    def feed():
        try:
            for c in cases:
                req = {"id": c["id"], "input": c["input"], "preset": preset,
                       "limit": limit_for(c["expect"])}
                proc.stdin.write(json.dumps(req) + "\n")
            proc.stdin.close()
        except BrokenPipeError:
            pass

    t = threading.Thread(target=feed, daemon=True)
    t.start()
    answers = {}
    timer = threading.Timer(timeout, proc.kill)
    timer.start()
    try:
        for line in proc.stdout:
            if line.strip():
                r = json.loads(line)
                answers[r["id"]] = r
    finally:
        timer.cancel()
    proc.wait()
    err = proc.stderr.read()
    missing = [c["id"] for c in cases if c["id"] not in answers]
    if missing:
        fail(f"preset {preset}: the implementation answered {len(answers)} of {len(cases)} cases "
             f"(first missing {missing[0]}; exit {proc.returncode}; stderr: {err.strip()[:300]})")
    return answers


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--impl", required=True, help="adapter command (README.md, 'Adapter protocol')")
    ap.add_argument("--presets", default=DEFAULT_PRESETS)
    ap.add_argument("--tier", default="A,B,C")
    ap.add_argument("--source", default="")
    ap.add_argument("--with-mpl", action="store_true", help="add the MPL-2.0 sets fetched by fetch_mpl.py")
    ap.add_argument("--json", help="write every case's status here")
    ap.add_argument("--timeout", type=float, default=3600, help="seconds for one preset's whole run")
    ap.add_argument("--require", default="", help="TIER:PRESET pairs that must pass every case")
    a = ap.parse_args()
    tiers = set(a.tier.split(","))
    sources = set(filter(None, a.source.split(",")))
    cases = [c for c in load_cases(a.with_mpl)
             if c["tier"] in tiers and (not sources or c["source"] in sources)]
    if not cases:
        fail("no cases selected")
    presets = a.presets.split(",")
    status = {}
    for p in presets:
        answers = run_preset(a.impl, p, cases, a.timeout)
        status[p] = {c["id"]: judge(c, answers[c["id"]]) for c in cases}

    groups = sorted({(c["tier"], c["source"]) for c in cases})
    w = max(len(s) for _, s in groups) + 6
    print("conformance/v1: %d cases; implementation: %s" % (len(cases), a.impl))
    print("tier source".ljust(w) + "cases " + " ".join(p.rjust(10) for p in presets))
    rows = [(t, s) for t, s in groups] + [(t, None) for t in sorted(tiers) if any(c["tier"] == t for c in cases)]
    for t, s in rows + [(None, None)]:
        sel = [c for c in cases if (t is None or c["tier"] == t) and (s is None or c["source"] == s)]
        label = (t or "ALL") + " " + (s or ("TOTAL" if t else ""))
        print(label.ljust(w) + str(len(sel)).rjust(5) + " "
              + " ".join(str(sum(status[p][c["id"]] == "pass" for c in sel)).rjust(10) for p in presets))
    if a.json:
        out = {p: {c["id"]: {"tier": c["tier"], "source": c["source"], "status": status[p][c["id"]]}
                   for c in cases} for p in presets}
        Path(a.json).write_text(json.dumps(out, indent=0, sort_keys=True) + "\n", encoding="utf-8")
    bad = []
    for req in filter(None, a.require.split(",")):
        t, p = req.split(":")
        if p not in status:
            fail(f"--require {req}: preset {p} was not run")
        bad += [f"{t}:{p} {c['id']} {status[p][c['id']]}" for c in cases
                if c["tier"] == t and status[p][c["id"]] != "pass"]
    if bad:
        print("required cases that did not pass:\n  " + "\n  ".join(bad))
        sys.exit(1)


if __name__ == "__main__":
    main()

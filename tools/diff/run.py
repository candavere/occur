#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Differential harnesses (spec section 5): seeded random zoned, DST, RDATE,
EXDATE, UNTIL and BYSETPOS cases (gen.py) run through Occur and through
other implementations, each compared under the Compat preset that emulates
it. Every disagreement is classified against docs/incompatibilities.md by a
check on the outputs; one that no check explains is reported as
unclassified, never dropped.

Implementations (each optional; a missing one is reported with the reason):
  dateutil        python-dateutil (pip), preset dateutil
  rrule.js        rrule (npm), preset rrule-js
  rrule-temporal  rrule-temporal (npm); no preset emulates it, so strict
  rust-rrule      the rrule crate (tools/diff/rust-rrule), preset rust-rrule
  libical         libical (C, tools/diff/adapters/libical_set.c), preset libical
  rfc8984         Occur's own RFC 8984 codec: --to-jscal, --from-jscal, then
                  the rewritten set under the rfc8984 preset (RFC 8984 reads
                  `until` as a local time) against the original under strict

With --occur-wasm, Occur's side is the WebAssembly build instead
(adapters/occur_wasm_adapter.mjs, crates/occur-wasm; 0.2.0), and every answer it gives is also compared with the CLI's for the same
case and preset: the run exits 1 if any differs.

Usage: run.py --occur BIN [--seed N] [--cases N] [--only a,b]
              [--node-modules DIR] [--pythonpath DIR] [--rust-rrule BIN]
              [--libical BIN] [--json OUT] [--occur-wasm]
"""
import argparse
import datetime as dt
import json
import os
import random
import shlex
import subprocess
import sys
from pathlib import Path
from zoneinfo import ZoneInfo

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
sys.path.insert(0, str(HERE))
import gen  # noqa: E402

DOC = "docs/incompatibilities.md"
CLASSES = {
    "dtstart": f"{DOC}#dtstart-is-always-the-first-instance (rrule-temporal: checked, Occur under DtstartPolicy::OnlyIfMatching, the dateutil preset, gives its answer)",
    "dst": "heuristic, not a check on the outputs: the first difference is within about a day of a UTC offset change; tools/diff/README.md describes what these cases were on inspection",
    "setpos-first-period": f"{DOC}#what-the-presets-do-not-emulate (SetPosPolicy: BYSETPOS counted from DTSTART on in the first period; checked: the extra instances are in DTSTART's first period and the rest equals Occur's list)",
    "duplicate": f"{DOC}#what-the-presets-do-not-emulate (DuplicatePreGap)",
    "rdate-duplicate": f"{DOC}#differential-harnesses-toolsdiff (an RDATE equal to an RRULE instance returned twice; checked: the repeated instant is an RDATE value)",
    "libical-bysetpos": f"{DOC}#the-shipmonkrrule-corpus (libical bug list: BYSETPOS beyond a DAILY or HOURLY period; by rule shape, with Occur's list contained in libical's)",
    "libical-weekly-bysetpos": f"{DOC}#differential-harnesses-toolsdiff (BYSETPOS with FREQ=WEEKLY, seen with libical 3.0.20; not observed with libical 4.0.9; checked: every Occur instance up to libical's last one is in libical's list)",
    "libical-gap-shift": f"{DOC}#differential-harnesses-toolsdiff (libical moves an instance's wall clock forward by the zone's DST gap where RFC 5545 gives the plain time; checked on wall clocks: same dates, each differing time later by exactly 30 or 60 minutes)",
    "rrulejs-until": f"{DOC}#differential-harnesses-toolsdiff (rrule.js compares a UTC UNTIL with the wall clock of a TZID DTSTART; checked: Occur's set without UNTIL, cut at UNTIL's digits read as wall clock, plus the RDATEs, gives rrule.js's answer)",
    "rfc8984-inference": f"{DOC}#missing-month-or-weekday-rfc-8984-against-adr-0024 (checked: the original set under the rfc8984 preset gives the round trip's answer)",
    "unclassified": "no documented reason found; listed case by case",
}


def adapter(cmd, cases, env=None, timeout=900):
    """Run a line-protocol adapter over all cases; answers by id."""
    p = subprocess.run(cmd, input="".join(json.dumps(c) + "\n" for c in cases), capture_output=True,
                       text=True, timeout=timeout, env=env)
    out = {}
    for line in p.stdout.splitlines():
        if line.strip():
            r = json.loads(line)
            out[r["id"]] = r
    missing = [c["id"] for c in cases if c["id"] not in out]
    if missing:
        raise RuntimeError(f"{cmd[0]}: no answer for {len(missing)} cases (exit {p.returncode}): {p.stderr[-400:]}")
    return out


# Set by --occur-wasm: answers from the WebAssembly build, and how many of
# them matched the CLI's, per preset.
WASM = {"on": False, "checked": 0, "same": 0, "differ": []}


def occur_cli(binary, cases, preset):
    reqs = [dict(c, preset=preset) for c in cases]
    return adapter([sys.executable, str(ROOT / "conformance/v1/adapters/occur_cli.py"), "--bin", binary,
                    "--jobs", "4"], reqs)


def occur(binary, cases, preset):
    if not WASM["on"]:
        return occur_cli(binary, cases, preset)
    reqs = [dict(c, preset=preset) for c in cases]
    ours = adapter(["node", str(HERE / "adapters/occur_wasm_adapter.mjs")], reqs)
    cli = occur_cli(binary, cases, preset)
    for c in cases:
        a, b = ours[c["id"]], cli[c["id"]]
        WASM["checked"] += 1
        same = a["status"] == b["status"] and (
            a.get("instances") == b.get("instances") if a["status"] == "ok" else a.get("error") == b.get("error"))
        if same:
            WASM["same"] += 1
        else:
            WASM["differ"].append(f"{c['id']} ({preset})")
    return ours


def libical(binary, cases):
    out = {}
    for c in cases:
        tzid, start, rule, extra = "-", None, None, []
        for line in c["input"].split("\n"):
            name, val = line.split(":", 1)
            if name.startswith("DTSTART"):
                if "TZID=" in name:
                    tzid = name.split("TZID=")[1]
                elif val.endswith("Z"):
                    tzid = "UTC"
                start = val
            elif name == "RRULE":
                rule = val
            elif name.startswith("RDATE"):
                extra.append("R:" + val)
            elif name.startswith("EXDATE"):
                extra.append("X:" + val)
        try:
            p = subprocess.run([binary, tzid, start, rule, str(c["limit"])] + extra, capture_output=True,
                               text=True, timeout=30)
        except subprocess.TimeoutExpired:
            # Counted with the other implementation's rejects and listed.
            out[c["id"]] = {"status": "error", "error": "timeout", "message": "libical: over 30 s"}
            continue
        if p.returncode != 0:
            out[c["id"]] = {"status": "error", "error": "reject", "message": p.stderr.strip()}
            continue
        inst = []
        for line in p.stdout.splitlines():
            secs, wall = line.split()
            if tzid == "-":
                inst.append(wall)
            elif tzid == "UTC":
                inst.append(wall + "Z")
            else:
                w = dt.datetime.strptime(wall, "%Y%m%dT%H%M%S").replace(tzinfo=dt.timezone.utc)
                off = int(w.timestamp()) - int(secs)
                sign = "-" if off < 0 else "+"
                off = abs(off)
                inst.append(wall + "%s%02d%02d" % (sign, off // 3600, (off % 3600) // 60))
        out[c["id"]] = {"status": "ok", "instances": inst}
    return out


def rfc8984(binary, cases):
    """Round trip each RRULE through Occur's RFC 8984 codec, then expand the
    rewritten set with the same DTSTART, RDATE and EXDATE lines."""
    out = {}
    rewritten = []
    for c in cases:
        lines = c["input"].split("\n")
        ds = next(l for l in lines if l.startswith("DTSTART"))
        rr = next(l for l in lines if l.startswith("RRULE:"))
        p = subprocess.run([binary, "--to-jscal", ds + "\n" + rr], capture_output=True, text=True, timeout=60)
        if p.returncode != 0:
            out[c["id"]] = {"status": "error", "error": "reject", "message": "to-jscal: " + p.stderr.strip()}
            continue
        q = subprocess.run([binary, "--from-jscal", p.stdout.strip()], capture_output=True, text=True, timeout=60)
        if q.returncode != 0:
            out[c["id"]] = {"status": "error", "error": "reject", "message": "from-jscal: " + q.stderr.strip()}
            continue
        rule = q.stdout.strip()
        rule = rule if rule.startswith("RRULE:") else "RRULE:" + rule
        rewritten.append(dict(c, input="\n".join(rule if l.startswith("RRULE:") else l for l in lines),
                              jscal=p.stdout.strip()))
    if rewritten:
        for k, v in occur(binary, [{"id": c["id"], "input": c["input"], "limit": c["limit"]} for c in rewritten],
                          "rfc8984").items():
            out[k] = v
    return out


def utc_or_wall(v):
    """(kind, value): an instant in UNIX seconds when the value has an offset
    or Z, else the wall clock string."""
    if v.endswith("Z"):
        w = dt.datetime.strptime(v[:15], "%Y%m%dT%H%M%S").replace(tzinfo=dt.timezone.utc)
        return ("abs", int(w.timestamp()))
    if len(v) >= 20 and v[15] in "+-":
        w = dt.datetime.strptime(v[:15], "%Y%m%dT%H%M%S").replace(tzinfo=dt.timezone.utc)
        sign = -1 if v[15] == "-" else 1
        hh, mm = int(v[16:18]), int(v[18:20])
        ss = int(v[20:22]) if len(v) >= 22 else 0
        return ("abs", int(w.timestamp()) - sign * (hh * 3600 + mm * 60 + ss))
    return ("wall", v[:15])


def same(a, b, wall_only):
    if wall_only:
        return a[:15] == b[:15]
    ka, kb = utc_or_wall(a), utc_or_wall(b)
    if ka[0] == kb[0] == "abs":
        return ka[1] == kb[1]
    return a[:15] == b[:15]


def lists_equal(a, b, wall_only):
    return len(a) == len(b) and all(same(x, y, wall_only) for x, y in zip(a, b))


def zone_of(text):
    ds = text.split("\n")[0]
    return ds.split("TZID=")[1].split(":")[0] if "TZID=" in ds else None


def near_transition(zone, v):
    """Whether the wall-clock value is within a day of an offset change."""
    if not zone:
        return False
    z = ZoneInfo(zone)
    w = dt.datetime.strptime(v[:15], "%Y%m%dT%H%M%S")
    offs = {(w + dt.timedelta(hours=h)).replace(tzinfo=z).utcoffset() for h in range(-30, 31, 3)}
    return len(offs) > 1


def without_until(case):
    """The case with UNTIL dropped from its RRULE and its RDATE lines dropped
    (for the rrule.js UNTIL check), or None when it has no UTC UNTIL with a
    TZID DTSTART."""
    lines = case["input"].split("\n")
    rule = next(l for l in lines if l.startswith("RRULE:"))
    parts = rule[6:].split(";")
    until = next((p for p in parts if p.startswith("UNTIL=")), None)
    if not zone_of(case["input"]) or not until or not until.endswith("Z"):
        return None
    rule = "RRULE:" + ";".join(p for p in parts if not p.startswith("UNTIL="))
    keep = [rule if l.startswith("RRULE:") else l for l in lines if not l.startswith("RDATE")]
    return {"id": case["id"], "input": "\n".join(keep), "limit": 400}


def rrulejs_until(case, unbounded):
    """rrule.js's reading of a UTC UNTIL with a TZID DTSTART, built from
    Occur's own answer: the rule's instances whose wall clock is not after
    UNTIL's digits, plus the RDATE values not excluded, as sorted instants."""
    lines = case["input"].split("\n")
    zone = ZoneInfo(zone_of(case["input"]))
    until = next(p for p in next(l for l in lines if l.startswith("RRULE:"))[6:].split(";")
                 if p.startswith("UNTIL="))[6:21]
    keys = {utc_or_wall(v) for v in unbounded if v[:15] <= until}
    ex = {l.split(":", 1)[1] for l in lines if l.startswith("EXDATE")}
    for l in lines:
        if l.startswith("RDATE") and l.split(":", 1)[1] not in ex:
            w = dt.datetime.strptime(l.split(":", 1)[1][:15], "%Y%m%dT%H%M%S").replace(tzinfo=zone)
            keys.add(("abs", int(w.timestamp())))
    return sorted(keys)[: case["limit"]]


def rdate_keys(case):
    """The RDATE values of a case as utc_or_wall keys."""
    zone = zone_of(case["input"])
    out = set()
    for l in case["input"].split("\n"):
        if not l.startswith("RDATE"):
            continue
        v = l.split(":", 1)[1]
        if zone:
            w = dt.datetime.strptime(v[:15], "%Y%m%dT%H%M%S").replace(tzinfo=ZoneInfo(zone))
            out.add(("abs", int(w.timestamp())))
        else:
            # A floating value, matched as a wall clock and (for adapters
            # run with TZ=UTC, such as rust-rrule) as UTC.
            out.add(utc_or_wall(v))
            out.add(utc_or_wall(v[:15] + "Z"))
    return out


def first_period_extra(case, rule, o, x, wall_only):
    """Whether x is Occur's list plus instances in DTSTART's first period
    (python-dateutil and its ports select BYSETPOS from DTSTART on there)."""
    ok = {utc_or_wall(v) for v in o}
    extra = [v for v in x if utc_or_wall(v) not in ok]
    rest = [v for v in x if utc_or_wall(v) in ok]
    if not extra or not lists_equal(rest, o[: len(rest)], wall_only):
        return False
    ds = case["input"].split("\n")[0].split(":", 1)[1][:15]
    d0 = dt.datetime.strptime(ds, "%Y%m%dT%H%M%S")
    zone = zone_of(case["input"])
    for v in extra:
        k = utc_or_wall(v)
        if k[0] == "abs" and zone:
            w = dt.datetime.fromtimestamp(k[1], ZoneInfo(zone)).replace(tzinfo=None)
        else:
            w = dt.datetime.strptime(v[:15], "%Y%m%dT%H%M%S")
        if "FREQ=WEEKLY" in rule:
            if not dt.timedelta(0) <= w - d0 < dt.timedelta(days=7):
                return False
        elif "FREQ=MONTHLY" in rule:
            if (w.year, w.month) != (d0.year, d0.month):
                return False
        elif "FREQ=YEARLY" in rule:
            if w.year != d0.year:
                return False
        else:
            return False
    return True


def gap_shift(o, x):
    """Same dates; every differing wall clock in x is 30 or 60 minutes after
    Occur's."""
    moved = 0
    for a, b in zip(o, x):
        if a[:8] != b[:8]:
            return False
        wa = dt.datetime.strptime(a[:15], "%Y%m%dT%H%M%S")
        wb = dt.datetime.strptime(b[:15], "%Y%m%dT%H%M%S")
        if wa != wb:
            if wb - wa not in (dt.timedelta(minutes=30), dt.timedelta(hours=1)):
                return False
            moved += 1
    return moved > 0


def classify(case, o, x, wall_only, extra=None):
    alt = (extra or {}).get("alt")
    name = (extra or {}).get("name")
    if name == "libical":
        rule = next(l for l in case["input"].split("\n") if l.startswith("RRULE:"))
        if "FREQ=WEEKLY" in rule and "BYSETPOS" in rule and x:
            xs = {utc_or_wall(v) for v in x}
            last = max(xs)
            if all(utc_or_wall(v) in xs for v in o if utc_or_wall(v) <= last):
                return "libical-weekly-bysetpos"
        if zone_of(case["input"]) and len(o) == len(x) and gap_shift(o, x):
            return "libical-gap-shift"
    # rrule-temporal: Occur under OnlyIfMatching (the dateutil preset, which
    # is strict plus that policy for valid input) gives its answer.
    if (extra or {}).get("name") == "rrule-temporal" and alt is not None and alt.get("status") == "ok" \
            and lists_equal(alt["instances"], x, wall_only):
        return "dtstart"
    # DTSTART policy: the other implementation omits a DTSTART that does
    # not match the rule (Occur always yields it first, ADR-0009).
    if o and lists_equal(o[1:], x[: len(o) - 1], wall_only) and (len(x) in (len(o) - 1, len(o))):
        return "dtstart"
    # The same gap instant returned twice by the other implementation.
    keys = [utc_or_wall(v) for v in x]
    if len(keys) != len(set(keys)):
        dedup = []
        for v, k in zip(x, keys):
            if not dedup or utc_or_wall(dedup[-1]) != k:
                dedup.append(v)
        if lists_equal(o[: len(dedup)], dedup, wall_only) or lists_equal(o, dedup[: len(o)], wall_only):
            seen, rep = set(), set()
            for k in keys:
                (rep if k in seen else seen).add(k)
            return "rdate-duplicate" if rep <= rdate_keys(case) else "duplicate"
    rule = next(l for l in case["input"].split("\n") if l.startswith("RRULE:"))
    if "BYSETPOS" in rule and first_period_extra(case, rule, o, x, wall_only):
        return "setpos-first-period"
    if (extra or {}).get("name") == "libical" and "BYSETPOS" in rule and \
            ("FREQ=DAILY" in rule or "FREQ=HOURLY" in rule):
        xs = {utc_or_wall(v) for v in x}
        if all(utc_or_wall(v) in xs for v in o):
            return "libical-bysetpos"
    if (extra or {}).get("name") == "rrule.js":
        if alt is not None and alt.get("status") == "ok" and rrulejs_until(case, alt["instances"]) == \
                [utc_or_wall(v) for v in x]:
            return "rrulejs-until"
    elif alt is not None and alt.get("status") == "ok" and lists_equal(alt["instances"], x, wall_only):
        return "rfc8984-inference"
    first = next((i for i, (a, b) in enumerate(zip(o, x)) if not same(a, b, wall_only)), min(len(o), len(x)))
    zone = zone_of(case["input"])
    probe = (o[first] if first < len(o) else x[first] if first < len(x) else None)
    if probe and near_transition(zone, probe):
        return "dst"
    return "unclassified"


def compare(name, cases, theirs, ours, wall_only, alt=None):
    res = {"cases": len(cases), "rdate_out_of_order": sum(1 for v in theirs.values() if v.get("rdate_out_of_order")),
           "agree": 0, "both_reject": 0, "occur_reject": 0, "other_reject": 0,
           "differ": {k: 0 for k in CLASSES}, "ids": {k: [] for k in CLASSES},
           "unclassified_ids": []}
    for c in cases:
        a, b = ours[c["id"]], theirs.get(c["id"], {"status": "error", "error": "missing"})
        if a["status"] != "ok" and b["status"] != "ok":
            res["both_reject"] += 1
        elif a["status"] != "ok":
            res["occur_reject"] += 1
        elif b["status"] != "ok":
            res["other_reject"] += 1
            res.setdefault("other_reject_ids", {})[c["id"]] = b.get("message", b.get("error", ""))[:200]
        elif lists_equal(a["instances"], b["instances"], wall_only):
            res["agree"] += 1
        else:
            k = classify(c, a["instances"], b["instances"], wall_only,
                         {"name": name, "alt": (alt or {}).get(c["id"])})
            res["differ"][k] += 1
            res["ids"][k].append(c["id"])
            if k == "unclassified":
                res["unclassified_ids"].append(c["id"])
    return res


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--occur", required=True)
    ap.add_argument("--seed", type=int, default=5)
    ap.add_argument("--cases", type=int, default=300)
    ap.add_argument("--only", default="dateutil,rrule.js,rrule-temporal,rust-rrule,libical,rfc8984")
    ap.add_argument("--node-modules")
    ap.add_argument("--pythonpath")
    ap.add_argument("--rust-rrule")
    ap.add_argument("--libical")
    ap.add_argument("--json")
    ap.add_argument("--occur-wasm", action="store_true",
                    help="Occur's answers from the WebAssembly build (crates/occur-wasm), checked against the CLI's")
    a = ap.parse_args()
    WASM["on"] = a.occur_wasm
    r = random.Random(a.seed)
    cases = [gen.case(r, i) for i in range(a.cases)]
    report, details = [], {}
    for name in a.only.split(","):
        try:
            env = dict(os.environ)
            if name == "dateutil":
                if not a.pythonpath:
                    raise RuntimeError("not installed (--pythonpath not given)")
                env["PYTHONPATH"] = a.pythonpath
                theirs = adapter([sys.executable, str(HERE / "adapters/dateutil_adapter.py")], cases, env)
                preset, wall_only = "dateutil", False
            elif name in ("rrule.js", "rrule-temporal"):
                if not a.node_modules:
                    raise RuntimeError("not installed (--node-modules not given)")
                env["NODE_PATH"] = a.node_modules
                script = "rrulejs_adapter.cjs" if name == "rrule.js" else "rrule_temporal_adapter.cjs"
                theirs = adapter(["node", str(HERE / "adapters" / script)], cases, env)
                preset, wall_only = ("rrule-js", False) if name == "rrule.js" else ("strict", False)
            elif name == "rust-rrule":
                if not a.rust_rrule:
                    raise RuntimeError("not built (--rust-rrule not given)")
                env["TZ"] = "UTC"
                theirs = adapter([a.rust_rrule], cases, env)
                preset, wall_only = "rust-rrule", False
            elif name == "libical":
                if not a.libical:
                    raise RuntimeError("not built (--libical not given)")
                theirs = libical(a.libical, cases)
                preset, wall_only = "libical", False
            elif name == "rfc8984":
                theirs = rfc8984(a.occur, cases)
                preset, wall_only = "strict", False
            else:
                raise RuntimeError("unknown implementation")
        except (RuntimeError, OSError, subprocess.SubprocessError) as e:
            report.append(f"{name}: not run: {e}")
            continue
        ours = occur(a.occur, cases, preset)
        # RFC 8984: the original set under the rfc8984 preset, to tell the
        # preset's documented inference apart from a codec difference.
        alt = occur(a.occur, cases, "rfc8984") if name == "rfc8984" else None
        if name == "rrule-temporal":
            alt = occur(a.occur, cases, "dateutil")
        # rrule.js: Occur's set without UNTIL and RDATE, for its UNTIL check.
        if name == "rrule.js":
            nou = [w for w in (without_until(c) for c in cases) if w]
            alt = occur(a.occur, nou, preset) if nou else {}
        res = compare(name, cases, theirs, ours, wall_only, alt)
        details[name] = {"preset": preset, "wall_only": wall_only, **res,
                         "examples": {cid: {"input": next(c["input"] for c in cases if c["id"] == cid),
                                            "occur": ours[cid].get("instances"),
                                            "other": theirs[cid].get("instances")}
                                      for cid in [i for ids in res["ids"].values() for i in ids]}}
        d = res["differ"]
        report.append(
            f"{name} (Occur preset {preset}{', wall clock only' if wall_only else ''}): {res['cases']} cases, "
            f"{res['agree']} agree, {sum(d.values())} differ "
            "(" + ", ".join(f"{k} {v}" for k, v in d.items()) + "), "
            f"{res['both_reject']} both reject, {res['occur_reject']} Occur rejects, {res['other_reject']} other rejects")
        if res["rdate_out_of_order"]:
            report.append(f"  {res['rdate_out_of_order']} cases: the raw iterator order had an RDATE out of order "
                          "(sorted by the adapter; docs/incompatibilities.md#differential-harnesses-toolsdiff)")
        for k, ids in res["ids"].items():
            if ids:
                report.append(f"  {k}: " + " ".join(ids))
    print(f"differential: seed {a.seed}, {a.cases} cases (tools/diff/gen.py)")
    print("classes: " + "; ".join(f"{k} = {v}" for k, v in CLASSES.items()))
    print("\n".join(report))
    if WASM["on"]:
        print(f"occur-wasm vs occur CLI: {WASM['checked']} answers compared, {WASM['same']} identical"
              + (", differ: " + " ".join(WASM["differ"]) if WASM["differ"] else ""))
    if a.json:
        Path(a.json).write_text(json.dumps(details, indent=1) + "\n")
    if WASM["differ"]:
        sys.exit(1)


if __name__ == "__main__":
    main()

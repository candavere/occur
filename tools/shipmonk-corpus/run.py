#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Run the occur CLI over the shipmonk/rrule test corpus (round 6; pinned at
# shipmonk/rrule commit 7d02138af277eefe95f8751228997f43efb90184) and record
# every case's raw result. The corpus is not run from this repository's copy
# alone: the MPL-2.0 sets (libical, mozilla, ical.js) are not vendored, so
# point CORPUS_ROOT at a checkout of shipmonk/rrule at that commit.
# Usage: run.py OCCUR_BIN CORPUS_ROOT OUT_JSON
import json, glob, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

OCCUR, ROOT, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
TIMEOUT = 30

def occur(text, limit, union=False, extra=()):
    args = [OCCUR, "--limit", str(limit)] + (["--union"] if union else []) + list(extra)
    try:
        p = subprocess.run(args, input=text.encode(), capture_output=True, timeout=TIMEOUT)
    except subprocess.TimeoutExpired:
        return {"rc": "timeout", "out": [], "err": ""}
    return {"rc": p.returncode, "out": p.stdout.decode().split("\n")[:-1] if p.stdout else [],
            "err": p.stderr.decode().strip()}

RX_DATE = re.compile(r"^(\d{4})-(\d\d)-(\d\d)$")
RX_DT = re.compile(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})T([0-9]{2}):([0-9]{2}):([0-9]{2})(Z|[+-][0-9]{2}:[0-9]{2}(?::[0-9]{2})?)?(?:\[(.+)\])?$")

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

def split_exp(e):
    m = re.match(r"^(\d{8}T\d{6})([+-]\d{4})$", e)
    return (m.group(1), m.group(2)) if m else (e, None)

def same(got, exp):
    gw, go = got
    ew, eo = split_exp(exp)
    if gw != ew:
        return False
    return eo is None or go == eo

def key(v):
    d = re.sub(r"\D", "", v[:15])
    return d.ljust(14, "0")

def match_list(got, exp, truncated):
    if truncated:
        return len(got) >= len(exp) and all(same(g, e) for g, e in zip(got, exp))
    return len(got) == len(exp) and all(same(g, e) for g, e in zip(got, exp))

def lenient_until(text):
    """Sources compare a UTC UNTIL against a floating DTSTART as if DTSTART were UTC: drop the Z."""
    lines = text.split("\n")
    dt = next((l for l in lines if l.startswith("DTSTART")), "")
    v = dt.split(":", 1)[1] if ":" in dt else ""
    if "TZID" in dt or v.endswith("Z") or "VALUE=DATE" in dt and len(v) == 8:
        if "VALUE=DATE" in dt or len(v) == 8:
            # DATE start with a DATE-TIME UNTIL: keep the date part
            return "\n".join(re.sub(r"UNTIL=(\d{8})T\d{6}Z?", r"UNTIL=\1", l) if l.startswith(("RRULE", "EXRULE")) else l for l in lines)
        return None
    return "\n".join(re.sub(r"(UNTIL=\d{8}T\d{6})Z", r"\1", l) if l.startswith(("RRULE", "EXRULE")) else l for l in lines)

def only_if_matching(text, exp, truncated, start_at, union):
    """Emulate the source's OnlyIfMatching policy on top of Occur's RFC behaviour (DTSTART always first,
    and counted by COUNT): add 1 to COUNT, then drop DTSTART if the source's list does not contain it."""
    t2 = re.sub(r"COUNT=(\d+)", lambda m: f"COUNT={int(m.group(1)) + 1}", text)
    limit = 100000 if start_at else len(exp) + 6
    res = occur(t2, limit, union)
    if res["rc"] != 0:
        return False
    got = [norm_out(x) for x in res["out"]]
    if got and not any(same(got[0], e) for e in exp):
        got = got[1:]
    e = exp
    if start_at:
        got = [g for g in got if key(g[0]) >= key(start_at)]
        e = [x for x in exp if key(x) >= key(start_at)]
    return match_list(got, e, truncated)

def run_case(src, policy, c):
    text = c["recurrence"]
    exp = c["expected"]
    start_at = c.get("startAt")
    truncated = c.get("truncated", False)
    notes = c.get("notes") or {}
    union = sum(1 for l in text.split("\n") if l.startswith("RRULE")) > 1
    pol = c.get("dtStartPolicy") or policy
    r = {"id": c["id"], "source": src, "policy": pol, "notes": notes, "union": union,
         "expectedError": c.get("expectedError"), "truncated": truncated, "startAt": start_at}
    limit = 100000 if start_at else len(exp) + 5
    res = occur(text, limit, union)
    r["rc"] = res["rc"]; r["err"] = res["err"]
    got = [norm_out(x) for x in res["out"]]
    r["got"] = [g[0] + (g[1] or "") for g in got[: len(exp) + 5]]
    if c.get("expectedError"):
        r["status"] = "pass" if res["rc"] == 2 else ("accepts_invalid" if res["rc"] == 0 else f"rc_{res['rc']}")
        return r
    if res["rc"] != 0:
        r["status"] = "rejected" if res["rc"] == 2 else ("budget" if res["rc"] == 3 else f"rc_{res['rc']}")
        if res["rc"] == 2 and "does not match DTSTART kind" in res["err"]:
            t2 = lenient_until(text)
            if t2:
                res2 = occur(t2, limit, union)
                g2 = [norm_out(x) for x in res2["out"]]
                if start_at:
                    g2 = [g for g in g2 if key(g[0]) >= key(start_at)]
                e2 = [e for e in exp if not start_at or key(e) >= key(start_at)]
                r["lenient_rc"] = res2["rc"]
                r["lenient_match"] = res2["rc"] == 0 and match_list(g2, e2, truncated)
                if res2["rc"] == 0 and not r["lenient_match"] and pol == "OnlyIfMatching" and only_if_matching(t2, exp, truncated, start_at, union):
                    r["lenient_match"] = "dtstart_only"
                r["lenient_got"] = [g[0] + (g[1] or "") for g in g2[: len(e2) + 5]]
        return r
    if start_at:
        got = [g for g in got if key(g[0]) >= key(start_at)]
        exp = [e for e in exp if key(e) >= key(start_at)]
    if match_list(got, exp, truncated):
        r["status"] = "pass"
    elif pol == "OnlyIfMatching" and only_if_matching(text, exp, truncated, start_at, union):
        r["status"] = "dtstart_policy"
    else:
        r["status"] = "mismatch"
    r["got_cmp"] = [g[0] + (g[1] or "") for g in got[: len(exp) + 5]]
    r["exp_cmp"] = exp
    return r

def invalid_case(src, c):
    r = {"id": c["id"], "source": src, "notes": c.get("notes") or {}, "expectedError": c.get("expectedError")}
    if "recurrence" in c and c["recurrence"] is not None:
        text = c["recurrence"]; r["wrapped"] = False
    else:
        rule = c["rule"]
        m = re.search(r"UNTIL=([0-9T]+Z?)", rule)
        if m and len(m.group(1)) == 8:
            ds = "DTSTART;VALUE=DATE:19970902"
        elif m and not m.group(1).endswith("Z"):
            ds = "DTSTART:19970902T090000"
        else:
            ds = "DTSTART:19970902T090000Z"
        text = ds + "\nRRULE:" + rule; r["wrapped"] = ds
    r["text"] = text
    res = occur(text, 5, union=text.count("RRULE") > 1)
    r["rc"] = res["rc"]; r["err"] = res["err"]; r["got"] = res["out"][:5]
    r["status"] = "pass" if res["rc"] == 2 else ("accepts_invalid" if res["rc"] == 0 else f"rc_{res['rc']}")
    return r

def ref_case(c):
    # JSCalendar NaiveExpander snapshot: floating start, DTSTART counts; "Y-m-dTH:i:s"
    m = re.match(r"DTSTART:(\S+) RRULE:(\S+)$", c["case"])
    ds = m.group(1).replace("-", "").replace(":", "")
    rule = re.sub(r"UNTIL=([0-9:T-]+)", lambda u: "UNTIL=" + u.group(1).replace("-", "").replace(":", ""), m.group(2))
    text = f"DTSTART:{ds}\nRRULE:{rule}"
    exp = [e.replace("-", "").replace(":", "") for e in c["expected"]]
    cb = c["completeBefore"]
    r = {"id": f"ref-{c['seed']}", "source": "jscalendar-reference", "text": text, "completeBefore": cb}
    res = occur(text, len(exp) + 5 if cb is None else 5000)
    r["rc"] = res["rc"]; r["err"] = res["err"]
    if res["rc"] != 0:
        r["status"] = "rejected" if res["rc"] == 2 else ("budget" if res["rc"] == 3 else f"rc_{res['rc']}")
        if res["rc"] == 2 and "SKIP" in res["err"] and "SKIP=" in rule:
            # JSCalendar's rscale defaults to gregorian; RFC 7529 needs RSCALE before SKIP
            t2 = text.replace("RRULE:", "RRULE:RSCALE=GREGORIAN;", 1)
            res2 = occur(t2, len(exp) + 5 if cb is None else 5000)
            got = [norm_out(x)[0] for x in res2["out"]]
            if cb:
                cbk = cb.replace("-", "").replace(":", "")
                got = [g for g in got if g < cbk]
            r["noskip_rc"] = res2["rc"]; r["noskip_err"] = res2["err"]
            r["noskip_match"] = res2["rc"] == 0 and got == exp
            r["noskip_got"] = got[: len(exp) + 5]
        r["exp"] = exp
        return r
    got = [norm_out(x)[0] for x in res["out"]]
    if cb:
        cbk = cb.replace("-", "").replace(":", "")
        got = [g for g in got if g < cbk]
    r["status"] = "pass" if got == exp else "mismatch"
    r["got"] = got[: len(exp) + 5]; r["exp"] = exp
    return r

BUGS = [
    ("DAILY with BYSETPOS beyond the period", "20260101T090000", "FREQ=DAILY;BYHOUR=9;BYSETPOS=2", []),
    ("HOURLY skips the rest of the first day", "20260101T091000", "FREQ=HOURLY;BYHOUR=23",
     ["20260101T231000", "20260102T231000", "20260103T231000", "20260104T231000", "20260105T231000"]),
    ("MINUTELY skips the rest of the first hour", "20260101T000000", "FREQ=MINUTELY;BYMINUTE=55",
     ["20260101T005500", "20260101T015500", "20260101T025500", "20260101T035500", "20260101T045500"]),
    ("SECONDLY skips the rest of the first minute", "20260101T125400", "FREQ=SECONDLY;BYSECOND=35",
     ["20260101T125435", "20260101T125535", "20260101T125635", "20260101T125735", "20260101T125835"]),
    ("BYWEEKNO=-53", "20260101T000000", "FREQ=YEARLY;BYWEEKNO=-53",
     ["20260101T000000", "20320101T000000", "20370101T000000", "20430101T000000", "20480102T000000"]),
    ("SKIP=FORWARD with BYDAY", "20260131T000000", "RSCALE=GREGORIAN;FREQ=MONTHLY;BYMONTHDAY=31;BYDAY=MO;SKIP=FORWARD",
     ["20260831T000000", "20270301T000000", "20270531T000000", "20280131T000000", "20280501T000000"]),
]

def bug_case(b):
    name, ds, rule, rfc = b
    text = f"DTSTART:{ds}\nRRULE:{rule}"
    res = occur(text, 6)
    got = [norm_out(x)[0] for x in res["out"]]
    # shipmonk uses OnlyIfMatching here; Occur always yields DTSTART first (RFC 5545 3.8.5.3)
    got_om = got[1:] if got and got[0] == ds and ds not in rfc else got
    return {"id": name, "source": "libical-known-bugs", "rc": res["rc"], "err": res["err"], "got": got[:6],
            "rfc": rfc, "status": "pass" if res["rc"] == 0 and got_om[:5] == rfc else ("rejected" if res["rc"] == 2 else "mismatch"),
            "dtstart_dropped_for_compare": got_om is not got}

jobs = []
with ThreadPoolExecutor(max_workers=4) as ex:
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/Corpus/data/*/cases.json"))):
        d = json.load(open(f))
        src = os.path.basename(os.path.dirname(f))
        for c in d["cases"]:
            jobs.append(ex.submit(run_case, src, d.get("dtStartPolicy"), c))
    for f in sorted(glob.glob(os.path.join(ROOT, "tests/Corpus/data/*/invalid.json"))):
        d = json.load(open(f))
        src = os.path.basename(os.path.dirname(f))
        for c in d["cases"]:
            jobs.append(ex.submit(invalid_case, src + "/invalid", c))
    for c in json.load(open(os.path.join(ROOT, "tests/Reference/data/naive-snapshot.json"))):
        jobs.append(ex.submit(ref_case, c))
    for b in BUGS:
        jobs.append(ex.submit(bug_case, b))
    results = [j.result() for j in jobs]

json.dump(results, open(OUT, "w"), indent=1)
print(len(results), "results written to", OUT)

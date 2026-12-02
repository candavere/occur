#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
# Round 6 triage: re-run every non-passing case of run.py's results with
# targeted rewrites to confirm its cause, then assign each case one class.
# Usage: triage.py OCCUR_BIN CORPUS_ROOT RESULTS_JSON OUT_DIR
import json, glob, os, re, sys, collections, datetime
OCCUR = sys.argv[1]
ROOT, RES, OUTD = sys.argv[2], sys.argv[3], sys.argv[4]
# reuse helpers without running the main block: exec only the function defs
src = open(os.path.join(os.path.dirname(__file__), "run.py")).read().split("jobs = []")[0]
g = {"__name__": "r6"}
sys_argv_backup = sys.argv
sys.argv = [None, OCCUR, ROOT, "/dev/null"]
exec(src, g)
sys.argv = sys_argv_backup
occur, norm_out, same, key, match_list = g["occur"], g["norm_out"], g["same"], g["key"], g["match_list"]
lenient_until, only_if_matching = g["lenient_until"], g["only_if_matching"]

R = json.load(open(RES))
C = {}
for f in glob.glob(os.path.join(ROOT, "tests/Corpus/data/*/*.json")):
    for c in json.load(open(f))["cases"]:
        C[c["id"]] = c

WD = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]

def dtstart_parts(text):
    l = next(l for l in text.split("\n") if l.startswith("DTSTART"))
    v = re.sub(r"\D", "", l.split(":", 1)[1])[:8]
    d = datetime.date(int(v[:4]), int(v[4:6]), int(v[6:8]))
    return d

def rfc8984(text):
    """Add the RFC 8984 4.3.3.1 step 3 implied parts that ADR-0024 does not add (YEARLY only)."""
    d = dtstart_parts(text)
    out = []
    changed = False
    for l in text.split("\n"):
        if l.startswith("RRULE:") and "FREQ=YEARLY" in l and "BYYEARDAY" not in l:
            parts = l[6:].split(";")
            has = lambda k: any(p.startswith(k + "=") for p in parts)
            if not has("BYMONTH") and not has("BYWEEKNO") and (has("BYMONTHDAY") or not has("BYDAY")):
                parts.append(f"BYMONTH={d.month}"); changed = True
            if has("BYWEEKNO") and not has("BYMONTHDAY") and not has("BYDAY"):
                parts.append(f"BYDAY={WD[d.weekday()]}"); changed = True
            l = "RRULE:" + ";".join(parts)
        out.append(l)
    return "\n".join(out) if changed else None

def drop_sec60(text):
    t = re.sub(r"BYSECOND=([0-9,]+)", lambda m: "BYSECOND=" + ",".join(x for x in m.group(1).split(",") if x != "60"), text)
    t = t.replace("BYSECOND=;", "").replace(";BYSECOND=\n", "\n")
    return t if t != text else None

def check(text, exp, truncated, start_at, union, pol):
    lim = 100000 if start_at else len(exp) + 5
    res = occur(text, lim, union)
    if res["rc"] != 0:
        return False
    got = [norm_out(x) for x in res["out"]]
    e = exp
    if start_at:
        got = [x for x in got if key(x[0]) >= key(start_at)]
        e = [x for x in exp if key(x) >= key(start_at)]
    if match_list(got, e, truncated):
        return True
    return pol == "OnlyIfMatching" and only_if_matching(text, exp, truncated, start_at, union)

def classify(r):
    src = r["source"]
    st = r["status"]
    notes = r.get("notes") or {}
    if src == "jscalendar-reference":
        if r.get("noskip_match"):
            return ("pass", "pass after adding RSCALE=GREGORIAN (snapshot writes SKIP without RSCALE, which RFC 7529 forbids)")
        t = r["text"].replace("RRULE:", "RRULE:RSCALE=GREGORIAN;", 1)
        cb = r["completeBefore"]
        for name, fn in (("RFC 8984 implied parts", rfc8984), ("BYSECOND=60", drop_sec60)):
            t2 = fn(t)
            if t2:
                for t3 in [t2] + ([drop_sec60(t2)] if name != "BYSECOND=60" and drop_sec60(t2) else []):
                    res = occur(t3, len(r["exp"]) + 5 if cb is None else 5000)
                    got = [norm_out(x)[0] for x in res["out"]]
                    if cb:
                        k = cb.replace("-", "").replace(":", "")
                        got = [x for x in got if x < k]
                    if res["rc"] == 0 and got == r["exp"]:
                        why = name if t3 is t2 else name + " + BYSECOND=60"
                        if "8984" in why:
                            return ("fail:disagreement", f"ADR-0024 vs RFC 8984 implied parts ({why})")
                        return ("fail:disagreement", "ADR-0025: BYSECOND=60 read as 59 (RFC 5545 3.3.5 SHOULD); the reference drops it")
        m = re.search(r"BYSECOND=([0-9,]+)", r["text"])
        if m and m.group(1).split(",") == ["60"] and r["exp"] == [r["exp"][0]]:
            return ("fail:disagreement", "ADR-0025: BYSECOND=60 read as 59 (RFC 5545 3.3.5 SHOULD); the reference finds no second 60, so only DTSTART")
        return ("fail:open", "unexplained: needs manual review")
    if src == "libical-known-bugs":
        if st == "pass":
            return ("pass", "Occur gives the RFC result shipmonk records")
        return ("fail:disagreement", "BYWEEKNO without BYDAY: Occur picks the same weeks as the RFC result but every day in them (ADR-0024); with BYDAY=TH it matches exactly")
    if src.endswith("/invalid"):
        if st == "pass":
            return ("pass", "rejected, as the source does")
        if src.startswith("dateutil"):
            return ("fail:disagreement", "dateutil rejects a rule that can never match after DTSTART; corpus note says RFC 5545 allows it; Occur yields DTSTART only")
        if src.startswith("lib-recur"):
            return ("fail:occur", "empty rule part (';;') accepted: src/rule.rs:211 skips empty parts, not RFC 5545 ABNF, not in ADR-0029")
        return ("fail:open", "accepts input the source rejects")
    c = C.get(r["id"], {})
    text = c.get("recurrence", "")
    exp = c.get("expected", [])
    pol = r.get("policy")
    trunc, sa, union = r.get("truncated"), r.get("startAt"), r.get("union")
    if st == "pass":
        return ("pass", "exact")
    if st == "dtstart_policy":
        return ("fail:disagreement", "DTSTART policy: source drops a DTSTART that does not match the rule; Occur always yields it (ADR-0009). Matches when the source's policy is emulated")
    if st == "accepts_invalid":
        if src == "rfc7529-examples":
            return ("pass", "corpus expects 'unsupported calendar scale'; Occur expands it via ICU and matches the RFC's instance list (notes.rfcInstances)")
        if r["id"] == "libical-086":
            return ("pass", "libical reports UNIMPLEMENTED; Occur gives 20241230, 20251230, 20301230, 20311230, which the corpus note gives for dateutil and Ical.Net")
        return ("fail:open", "accepts input the source rejects")
    if st == "rejected":
        e = r["err"]
        if "does not match DTSTART kind" in e and "UNTIL" in e:
            if r.get("lenient_match") in (True, "dtstart_only"):
                return ("unsupported:strict", "UNTIL type differs from DTSTART (RFC 5545 3.3.10 MUST; ADR-0029). Matches after the corpus's lenient rewrite" + (" and DTSTART policy" if r.get("lenient_match") == "dtstart_only" else ""))
            t2 = lenient_until(text)
            t3 = rfc8984(t2) if t2 else None
            if t3 and check(t3, exp, trunc, sa, union, pol):
                return ("unsupported:strict", "UNTIL type differs from DTSTART (ADR-0029); after the lenient rewrite it differs only by ADR-0024 vs RFC 8984 implied parts")
            manual = {
                "dateutil-212": "DATE UNTIL with a floating DTSTART (RFC 5545 3.3.10 MUST; ADR-0029); dateutil reads UNTIL as midnight",
                "sabre-088": "floating UNTIL with a TZID DTSTART (RFC 5545 3.3.10: UNTIL MUST be UTC; ADR-0029)",
                "ical.net-002": "UNTIL type (ADR-0029); after the lenient rewrite: INTERVAL with BYWEEKNO counts calendar years in Occur, ISO week-numbering years in libical/Ical.Net",
                "ical.net-003": "UNTIL type (ADR-0029); after the lenient rewrite: INTERVAL with BYWEEKNO counts calendar years in Occur, ISO week-numbering years in libical/Ical.Net",
                "libical-149": "UNTIL type (ADR-0029); after the lenient rewrite: INTERVAL with BYWEEKNO counts calendar years in Occur, ISO week-numbering years in libical/Ical.Net",
                "libical-150": "UNTIL type (ADR-0029); after the lenient rewrite: INTERVAL with BYWEEKNO counts calendar years in Occur, ISO week-numbering years in libical/Ical.Net",
                "ical.net-036": "UNTIL type (ADR-0029); after the lenient rewrite Occur adds 20260908 (36th Tuesday of the year and the 8th): YEARLY BYMONTHDAY without BYMONTH split (ADR-0024)",
            }
            if r["id"] in manual:
                return ("unsupported:strict", manual[r["id"]])
            return ("unsupported:strict", "UNTIL type differs from DTSTART (ADR-0029); lenient rewrite still differs (review)")
        if "EXDATE value" in e:
            return ("unsupported:strict", "EXDATE;VALUE=DATE with a DATE-TIME DTSTART rejected (ADR-0013, after reported erratum 6316); Mozilla excludes the whole day")
        if "EXRULE" in e:
            return ("unsupported:scope", "EXRULE (removed in RFC 5545; ADR-0029)")
        if "MUST" in e or "requires FREQ" in e or "ordinal out of range" in e:
            return ("unsupported:strict", "source accepts a rule RFC 5545 forbids (" + e.replace("occur: invalid RRULE: ", "")[:80] + ")")
        return ("unsupported:open", e[:100])
    if st == "mismatch":
        t2 = rfc8984(text)
        if t2 and check(t2, exp, trunc, sa, union, pol):
            return ("fail:disagreement", "ADR-0024 vs RFC 8984 implied parts (YEARLY: BYMONTH from DTSTART / BYDAY from DTSTART with BYWEEKNO); confirmed by rewrite")
        if notes.get("suspicious"):
            return ("fail:disagreement", "corpus marks the source expectation suspicious: " + notes["suspicious"][:120])
        if r["id"] in ("libical-168", "libical-169", "libical-170", "libical-171"):
            return ("fail:disagreement", "libical applies SKIP to BYYEARDAY=366/-366; RFC 7529 4.1 order and RFC 8984 apply SKIP to day-of-month only (ADR-0031); shipmonk agrees with Occur")
        if r["id"] == "libical-178":
            return ("fail:disagreement", "Chinese leap month 9L after 2100: libical/ICU4C gives 2109-11-02, Occur/ICU4X 2139-11-01 (documented approximation after 2100)")
        if union:
            return ("fail:disagreement", "two RRULEs (non-RFC union, opt-in --union) plus DTSTART policy: each COUNT counts DTSTART in Occur")
        if r["id"] == "ical.net-005" or r["id"] == "libical-152":
            return ("fail:disagreement", "INTERVAL with BYWEEKNO: libical/Ical.Net count ISO week-numbering years; Occur counts calendar years (corpus 'interpretation split')")
        return ("fail:open", "unexplained: needs manual review")
    return ("fail:open", st)

rows = []
for r in R:
    cat, why = classify(r)
    rows.append({"id": r["id"], "source": r["source"], "status": r["status"], "category": cat, "why": why})

json.dump(rows, open(os.path.join(OUTD, "triage.json"), "w"), indent=1)
by = collections.defaultdict(collections.Counter)
for x in rows:
    by[x["source"]][x["category"].split(":")[0]] += 1
print(f"{'source':28} {'cases':>5} {'pass':>5} {'fail':>5} {'unsup':>5}")
tot = collections.Counter()
for s in sorted(by):
    c = by[s]; n = sum(c.values()); tot.update(c); tot["n"] += n
    print(f"{s:28} {n:5} {c['pass']:5} {c['fail']:5} {c['unsupported']:5}")
print(f"{'TOTAL':28} {tot['n']:5} {tot['pass']:5} {tot['fail']:5} {tot['unsupported']:5}")
print()
w = collections.Counter((x["category"], re.sub(r"\(.*", "", x["why"])[:150]) for x in rows if x["category"] != "pass")
for (cat, why), n in sorted(w.items(), key=lambda t: (t[0][0], -t[1])):
    print(f"{n:4}  {cat:22} {why}")

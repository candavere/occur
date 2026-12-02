#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""ADR-0042: differential comparison of Occur against libical on random
floating-time rules. libical is a comparison, not an oracle: a difference is
classified, never assumed to be an Occur bug or an libical bug.

usage: compare.py OCCUR_CLI LIBICAL_EXPAND [CASES] [SEED] [OUT_JSON]
Classes:
  agree          identical first N instances
  first_only     identical once DTSTART is removed from Occur's list
                 (libical omits a DTSTART that does not match the rule;
                 Occur always emits it, ADR-0009)
  differ         anything else
  occur_error    Occur rejected the rule (strict parsing, ADR-0029)
  libical_error  libical rejected the rule or failed
Every case except "agree" is written to OUT_JSON with its inputs, both
outputs (or the error message) and an explanation naming the ADR that
decides Occur's behaviour, and whether that was checked on the output or
only matched on the rule's shape. Unexplained cases say so.
"""
import json
import random
import subprocess
import sys

N = 12
DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]


def rand_rule(r):
    freq = r.choice(["DAILY", "WEEKLY", "MONTHLY", "YEARLY"])
    parts = [f"FREQ={freq}", f"COUNT={N}"]
    if r.random() < 0.4:
        parts.append(f"INTERVAL={r.randint(2, 4)}")
    if r.random() < 0.5:
        if freq in ("MONTHLY", "YEARLY") and r.random() < 0.5:
            parts.append("BYDAY=" + ",".join(f"{r.choice([1, 2, -1])}{r.choice(DAYS)}" for _ in range(r.randint(1, 2))))
        else:
            parts.append("BYDAY=" + ",".join(sorted(set(r.choice(DAYS) for _ in range(r.randint(1, 3))))))
    if freq != "WEEKLY" and r.random() < 0.35:
        parts.append("BYMONTHDAY=" + ",".join(str(r.choice([1, 13, 15, 28, 29, 30, 31, -1])) for _ in range(r.randint(1, 2))))
    if r.random() < 0.3:
        parts.append("BYMONTH=" + ",".join(str(r.randint(1, 12)) for _ in range(r.randint(1, 2))))
    if freq == "YEARLY" and r.random() < 0.15:
        parts.append(f"BYWEEKNO={r.choice([1, 20, 52, 53, -1])}")
    if freq == "YEARLY" and r.random() < 0.15:
        parts.append(f"BYYEARDAY={r.choice([1, 100, 366, -1])}")
    if r.random() < 0.15:
        parts.append(f"BYSETPOS={r.choice([1, -1, 2])}")
    if r.random() < 0.2:
        parts.append(f"WKST={r.choice(DAYS)}")
    y, m, d = r.randint(2020, 2030), r.randint(1, 12), r.randint(1, 28)
    return f"{y:04d}{m:02d}{d:02d}T090000", ";".join(parts)


def run(cmd):
    p = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
    return p.returncode, [l.strip() for l in p.stdout.splitlines() if l.strip()], p.stderr.strip()


def parts_of(rule):
    return dict(kv.split("=", 1) for kv in rule.split(";"))


def civil(dt):
    """20250315T090000 -> 2025-03-15T09:00:00 (the CLI's floating form)."""
    return f"{dt[0:4]}-{dt[4:6]}-{dt[6:8]}T{dt[9:11]}:{dt[11:13]}:{dt[13:15]}"


def weekday(day):
    import datetime
    return datetime.date(int(day[0:4]), int(day[5:7]), int(day[8:10])).weekday()


# Each explanation names the ADR that decides Occur's behaviour. "checked"
# means the script verified the stated property on this case's output;
# "rule shape" means only the rule's parts were matched.
def explain_occur_error(rule, msg):
    table = [
        ("BYWEEKNO MUST NOT", "ADR-0029", "BYWEEKNO outside FREQ=YEARLY is a MUST NOT (RFC 5545 §3.3.10); libical accepts it"),
        ("BYYEARDAY MUST NOT", "ADR-0029", "BYYEARDAY with DAILY, WEEKLY or MONTHLY is a MUST NOT; libical accepts it"),
        ("BYMONTHDAY MUST NOT", "ADR-0029", "BYMONTHDAY with WEEKLY is a MUST NOT; libical accepts it"),
        ("numeric", "ADR-0029", "a numbered BYDAY where it MUST NOT appear (outside MONTHLY/YEARLY, or with BYWEEKNO)"),
        ("BYSETPOS", "ADR-0029", "BYSETPOS without another BYxxx part is a MUST NOT"),
    ]
    for needle, adr, reason in table:
        if needle.lower() in msg.lower():
            return {"adr": adr, "reason": reason, "basis": "error message"}
    return {"adr": "ADR-0029", "reason": "rejected by strict parsing; see message", "basis": "error message"}


def explain_first_only(dt, occ, lib):
    ok = occ[0] == civil(dt) and occ[1:] == lib[: len(occ) - 1]
    return {"adr": "ADR-0009",
            "reason": "DTSTART does not match the rule; Occur emits it as the first instance (RFC 5545 §3.8.5.3), libical omits it",
            "basis": "checked" if ok else "rule shape"}


def explain_differ(dt, rule, occ, lib):
    p = parts_of(rule)
    freq = p["FREQ"]
    # Remove the ADR-0009 effect first, so the rest of the comparison is
    # about the rule itself.
    rest = occ[1:] if occ and occ[0] == civil(dt) and (not lib or lib[0] != occ[0]) else occ
    dt_month, dt_md = dt[4:6], dt[4:8]
    lib_months = {x[5:7] for x in lib}
    if (freq == "YEARLY" and "BYMONTHDAY" in p and not {"BYMONTH", "BYWEEKNO", "BYYEARDAY"} & set(p)
            and lib and lib_months == {dt_month} and {x[5:7] for x in rest} != {dt_month}):
        return {"adr": "ADR-0024",
                "reason": "YEARLY;BYMONTHDAY without BYMONTH: libical keeps DTSTART's month, Occur expands BYMONTHDAY in every month (expand/limit table)",
                "basis": "checked"}
    if freq == "YEARLY" and "BYWEEKNO" in p and "BYDAY" not in p and lib:
        same_md = all(x[5:7] + x[8:10] == dt_md for x in lib)
        same_wd = all(weekday(x) == weekday(civil(dt)) for x in lib)
        if same_md or same_wd:
            return {"adr": "ADR-0024",
                    "reason": "YEARLY;BYWEEKNO without BYDAY: libical keeps DTSTART's " + ("date" if same_md else "weekday") +
                              ", Occur yields every day of the selected week (ADR-0023 week numbering)",
                    "basis": "checked"}
    if freq == "WEEKLY" and int(p.get("INTERVAL", "1")) > 1:
        interval = int(p["INTERVAL"])
        wk = DAYS.index(p.get("WKST", "MO"))
        def week_index(day):
            import datetime
            d = datetime.date(int(day[0:4]), int(day[5:7]), int(day[8:10]))
            start = d - datetime.timedelta(days=(d.weekday() - wk) % 7)
            return start.toordinal() // 7, start.toordinal()
        _, w0 = week_index(civil(dt))
        aligned = all(((week_index(x)[1] - w0) // 7) % interval == 0 for x in rest)
        return {"adr": "ADR-0049",
                "reason": "WEEKLY with INTERVAL>1: Occur's periods are the WKST-started weeks counted from the one containing DTSTART; libical's periods differ",
                "basis": "checked" if aligned and rest else "rule shape"}
    if freq == "YEARLY" and "BYWEEKNO" in p:
        basis = "rule shape"
        if p.get("WKST", "MO") == "MO" and rest:
            import datetime
            def iso_ok(day):
                d = datetime.date(int(day[0:4]), int(day[5:7]), int(day[8:10]))
                y, w, _ = d.isocalendar()
                weeks = datetime.date(y, 12, 28).isocalendar()[1]
                want = [int(v) for v in p["BYWEEKNO"].split(",")]
                return any(w == (v if v > 0 else weeks + 1 + v) for v in want)
            if all(iso_ok(x) for x in rest) and not all(iso_ok(x) for x in lib):
                basis = "checked"
        return {"adr": "ADR-0023",
                "reason": "BYWEEKNO uses week-numbering years (ISO 8601 with WKST=MO): Occur's instances lie in the listed weeks; libical's do not all",
                "basis": basis}
    if "BYSETPOS" in p:
        return {"adr": "ADR-0027",
                "reason": "BYSETPOS: Occur applies it per FREQ period after the other parts; libical selects differently",
                "basis": "rule shape"}
    return {"adr": None, "reason": "unexplained; needs review", "basis": "none"}


def main():
    occur, libical = sys.argv[1], sys.argv[2]
    cases = int(sys.argv[3]) if len(sys.argv) > 3 else 600
    seed = int(sys.argv[4]) if len(sys.argv) > 4 else 7
    out = sys.argv[5] if len(sys.argv) > 5 else None
    r = random.Random(seed)
    summary = {"cases": 0, "agree": 0, "first_only": 0, "differ": 0, "occur_error": 0, "libical_error": 0}
    records = []
    for case in range(cases):
        dt, rule = rand_rule(r)
        summary["cases"] += 1
        rc_o, occ, err_o = run([occur, "--dtstart", dt, "--rrule", rule, "--limit", str(N)])
        rec = {"case": case, "dtstart": dt, "rrule": rule}
        if rc_o != 0:
            summary["occur_error"] += 1
            records.append({**rec, "class": "occur_error", "occur_message": err_o,
                            "explanation": explain_occur_error(rule, err_o)})
            continue
        rc_l, lib, err_l = run([libical, dt, rule, str(N)])
        if rc_l != 0:
            summary["libical_error"] += 1
            records.append({**rec, "class": "libical_error", "occur": occ, "libical_message": err_l,
                            "explanation": {"adr": "ADR-0042",
                                            "reason": "libical's icalrecur_iterator_new refused the rule; Occur accepted it. libical is a comparison, not an oracle",
                                            "basis": "libical exit code and message"}})
            continue
        if occ == lib:
            summary["agree"] += 1
        elif occ[1:] == lib[: len(occ) - 1] and occ[:1] != lib[:1]:
            summary["first_only"] += 1
            records.append({**rec, "class": "first_only", "occur": occ, "libical": lib,
                            "explanation": explain_first_only(dt, occ, lib)})
        else:
            summary["differ"] += 1
            records.append({**rec, "class": "differ", "occur": occ, "libical": lib,
                            "explanation": explain_differ(dt, rule, occ, lib)})
    by_adr = {}
    for x in records:
        e = x["explanation"]
        key = f'{x["class"]} -> {e["adr"] or "none"} ({e["basis"]})'
        by_adr[key] = by_adr.get(key, 0) + 1
    if out:
        with open(out, "w", encoding="utf-8") as f:
            json.dump({"seed": seed, "cases": cases, "summary": summary, "classification": by_adr,
                       "note": "every case that is not 'agree' is listed with the ADR that explains it",
                       "records": records}, f, indent=1)
    print(json.dumps(summary))
    for k in sorted(by_adr):
        print(f"  {k}: {by_adr[k]}")


if __name__ == "__main__":
    main()

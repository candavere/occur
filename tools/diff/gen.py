#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Seeded random recurrence sets for the differential harnesses
(tools/diff/run.py): zoned DTSTARTs near DST transitions, RDATE and EXDATE
values (some on instances, some in gaps and folds), COUNT or UNTIL, and
BYSETPOS. Each case is one JSON line: {"id", "input", "limit"}.

Usage: gen.py SEED COUNT > cases.jsonl
"""
import datetime as dt
import json
import random
import sys
from zoneinfo import ZoneInfo

ZONES = ["America/New_York", "Europe/London", "Europe/Berlin", "Australia/Sydney",
         "Australia/Lord_Howe", "America/Santiago", "America/Sao_Paulo"]
DAYS = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
LIMIT = 30


def transitions(zone, year):
    """Local dates in `year` on which the UTC offset changes."""
    z = ZoneInfo(zone)
    out = []
    d = dt.datetime(year, 1, 1, 12, tzinfo=z)
    prev = d.utcoffset()
    for i in range(1, 367):
        e = dt.datetime(year, 1, 1, 12, tzinfo=z) + dt.timedelta(days=i)
        if e.year != year:
            break
        if e.utcoffset() != prev:
            out.append(e.date())
            prev = e.utcoffset()
    return out


def fmt(d):
    return d.strftime("%Y%m%dT%H%M%S")


def case(r, i):
    kind = r.choices(["zoned", "utc", "floating"], [0.7, 0.15, 0.15])[0]
    zone = r.choice(ZONES) if kind == "zoned" else None
    year = r.randint(2021, 2030)
    if zone and r.random() < 0.7:
        ts = transitions(zone, year)
        day = r.choice(ts) - dt.timedelta(days=r.randint(0, 3)) if ts else dt.date(year, r.randint(1, 12), r.randint(1, 28))
        hh, mm = r.choice([(0, 30), (1, 30), (2, 0), (2, 30), (3, 30), (23, 30), (9, 0)])
    else:
        day = dt.date(year, r.randint(1, 12), r.randint(1, 28))
        hh, mm = r.choice([(9, 0), (1, 30), (2, 30), (17, 45)])
    start = dt.datetime(day.year, day.month, day.day, hh, mm)
    freq = r.choices(["HOURLY", "DAILY", "WEEKLY", "MONTHLY", "YEARLY"], [0.2, 0.3, 0.2, 0.2, 0.1])[0]
    parts = [f"FREQ={freq}"]
    if r.random() < 0.3:
        parts.append(f"INTERVAL={r.randint(2, 3)}")
    by = False
    if freq in ("WEEKLY", "DAILY") and r.random() < 0.4:
        parts.append("BYDAY=" + ",".join(sorted(set(r.choice(DAYS) for _ in range(r.randint(1, 3))), key=DAYS.index)))
        by = True
    if freq in ("MONTHLY", "YEARLY") and r.random() < 0.6:
        if r.random() < 0.5:
            parts.append("BYDAY=" + ",".join(sorted(set(r.choice(DAYS) for _ in range(r.randint(2, 5))), key=DAYS.index)))
        else:
            parts.append("BYDAY=" + r.choice(["1SU", "-1SU", "2MO", "-1FR", "1SA"]))
        by = True
    if freq == "MONTHLY" and r.random() < 0.3 and not by:
        parts.append("BYMONTHDAY=" + ",".join(str(x) for x in sorted(set(r.choice([1, 15, 28, 29, 30, 31, -1]) for _ in range(r.randint(1, 3))))))
        by = True
    if freq == "YEARLY" and r.random() < 0.5:
        parts.append("BYMONTH=" + ",".join(str(m) for m in sorted(set(r.choice([3, 4, 10, 11, day.month]) for _ in range(r.randint(1, 2))))))
        by = True
    if freq in ("DAILY", "WEEKLY") and r.random() < 0.3:
        parts.append("BYHOUR=" + ",".join(str(h) for h in sorted(set(r.choice([0, 1, 2, 3, 9, 23]) for _ in range(r.randint(1, 3))))))
        by = True
    if by and r.random() < 0.35:
        parts.append(f"BYSETPOS={r.choice([1, -1, 2])}")
    step = {"HOURLY": dt.timedelta(hours=1), "DAILY": dt.timedelta(days=1), "WEEKLY": dt.timedelta(days=7),
            "MONTHLY": dt.timedelta(days=31), "YEARLY": dt.timedelta(days=366)}[freq]
    end = r.random()
    if end < 0.35:
        parts.append(f"COUNT={r.randint(1, 25)}")
    elif end < 0.7:
        until = start + step * r.randint(1, 25)
        if kind == "floating":
            parts.append("UNTIL=" + fmt(until))
        else:
            # A UTC UNTIL (RFC 5545 requires UTC with a TZID or UTC DTSTART).
            off = start.replace(tzinfo=ZoneInfo(zone)).utcoffset() if zone else dt.timedelta(0)
            parts.append("UNTIL=" + fmt(until - off) + "Z")
    if kind == "zoned":
        head = f"DTSTART;TZID={zone}:{fmt(start)}"
        val = lambda d: f";TZID={zone}:{fmt(d)}"
    elif kind == "utc":
        head = f"DTSTART:{fmt(start)}Z"
        val = lambda d: f":{fmt(d)}Z"
    else:
        head = f"DTSTART:{fmt(start)}"
        val = lambda d: f":{fmt(d)}"
    lines = [head, "RRULE:" + ";".join(parts)]
    for _ in range(r.choice([0, 0, 1, 2])):
        # An EXDATE on a likely instance (DTSTART plus whole steps).
        lines.append("EXDATE" + val(start + step * r.randint(1, 5)))
    for _ in range(r.choice([0, 0, 1, 2])):
        # An RDATE, sometimes at a gap or fold time of a transition day.
        d = start + dt.timedelta(days=r.randint(0, 40), hours=r.choice([0, 1, 2, 3]))
        lines.append("RDATE" + val(d))
    return {"id": f"d{i:05d}", "input": "\n".join(lines), "limit": LIMIT}


def main():
    seed, n = int(sys.argv[1]), int(sys.argv[2])
    r = random.Random(seed)
    for i in range(n):
        print(json.dumps(case(r, i)))


if __name__ == "__main__":
    main()

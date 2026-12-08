#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Cross-check RSCALE output against calendar libraries that do not use
ICU4X (ADR-0058). Occur's calendars come from ICU4X, so ICU cannot be the
reference; these libraries are independent implementations:

* Chinese: sxtwl (astronomical new moons and solar terms). Every Chinese
  New Year and every leap month, compared year by year.
* Hebrew: convertdate and pyluach (the arithmetic Hebrew calendar). Every
  1 Tishrei and every 1 Adar (1 Adar I in a leap year).

Usage: tools/calendar_crosscheck.py OCCUR_BINARY. The Python packages are
optional tools like libical (ADR-0048); a missing package is reported as
not run. Prints the report on standard output; exit 0 when every compared
date matches inside the ranges stated as checked, 1 otherwise.
"""
import datetime
import subprocess
import sys


def occur(binary, dtstart, rule):
    out = subprocess.run(
        [binary, "--dtstart", dtstart, "--rrule", rule, "--limit", "0"],
        capture_output=True, text=True, check=True).stdout
    return [datetime.date.fromisoformat(line) for line in out.split()]


def days(y0, y1):
    d = datetime.date(y0, 1, 1)
    end = datetime.date(y1, 12, 31)
    while d <= end:
        yield d
        d += datetime.timedelta(days=1)


def compare(name, ours, theirs, lo, hi):
    """Year-by-year comparison inside [lo, hi]; returns (matched, total, first mismatch year)."""
    ours = {d.year: d for d in ours if lo <= d.year <= hi}
    theirs = {d.year: d for d in theirs if lo <= d.year <= hi}
    years = sorted(set(ours) | set(theirs))
    matched = sum(1 for y in years if ours.get(y) == theirs.get(y))
    first = next((y for y in years if ours.get(y) != theirs.get(y)), None)
    print(f"{name}: {matched} of {len(years)} years agree in {lo}..{hi}"
          + ("" if first is None else f"; first difference {first}: Occur {ours.get(first)}, reference {theirs.get(first)}"))
    return matched == len(years), first


def chinese(binary):
    try:
        import sxtwl
    except ImportError:
        print("Chinese: not run (sxtwl is not installed)")
        return True
    ny = occur(binary, "VALUE=DATE:19010101", "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;UNTIL=22001231")
    ref_ny, ref_leap = [], []
    for d in days(1900, 2200):
        day = sxtwl.fromSolar(d.year, d.month, d.day)
        if day.getLunarDay() != 1:
            continue
        if day.isLunarLeap():
            ref_leap.append((d, day.getLunarMonth()))
        elif day.getLunarMonth() == 1:
            ref_ny.append(d)
    ok, _ = compare("Chinese New Year (sxtwl)", ny, ref_ny, 1901, 2100)
    ok_post, _ = compare("Chinese New Year (sxtwl, 2101..2200)", ny, ref_ny, 2101, 2200)
    ok = ok and ok_post
    ours_leap = []
    for m in range(1, 13):
        for d in occur(binary, "VALUE=DATE:19000101", f"RSCALE=CHINESE;FREQ=YEARLY;BYMONTH={m}L;BYMONTHDAY=1;UNTIL=22001231"):
            if d != datetime.date(1900, 1, 1):
                ours_leap.append((d, m))
    for lo, hi in ((1900, 2100), (2101, 2200)):
        a = sorted(x for x in ours_leap if lo <= x[0].year <= hi)
        b = sorted(x for x in ref_leap if lo <= x[0].year <= hi)
        both = len(set(a) & set(b))
        print(f"Chinese leap months {lo}..{hi} (sxtwl): "
              f"{both} identical, Occur {len(a)}, reference {len(b)}")
        ok = ok and a == b
    # Check Chinese New Year across the full post-2100 range up to 9999.
    ny_full = occur(binary, "VALUE=DATE:21000209", "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1")
    ref_full = []
    for y in range(2100, 10000):
        s = sxtwl.fromLunar(y, 1, 1, False)
        ref_full.append(datetime.date(s.getSolarYear(), s.getSolarMonth(), s.getSolarDay()))
    full_match = ny_full == ref_full
    print(f"Chinese New Year 2100..9999 (sxtwl): {len(ny_full)} years, exact={full_match}")
    ok = ok and full_match
    return ok


def hebrew(binary):
    try:
        import convertdate.hebrew as ch
        import pyluach.dates as pd
    except ImportError:
        print("Hebrew: not run (convertdate or pyluach is not installed)")
        return True
    tishrei = occur(binary, "VALUE=DATE:19000101", "RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;UNTIL=61991231")
    adar = occur(binary, "VALUE=DATE:19000101", "RSCALE=HEBREW;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;SKIP=FORWARD;UNTIL=61991231")
    tishrei = [d for d in tishrei if d != datetime.date(1900, 1, 1)]
    adar = [d for d in adar if d != datetime.date(1900, 1, 1)]
    ok = True
    for lib, conv in (("convertdate", lambda y, m: datetime.date(*ch.to_gregorian(y, m, 1))),
                      ("pyluach", lambda y, m: pd.HebrewDate(y, m, 1).to_greg().to_pydate())):
        # Nisan-based month numbers: 7 is Tishrei, 12 is Adar (Adar I in a leap year).
        ref_t = [conv(y, 7) for y in range(5660, 9961)]
        ref_a = [conv(y, 12) for y in range(5660, 9961)]
        r1, _ = compare(f"1 Tishrei ({lib})", tishrei, ref_t, 1900, 6199)
        r2, _ = compare(f"1 Adar or Adar I ({lib})", adar, ref_a, 1900, 6199)
        ok = ok and r1 and r2
    return ok


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    ok = chinese(sys.argv[1])
    ok = hebrew(sys.argv[1]) and ok
    sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Transcribe the RRULE examples of RFC 5545 §3.8.5.3 into an explicit
fixture file (tests/fixtures/rfc5545_examples.txt).

Each EXAMPLES entry copies the DTSTART / RRULE / EXDATE lines and the
"==>" result notation of the RFC (vendored at ../rfc5545.txt) by hand.
This script only expands that notation ("September 2-11", "EDT") into one
timestamp per line; it computes nothing about recurrence.

Where the RFC's list contains an ellipsis ("..."), only the part before the
first ellipsis is transcribed and the fixture is marked "prefix": the
expansion must start with exactly those instances.

Example 33 uses the UNTIL value corrected by verified erratum 3883.
"""

MONTHS = {m: i for i, m in enumerate(
    "January February March April May June July August September October "
    "November December".split(), 1)}
OFF = {"EDT": "-04:00", "EST": "-05:00"}


def days(spec):
    out = []
    for part in spec.split(","):
        part = part.strip()
        if "-" in part:
            a, b = part.split("-")
            out.extend(range(int(a), int(b) + 1))
        else:
            out.append(int(part))
    return out


def expand(groups):
    """groups: list of (year, tz, time, "Month d,d;Month d-d")."""
    res = []
    for year, tz, time, spec in groups:
        for chunk in spec.split(";"):
            chunk = chunk.strip()
            if not chunk:
                continue
            name, ds = chunk.split(" ", 1)
            for d in days(ds):
                res.append(f"{year:04d}-{MONTHS[name]:02d}-{d:02d}T{time}:00{OFF[tz]}")
    return res


def times(year, month, day, tz, hhmm_list):
    return [f"{year:04d}-{month:02d}-{day:02d}T{t}:00{OFF[tz]}" for t in hhmm_list]


NY = "DTSTART;TZID=America/New_York:"
EXAMPLES = [
    ("Daily for 10 occurrences", [NY + "19970902T090000", "RRULE:FREQ=DAILY;COUNT=10"],
     "complete", expand([(1997, "EDT", "09:00", "September 2-11")])),
    ("Daily until December 24, 1997", [NY + "19970902T090000", "RRULE:FREQ=DAILY;UNTIL=19971224T000000Z"],
     "complete", expand([(1997, "EDT", "09:00", "September 2-30;October 1-25"),
                         (1997, "EST", "09:00", "October 26-31;November 1-30;December 1-23")])),
    ("Every other day - forever", [NY + "19970902T090000", "RRULE:FREQ=DAILY;INTERVAL=2"],
     "prefix", expand([(1997, "EDT", "09:00", "September 2,4,6,8")])),
    ("Every 10 days, 5 occurrences", [NY + "19970902T090000", "RRULE:FREQ=DAILY;INTERVAL=10;COUNT=5"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,12,22;October 2,12")])),
    ("Every day in January, for 3 years (YEARLY form)",
     ["DTSTART;TZID=America/New_York:19980101T090000",
      "RRULE:FREQ=YEARLY;UNTIL=20000131T140000Z;BYMONTH=1;BYDAY=SU,MO,TU,WE,TH,FR,SA"],
     "complete", expand([(1998, "EST", "09:00", "January 1-31"), (1999, "EST", "09:00", "January 1-31"),
                         (2000, "EST", "09:00", "January 1-31")])),
    ("Every day in January, for 3 years (DAILY form)",
     [NY + "19980101T090000", "RRULE:FREQ=DAILY;UNTIL=20000131T140000Z;BYMONTH=1"],
     "complete", expand([(1998, "EST", "09:00", "January 1-31"), (1999, "EST", "09:00", "January 1-31"),
                         (2000, "EST", "09:00", "January 1-31")])),
    ("Weekly for 10 occurrences", [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;COUNT=10"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,9,16,23,30;October 7,14,21"),
                         (1997, "EST", "09:00", "October 28;November 4")])),
    ("Weekly until December 24, 1997", [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;UNTIL=19971224T000000Z"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,9,16,23,30;October 7,14,21"),
                         (1997, "EST", "09:00", "October 28;November 4,11,18,25;December 2,9,16,23")])),
    ("Every other week - forever", [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;INTERVAL=2;WKST=SU"],
     "prefix", expand([(1997, "EDT", "09:00", "September 2,16,30;October 14"),
                       (1997, "EST", "09:00", "October 28;November 11,25;December 9,23"),
                       (1998, "EST", "09:00", "January 6,20;February 3,17")])),
    ("Weekly on Tuesday and Thursday for five weeks (UNTIL form)",
     [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;UNTIL=19971007T000000Z;WKST=SU;BYDAY=TU,TH"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,4,9,11,16,18,23,25,30;October 2")])),
    ("Weekly on Tuesday and Thursday for five weeks (COUNT form)",
     [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;COUNT=10;WKST=SU;BYDAY=TU,TH"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,4,9,11,16,18,23,25,30;October 2")])),
    ("Every other week on Monday, Wednesday, and Friday until December 24, 1997",
     [NY + "19970901T090000", "RRULE:FREQ=WEEKLY;INTERVAL=2;UNTIL=19971224T000000Z;WKST=SU;BYDAY=MO,WE,FR"],
     "complete", expand([(1997, "EDT", "09:00", "September 1,3,5,15,17,19,29;October 1,3,13,15,17"),
                         (1997, "EST", "09:00", "October 27,29,31;November 10,12,14,24,26,28;December 8,10,12,22")])),
    ("Every other week on Tuesday and Thursday, for 8 occurrences",
     [NY + "19970902T090000", "RRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=8;WKST=SU;BYDAY=TU,TH"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,4,16,18,30;October 2,14,16")])),
    ("Monthly on the first Friday for 10 occurrences",
     [NY + "19970905T090000", "RRULE:FREQ=MONTHLY;COUNT=10;BYDAY=1FR"],
     "complete", expand([(1997, "EDT", "09:00", "September 5;October 3"),
                         (1997, "EST", "09:00", "November 7;December 5"),
                         (1998, "EST", "09:00", "January 2;February 6;March 6;April 3"),
                         (1998, "EDT", "09:00", "May 1;June 5")])),
    ("Monthly on the first Friday until December 24, 1997",
     [NY + "19970905T090000", "RRULE:FREQ=MONTHLY;UNTIL=19971224T000000Z;BYDAY=1FR"],
     "complete", expand([(1997, "EDT", "09:00", "September 5;October 3"),
                         (1997, "EST", "09:00", "November 7;December 5")])),
    ("Every other month on the first and last Sunday of the month for 10 occurrences",
     [NY + "19970907T090000", "RRULE:FREQ=MONTHLY;INTERVAL=2;COUNT=10;BYDAY=1SU,-1SU"],
     "complete", expand([(1997, "EDT", "09:00", "September 7,28"), (1997, "EST", "09:00", "November 2,30"),
                         (1998, "EST", "09:00", "January 4,25;March 1,29"), (1998, "EDT", "09:00", "May 3,31")])),
    ("Monthly on the second-to-last Monday of the month for 6 months",
     [NY + "19970922T090000", "RRULE:FREQ=MONTHLY;COUNT=6;BYDAY=-2MO"],
     "complete", expand([(1997, "EDT", "09:00", "September 22;October 20"),
                         (1997, "EST", "09:00", "November 17;December 22"),
                         (1998, "EST", "09:00", "January 19;February 16")])),
    ("Monthly on the third-to-the-last day of the month, forever",
     [NY + "19970928T090000", "RRULE:FREQ=MONTHLY;BYMONTHDAY=-3"],
     "prefix", expand([(1997, "EDT", "09:00", "September 28"),
                       (1997, "EST", "09:00", "October 29;November 28;December 29"),
                       (1998, "EST", "09:00", "January 29;February 26")])),
    ("Monthly on the 2nd and 15th of the month for 10 occurrences",
     [NY + "19970902T090000", "RRULE:FREQ=MONTHLY;COUNT=10;BYMONTHDAY=2,15"],
     "complete", expand([(1997, "EDT", "09:00", "September 2,15;October 2,15"),
                         (1997, "EST", "09:00", "November 2,15;December 2,15"),
                         (1998, "EST", "09:00", "January 2,15")])),
    ("Monthly on the first and last day of the month for 10 occurrences",
     [NY + "19970930T090000", "RRULE:FREQ=MONTHLY;COUNT=10;BYMONTHDAY=1,-1"],
     "complete", expand([(1997, "EDT", "09:00", "September 30;October 1"),
                         (1997, "EST", "09:00", "October 31;November 1,30;December 1,31"),
                         (1998, "EST", "09:00", "January 1,31;February 1")])),
    ("Every 18 months on the 10th thru 15th of the month for 10 occurrences",
     [NY + "19970910T090000", "RRULE:FREQ=MONTHLY;INTERVAL=18;COUNT=10;BYMONTHDAY=10,11,12,13,14,15"],
     "complete", expand([(1997, "EDT", "09:00", "September 10,11,12,13,14,15"),
                         (1999, "EST", "09:00", "March 10,11,12,13")])),
    ("Every Tuesday, every other month",
     [NY + "19970902T090000", "RRULE:FREQ=MONTHLY;INTERVAL=2;BYDAY=TU"],
     "prefix", expand([(1997, "EDT", "09:00", "September 2,9,16,23,30"),
                       (1997, "EST", "09:00", "November 4,11,18,25"),
                       (1998, "EST", "09:00", "January 6,13,20,27;March 3,10,17,24,31")])),
    ("Yearly in June and July for 10 occurrences",
     [NY + "19970610T090000", "RRULE:FREQ=YEARLY;COUNT=10;BYMONTH=6,7"],
     "complete", expand([(y, "EDT", "09:00", "June 10;July 10") for y in range(1997, 2002)])),
    ("Every other year on January, February, and March for 10 occurrences",
     [NY + "19970310T090000", "RRULE:FREQ=YEARLY;INTERVAL=2;COUNT=10;BYMONTH=1,2,3"],
     "complete", expand([(1997, "EST", "09:00", "March 10")] +
                        [(y, "EST", "09:00", "January 10;February 10;March 10") for y in (1999, 2001, 2003)])),
    ("Every third year on the 1st, 100th, and 200th day for 10 occurrences",
     [NY + "19970101T090000", "RRULE:FREQ=YEARLY;INTERVAL=3;COUNT=10;BYYEARDAY=1,100,200"],
     "complete", expand([(1997, "EST", "09:00", "January 1"), (1997, "EDT", "09:00", "April 10;July 19"),
                         (2000, "EST", "09:00", "January 1"), (2000, "EDT", "09:00", "April 9;July 18"),
                         (2003, "EST", "09:00", "January 1"), (2003, "EDT", "09:00", "April 10;July 19"),
                         (2006, "EST", "09:00", "January 1")])),
    ("Every 20th Monday of the year, forever",
     [NY + "19970519T090000", "RRULE:FREQ=YEARLY;BYDAY=20MO"],
     "prefix", expand([(1997, "EDT", "09:00", "May 19"), (1998, "EDT", "09:00", "May 18"),
                       (1999, "EDT", "09:00", "May 17")])),
    ("Monday of week number 20 (where the default start of the week is Monday), forever",
     [NY + "19970512T090000", "RRULE:FREQ=YEARLY;BYWEEKNO=20;BYDAY=MO"],
     "prefix", expand([(1997, "EDT", "09:00", "May 12"), (1998, "EDT", "09:00", "May 11"),
                       (1999, "EDT", "09:00", "May 17")])),
    ("Every Thursday in March, forever",
     [NY + "19970313T090000", "RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=TH"],
     "prefix", expand([(1997, "EST", "09:00", "March 13,20,27"), (1998, "EST", "09:00", "March 5,12,19,26"),
                       (1999, "EST", "09:00", "March 4,11,18,25")])),
    ("Every Thursday, but only during June, July, and August, forever",
     [NY + "19970605T090000", "RRULE:FREQ=YEARLY;BYDAY=TH;BYMONTH=6,7,8"],
     "prefix", expand([(1997, "EDT", "09:00", "June 5,12,19,26;July 3,10,17,24,31;August 7,14,21,28"),
                       (1998, "EDT", "09:00", "June 4,11,18,25;July 2,9,16,23,30;August 6,13,20,27"),
                       (1999, "EDT", "09:00", "June 3,10,17,24;July 1,8,15,22,29;August 5,12,19,26")])),
    ("Every Friday the 13th, forever",
     [NY + "19970902T090000", "EXDATE;TZID=America/New_York:19970902T090000",
      "RRULE:FREQ=MONTHLY;BYDAY=FR;BYMONTHDAY=13"],
     "prefix", expand([(1998, "EST", "09:00", "February 13;March 13;November 13"),
                       (1999, "EDT", "09:00", "August 13"), (2000, "EDT", "09:00", "October 13")])),
    ("The first Saturday that follows the first Sunday of the month, forever",
     [NY + "19970913T090000", "RRULE:FREQ=MONTHLY;BYDAY=SA;BYMONTHDAY=7,8,9,10,11,12,13"],
     "prefix", expand([(1997, "EDT", "09:00", "September 13;October 11"),
                       (1997, "EST", "09:00", "November 8;December 13"),
                       (1998, "EST", "09:00", "January 10;February 7;March 7"),
                       (1998, "EDT", "09:00", "April 11;May 9;June 13")])),
    ("Every 4 years, the first Tuesday after a Monday in November, forever (U.S. Presidential Election day)",
     ["DTSTART;TZID=America/New_York:19961105T090000",
      "RRULE:FREQ=YEARLY;INTERVAL=4;BYMONTH=11;BYDAY=TU;BYMONTHDAY=2,3,4,5,6,7,8"],
     "prefix", expand([(1996, "EST", "09:00", "November 5"), (2000, "EST", "09:00", "November 7"),
                       (2004, "EST", "09:00", "November 2")])),
    ("The third instance into the month of one of Tuesday, Wednesday, or Thursday, for the next 3 months",
     [NY + "19970904T090000", "RRULE:FREQ=MONTHLY;COUNT=3;BYDAY=TU,WE,TH;BYSETPOS=3"],
     "complete", expand([(1997, "EDT", "09:00", "September 4;October 7"), (1997, "EST", "09:00", "November 6")])),
    ("The second-to-last weekday of the month",
     [NY + "19970929T090000", "RRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-2"],
     "prefix", expand([(1997, "EDT", "09:00", "September 29"),
                       (1997, "EST", "09:00", "October 30;November 27;December 30"),
                       (1998, "EST", "09:00", "January 29;February 26;March 30")])),
    ("Every 3 hours from 9:00 AM to 5:00 PM on a specific day (UNTIL as corrected by erratum 3883)",
     [NY + "19970902T090000", "RRULE:FREQ=HOURLY;INTERVAL=3;UNTIL=19970902T210000Z"],
     "complete", times(1997, 9, 2, "EDT", ["09:00", "12:00", "15:00"])),
    ("Every 15 minutes for 6 occurrences",
     [NY + "19970902T090000", "RRULE:FREQ=MINUTELY;INTERVAL=15;COUNT=6"],
     "complete", times(1997, 9, 2, "EDT", ["09:00", "09:15", "09:30", "09:45", "10:00", "10:15"])),
    ("Every hour and a half for 4 occurrences",
     [NY + "19970902T090000", "RRULE:FREQ=MINUTELY;INTERVAL=90;COUNT=4"],
     "complete", times(1997, 9, 2, "EDT", ["09:00", "10:30", "12:00", "13:30"])),
    ("Every 20 minutes from 9:00 AM to 4:40 PM every day (DAILY form)",
     [NY + "19970902T090000", "RRULE:FREQ=DAILY;BYHOUR=9,10,11,12,13,14,15,16;BYMINUTE=0,20,40"],
     "prefix", times(1997, 9, 2, "EDT", ["09:00", "09:20", "09:40", "10:00", "10:20"])),
    ("Every 20 minutes from 9:00 AM to 4:40 PM every day (MINUTELY form)",
     [NY + "19970902T090000", "RRULE:FREQ=MINUTELY;INTERVAL=20;BYHOUR=9,10,11,12,13,14,15,16"],
     "prefix", times(1997, 9, 2, "EDT", ["09:00", "09:20", "09:40", "10:00", "10:20"])),
    ("An example where the days generated makes a difference because of WKST (WKST=MO)",
     [NY + "19970805T090000", "RRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=MO"],
     "complete", expand([(1997, "EDT", "09:00", "August 5,10,19,24")])),
    ("Changing only WKST from MO to SU, yields different results",
     [NY + "19970805T090000", "RRULE:FREQ=WEEKLY;INTERVAL=2;COUNT=4;BYDAY=TU,SU;WKST=SU"],
     "complete", expand([(1997, "EDT", "09:00", "August 5,17,19,31")])),
    ("An example where an invalid date (i.e., February 30) is ignored",
     [NY + "20070115T090000", "RRULE:FREQ=MONTHLY;BYMONTHDAY=15,30;COUNT=5"],
     "complete", expand([(2007, "EST", "09:00", "January 15,30"), (2007, "EST", "09:00", "February 15"),
                         (2007, "EDT", "09:00", "March 15,30")])),
]

if __name__ == "__main__":
    import os
    here = os.path.dirname(os.path.abspath(__file__))
    out = os.path.join(here, "..", "tests", "fixtures", "rfc5545_examples.txt")
    with open(out, "w", encoding="utf-8", newline="\n") as f:
        f.write("# Generated by tools/gen_rfc_fixtures.py from RFC 5545 §3.8.5.3 examples.\n")
        f.write("# Format: '=== title', property lines, '--- complete|prefix', expected instants.\n\n")
        for title, lines, mode, exp in EXAMPLES:
            f.write(f"=== {title}\n")
            for l in lines:
                f.write(l + "\n")
            f.write(f"--- {mode}\n")
            for e in exp:
                f.write(e + "\n")
            f.write("\n")
    print(f"wrote {len(EXAMPLES)} examples to {out}")

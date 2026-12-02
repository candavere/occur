# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""What python-dateutil's rrule does on a New York spring-forward gap
(docs/incompatibilities.md). Needs python-dateutil and Python 3.9+ (zoneinfo):

    python3 -m pip install python-dateutil
    python3 tools/compat/dateutil_gap.py

Prints each instance as dateutil returns it and as UTC, and the dateutil
version, so the observation can be repeated.
"""
import datetime as dt
from zoneinfo import ZoneInfo

import dateutil
from dateutil.rrule import rrulestr

NY = ZoneInfo("America/New_York")
UTC = dt.timezone.utc


def show(title, rule, start):
    print(title)
    for x in rrulestr(rule, dtstart=start):
        print(f"  {x.isoformat()}  ->  {x.astimezone(UTC).strftime('%Y-%m-%dT%H:%M:%SZ')}")


print(f"python-dateutil {dateutil.__version__}")
show("DAILY at 02:30 from 2026-03-07 (02:30 on 03-08 does not exist):",
     "FREQ=DAILY;COUNT=4", dt.datetime(2026, 3, 7, 2, 30, tzinfo=NY))
show("HOURLY from 2026-03-08 00:00 (02:00 does not exist):",
     "FREQ=HOURLY;COUNT=5", dt.datetime(2026, 3, 8, 0, 0, tzinfo=NY))
show("WEEKLY;BYDAY=MO from Thursday 2026-01-01 (DTSTART does not match):",
     "FREQ=WEEKLY;BYDAY=MO;COUNT=3", dt.datetime(2026, 1, 1, 9, 0))

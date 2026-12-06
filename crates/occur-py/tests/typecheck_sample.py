# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Type-checked with mypy --strict and pyright (scripts/py_test.sh): uses
the public API as a program would, against the stubs in python/occur/."""
import datetime as dt
from typing import List, Optional, Tuple

import occur
from occur.dateutil import DAILY, MO, rrule, rruleset, rrulestr


def layer1() -> List[str]:
    return [str(t) for t in occur.parse("FREQ=DAILY;COUNT=2", "20260105T090000")]


def queries(s: occur.RecurrenceSet) -> Tuple[Optional[occur.Instant], List[occur.Instant]]:
    a = s.after(dt.datetime(2026, 1, 1), inc=True)
    b = s.between(dt.date(2026, 1, 1), dt.date(2026, 2, 1))
    return a, b


def options() -> occur.RecurrenceSet:
    return occur.RecurrenceSet(
        "DTSTART:20260105T090000\nRRULE:FREQ=DAILY",
        compat="dateutil",
        gap="skip",
        step_budget=1000,
        limit=10,
        ignore_unknown=True,
    )


def errors() -> str:
    try:
        occur.parse("FREQ=DAILY;;", "20260105T090000")
    except occur.RuleError as e:
        d = e.details()
        return f"{e.kind} {d['position']}"
    return ""


def overrides(s: occur.RecurrenceSet) -> Optional[occur.Instant]:
    s2 = s.with_override("20260106T090000", None, this_and_future=False)
    for o in s2.overrides:
        return o.start
    for i in s2.instances():
        return i.recurrence_id
    return s2.nth(0)


def drop_in() -> int:
    r = rrule(DAILY, dtstart=dt.datetime(2026, 1, 5), count=3, byweekday=[MO])
    rs = rruleset()
    rs.rrule(r)
    rs.exdate(dt.datetime(2026, 1, 5))
    x = rrulestr("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=2")
    return len(list(r)) + rs.count() + len(list(x))


def text() -> str:
    return occur.rule_to_text("FREQ=DAILY") + occur.to_jcal("FREQ=DAILY") + occur.tzdb_version()

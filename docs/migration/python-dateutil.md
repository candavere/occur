<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# From python-dateutil

For code that uses `dateutil.rrule`. The Python package `occur`
(`crates/occur-py`) is **experimental and unpublished**: nothing is on
PyPI, so build it from the repository
([crates/occur-py/README.md](../../crates/occur-py/README.md)). Every
Python block on this page runs in the package's test suite
(`crates/occur-py/tests/test_docs.py`), one page in one namespace, with
python-dateutil installed so the two libraries can be compared.

## Change the import

`occur.dateutil` has `rrule`, `rruleset`, `rrulestr`, the frequency
constants and the weekdays, with python-dateutil's arguments and
conventions (iteration, indexing, `before`, `after`, `between`, `xafter`,
`count`, `in`), read with the `dateutil` compatibility preset.

```python
import datetime as dt

from dateutil import rrule as du
from occur.dateutil import rrule, WEEKLY, MO, WE   # was: from dateutil.rrule import ...

start = dt.datetime(2026, 1, 5, 9, 0)
ours = list(rrule(WEEKLY, dtstart=start, count=4, byweekday=(MO, WE)))
theirs = list(du.rrule(du.WEEKLY, dtstart=start, count=4, byweekday=(du.MO, du.WE)))
assert ours == theirs
assert ours[1] == dt.datetime(2026, 1, 7, 9, 0)
```

## Queries

```python
from occur.dateutil import DAILY

r = rrule(DAILY, dtstart=start)
assert r[10] == dt.datetime(2026, 1, 15, 9, 0)
assert r.after(dt.datetime(2026, 3, 1)) == dt.datetime(2026, 3, 1, 9, 0)
assert len(r.between(dt.datetime(2026, 3, 1), dt.datetime(2026, 3, 4))) == 3
```

`between` here is python-dateutil's: strictly between, or inclusive with
`inc=True`. (Occur's Rust `between` is half-open, `[start, end)`.)

## Text with a TZID

`rrulestr` reads DTSTART, RRULE, RDATE and EXDATE lines. Zoned instances
carry `zoneinfo.ZoneInfo`:

```python
from zoneinfo import ZoneInfo
from occur.dateutil import rrulestr

s = rrulestr("DTSTART;TZID=Europe/Berlin:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3")
days = list(s)
assert days[0] == dt.datetime(2026, 1, 5, 9, 0, tzinfo=ZoneInfo("Europe/Berlin"))
assert len(days) == 3
```

## dtstart is required

python-dateutil starts at the current time when `dtstart` is missing.
Occur never assumes a start:

```python
try:
    rrule(DAILY, count=3)
except TypeError as e:
    assert "dtstart" in str(e)
else:
    raise AssertionError("dtstart should be required")
```

## The native API

Once the import works, the native API gives more: `occur.parse(rule,
dtstart)` (the Layer 1 call), `occur.RecurrenceSet` with `iter_rev`,
`nth_or_end`, `end_reason`, RECURRENCE-ID overrides, and errors whose
`str(e)` is one line and whose `e.details()` has the property, the rule
part and the RFC section.

```python
import occur

got = list(occur.parse("FREQ=DAILY;COUNT=2", "TZID=Europe/Berlin:20260105T090000"))
assert got[1] == dt.datetime(2026, 1, 6, 9, 0, tzinfo=ZoneInfo("Europe/Berlin"))

try:
    occur.parse("FREQ=DAILY;;COUNT=2", "20260105T090000")
except occur.OccurError as e:
    assert "\n" not in str(e)
    assert e.details()["property"] == "RRULE"
else:
    raise AssertionError("the empty rule part should be an error")
```

## Where the answers differ

The differences are measured by
`crates/occur-py/tests/test_dateutil_compat.py` (777 conformance/v1 cases;
147 differ, each listed with its class) and described in
[Incompatibilities](../incompatibilities.md#python-dateutil-drop-in-occurdateutil).
In short: rules RFC 5545 forbids raise `occur.RuleError`; DST gaps follow
Occur's `gap` policy (`"shift"` by default); `byeaster` and `rrulestr`'s
`ignoretz`, `tzids` and `tzinfos` are not supported; all rules of one
`rruleset` share one DTSTART; BYSETPOS in a first WEEKLY period that
starts before DTSTART is counted over the whole period (`SetPosPolicy` is
not implemented).

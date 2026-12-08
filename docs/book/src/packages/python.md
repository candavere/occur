<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# occur (Python)

The C, Python and WebAssembly bindings in this repository are experimental,
unpublished, and not supported yet. Python bindings for the Occur Rust library
expand iCalendar recurrence rules (RFC 5545 `RRULE`, `RDATE`, `EXDATE`) into
`datetime` values, with a defined answer for every DST gap and overlap. Nothing
is on PyPI; build it from this directory. The Rust crates are the supported
surface.

```python
import occur

for t in occur.parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"):
    print(t)  # 2026-01-05 09:00:00+01:00, then the 7th, 12th and 14th
```

The start (DTSTART) is required; Occur never assumes "now". It is a
DTSTART value string (`"20260105T090000"` floating, `"20260105T090000Z"`
UTC, `"TZID=Europe/Berlin:20260105T090000"` zoned, `"VALUE=DATE:20260105"`
all-day), a `datetime.datetime` (naive, `zoneinfo.ZoneInfo` or UTC) or a
`datetime.date`.

## Common tasks

```python
import datetime as dt
import occur

s = occur.RecurrenceSet(
    "DTSTART;TZID=America/New_York:20260307T023000\n"
    "RRULE:FREQ=DAILY;COUNT=5\n"
    "EXDATE;TZID=America/New_York:20260309T023000",
    gap="shift",            # or "skip"; DST-gap times (ADR-0005)
    compat="strict",        # or a preset: occur.COMPAT_PRESETS
    step_budget=None,       # the default budget (ADR-0063)
    limit=None,             # between() raises LimitExceeded past 100,000
)
list(s)                     # datetime values with zoneinfo.ZoneInfo
s.between(dt.datetime(2026, 3, 8, tzinfo=dt.timezone.utc),
          dt.datetime(2026, 3, 11, tzinfo=dt.timezone.utc), inc=True)
s.after(dt.datetime(2026, 3, 8, tzinfo=dt.timezone.utc))
list(s.iter_rev())          # needs COUNT or UNTIL
s.nth_or_end(10)            # (None, "beyond-count"): every RRULE has COUNT
s2 = s.with_override("TZID=America/New_York:20260308T033000", None)  # cancel one
s2.overrides, list(s2.instances())    # with RECURRENCE-IDs
occur.rule_to_text("FREQ=WEEKLY;INTERVAL=2;BYDAY=TU,TH")  # English only
```

Instances are `datetime.datetime` (zoned: `zoneinfo.ZoneInfo`; UTC:
`datetime.timezone.utc`; floating: naive) or `datetime.date` for
`VALUE=DATE`. A zoned instance is built from Occur's own local time and
offset; when Python's tz database disagrees with Occur's bundled one
(`occur.tzdb_version()`) the instant is kept. On Windows the package
depends on `tzdata` for `zoneinfo`.

Errors are `occur.OccurError` (a `ValueError`) or a subclass
(`RuleError`, `InvalidValueError`, `UnsupportedError`, `UnboundedError`,
`OutOfRangeError`, `StepBudgetExceeded`, `LimitExceeded`, `UsageError`).
`str(e)` is one plain line; `e.details()` has the property, the rule part
position and the RFC reference.

## Replacing python-dateutil

```python
from occur.dateutil import rrule, rruleset, rrulestr, DAILY, MO   # was: from dateutil.rrule import ...
```

`rrule`, `rruleset` and `rrulestr` take python-dateutil's arguments and
answer iteration, indexing, `before`, `after`, `between`, `xafter`, `count`
and `in` with python-dateutil's conventions (the `dateutil` compat preset).
The differences (a required `dtstart`, rules RFC 5545 forbids, `byeaster`,
DST gaps, one DTSTART per `rruleset`) are listed in
[docs/incompatibilities.md](../incompatibilities.md#python-dateutil-drop-in-occurdateutil).

## Building and testing

```console
$ python3 -m venv .venv && . .venv/bin/activate
$ pip install maturin pytest python-dateutil mypy
$ maturin develop            # from crates/occur-py
$ pytest crates/occur-py/tests
```

`sh scripts/py_test.sh` (from the repository root) builds the module with
cargo, runs the tests, and type-checks the stubs with mypy and pyright when
they are installed. Wheels are abi3 for CPython 3.9 and later; the module
also declares itself safe for free-threaded CPython 3.13t, where a wheel is
version-specific (abi3 does not exist there). Expansion releases the GIL.

Licensed under the [Apache License, Version 2.0](https://github.com/candavere/occur/blob/main/crates/occur-py/LICENSE). See the
[guide](../guide.md#what-it-doesnt-do) for what Occur does not do.

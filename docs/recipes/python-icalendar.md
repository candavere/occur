<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Python: with the icalendar package

The [`icalendar`](https://pypi.org/project/icalendar/) package reads
`.ics` files; Occur expands the recurrence of each event. The Python
package `occur` is **experimental and unpublished**
([crates/occur-py/README.md](../../crates/occur-py/README.md)). The Python
block on this page runs in the package's test suite
(`crates/occur-py/tests/test_docs.py`, checked with icalendar 7.3.2 on newer
Python and 6.3.2 on the Python 3.9 floor; the page is skipped when
icalendar is not installed).

`icalendar` writes a property back as a content line with
`content_line`, so the recurrence set is the event's `DTSTART`, `RRULE`,
`RDATE` and `EXDATE` lines (an event can have several `EXDATE` or `RDATE`
properties, which `icalendar` returns as a list):

```python
import datetime as dt
from zoneinfo import ZoneInfo

import icalendar
import occur

ics = (
    "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:standup\r\n"
    "DTSTART;TZID=Europe/Paris:20260105T093000\r\n"
    "RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=4\r\n"
    "EXDATE;TZID=Europe/Paris:20260107T093000\r\n"
    "END:VEVENT\r\nEND:VCALENDAR\r\n"
)


def recurrence_lines(event):
    lines = []
    for name in ("DTSTART", "RRULE", "RDATE", "EXDATE"):
        values = event.get(name)
        if values is None:
            continue
        for v in values if isinstance(values, list) else [values]:
            lines.append(str(event.content_line(name, v)))
    return "\n".join(lines)


for event in icalendar.Calendar.from_ical(ics).walk("VEVENT"):
    s = occur.RecurrenceSet(recurrence_lines(event))
    got = list(s)

paris = ZoneInfo("Europe/Paris")
assert got == [
    dt.datetime(2026, 1, 5, 9, 30, tzinfo=paris),
    dt.datetime(2026, 1, 9, 9, 30, tzinfo=paris),
    dt.datetime(2026, 1, 12, 9, 30, tzinfo=paris),
]
```

The rule has four instances and the EXDATE removes Wednesday 7 January.
A moved instance (a `VEVENT` with a `RECURRENCE-ID`) becomes
`s.with_override(recurrence_id, new_start)`, both DTSTART-style strings;
`None` as the new start cancels the instance. The separate
`recurring-ical-events` package also expands recurrences for `icalendar`;
this page only shows how to hand an event to Occur.

<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Rust: with a calendar parser (ical, icalendar, calcard)

Occur expands recurrence sets and does not read `.ics` files
([ADR-0001](../adr/0001-scope-and-cuts.md)). A calendar parser reads the
file; Occur needs four properties of each event (`DTSTART`, `RRULE`,
`RDATE`, `EXDATE`) as content lines, plus each moved instance's
`RECURRENCE-ID` and `DTSTART`.

The tested example on this page uses [`ical`](https://crates.io/crates/ical)
0.11, a dev-dependency of Occur's example only. The Rust block is compiled
and run as a doc-test.

## Moved instances with `ical`

An event with a `RECURRENCE-ID` replaces one instance of the event with
the same `UID`. This recipe builds the set from the main component and
turns every other component into an `Override`:

```rust
use occur::sets::{Override, Range, RecurrenceSet, parse_dtstart};

let ics = "BEGIN:VCALENDAR\r\n\
BEGIN:VEVENT\r\nUID:standup\r\nDTSTART;TZID=Europe/Paris:20260105T093000\r\n\
RRULE:FREQ=DAILY;COUNT=3\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:standup\r\nRECURRENCE-ID;TZID=Europe/Paris:20260106T093000\r\n\
DTSTART;TZID=Europe/Paris:20260106T110000\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

// One property back as a content line: NAME;PARAM=V:VALUE.
fn line(p: &ical::property::Property) -> String {
    let params: String = (p.params.iter().flatten())
        .map(|(k, v)| format!(";{k}={}", v.join(",")))
        .collect();
    format!("{}{params}:{}", p.name, p.value.as_deref().unwrap_or(""))
}

let mut base = Vec::new();
let mut moved = Vec::new();
for cal in ical::IcalParser::new(ics.as_bytes()) {
    for event in cal?.events {
        let find = |name: &str| event.properties.iter().find(|p| p.name == name);
        if let Some(rid) = find("RECURRENCE-ID") {
            let start = find("DTSTART").expect("an override has a DTSTART");
            moved.push((line(rid).replacen("RECURRENCE-ID", "DTSTART", 1), line(start)));
        } else {
            for p in &event.properties {
                if ["DTSTART", "RRULE", "RDATE", "EXDATE"].contains(&p.name.as_str()) {
                    base.push(line(p));
                }
            }
        }
    }
}
let mut set = RecurrenceSet::parse(&base.join("\n"))?;
for (rid, start) in moved {
    set = set.with_override(Override::new(
        parse_dtstart(&rid)?,
        parse_dtstart(&start)?,
        Range::ThisInstance,
    ))?;
}
let got: Vec<String> = set.iter()?.map(|o| o.to_string()).collect();
assert_eq!(got, [
    "2026-01-05T09:30:00+01:00[Europe/Paris]",
    "2026-01-06T11:00:00+01:00[Europe/Paris]",
    "2026-01-07T09:30:00+01:00[Europe/Paris]",
]);
# Ok::<(), Box<dyn std::error::Error>>(())
```

A `RECURRENCE-ID;RANGE=THISANDFUTURE` becomes `Range::ThisAndFuture`;
an override with `STATUS:CANCELLED` can be `Override::cancelled`. The
whole-file version without overrides is the
[.ics recipe](../ics-recipe.md).

## With `icalendar` or `calcard`

The same three steps apply with the
[`icalendar`](https://crates.io/crates/icalendar) or
[`calcard`](https://crates.io/crates/calcard) crates: find each event's
`DTSTART`, `RRULE`, `RDATE` and `EXDATE`, write each one back as one
content line with its parameters (the `TZID` matters), and pass the lines
to `RecurrenceSet::parse`. Neither crate is an Occur dependency, so no
example for them is compiled here; a `TZID` that is not an IANA name needs
the calendar's `VTIMEZONE` text passed along with the lines.

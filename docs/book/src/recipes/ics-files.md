<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Expanding the events of an `.ics` file

Occur expands recurrence sets; it does not read `.ics` files
([ADR-0001](../adr/0001-scope-and-cuts.md)). A small parser crate does that
part. This recipe uses [`ical`](https://crates.io/crates/ical) 0.11 (with
only its `ical` feature) to pull `DTSTART`, `RRULE`, `EXDATE` and `RDATE`
out of each `VEVENT`, writes them back as content lines, and hands them to
`RecurrenceSet::parse`. `ical` is a dev-dependency of the example only, not
an Occur feature.

The example is [`examples/ics_expand.rs`](https://github.com/candavere/occur/blob/main/examples/ics_expand.rs),
shown here without its header comments (inserted by
`scripts/gen_readme_examples.py`; cargo builds the example with the tests):

<!-- BEGIN GENERATED: ics-example -->
```rust
use std::{env, fs::File, io::BufReader};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args().nth(1).unwrap_or("examples/standup.ics".into());
    for cal in ical::IcalParser::new(BufReader::new(File::open(path)?)) {
        for event in cal?.events {
            let mut lines = Vec::new();
            for p in &event.properties {
                if !["DTSTART", "RRULE", "EXDATE", "RDATE"].contains(&p.name.as_str()) {
                    continue;
                }
                let params: String = (p.params.iter().flatten())
                    .map(|(k, v)| format!(";{k}={}", v.join(",")))
                    .collect();
                lines.push(format!(
                    "{}{params}:{}",
                    p.name,
                    p.value.as_deref().unwrap_or("")
                ));
            }
            for o in occur::sets::RecurrenceSet::parse(&lines.join("\n"))?
                .iter()?
                .take(20)
            {
                println!("{o}");
            }
        }
    }
    Ok(())
}
```
<!-- END GENERATED: ics-example -->

With [`examples/standup.ics`](https://github.com/candavere/occur/blob/main/examples/standup.ics):

```text
BEGIN:VCALENDAR
VERSION:2.0
PRODID:-//Occur//ics recipe//EN
BEGIN:VEVENT
UID:occur-recipe-standup-1
DTSTAMP:20260101T000000Z
SUMMARY:Standup
DTSTART;TZID=Europe/Berlin:20260105T093000
RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=6
EXDATE;TZID=Europe/Berlin:20260107T093000
RDATE;TZID=Europe/Berlin:20260110T110000
END:VEVENT
END:VCALENDAR
```

`cargo run --example ics_expand -- examples/standup.ics` prints the six
standups: the rule's six Monday, Wednesday and Friday instances, without
the EXDATE (Wednesday 7 January) and with the RDATE (Saturday 10 January):

```console
2026-01-05T09:30:00+01:00[Europe/Berlin]
2026-01-09T09:30:00+01:00[Europe/Berlin]
2026-01-10T11:00:00+01:00[Europe/Berlin]
2026-01-12T09:30:00+01:00[Europe/Berlin]
2026-01-14T09:30:00+01:00[Europe/Berlin]
2026-01-16T09:30:00+01:00[Europe/Berlin]
```

What the recipe does not handle, and a real program should:

- A `TZID` that is not an IANA name needs its `VTIMEZONE`. Occur parses
  `VTIMEZONE` blocks given in the same text (`BEGIN:VTIMEZONE` ...
  `END:VTIMEZONE`), so pass the calendar's `VTIMEZONE` components through
  as well.
- `RECURRENCE-ID` components (moved instances) become
  `RecurrenceSet::with_override` calls.
- More than one `RRULE` in one event is rejected unless
  `MultipleRrules::Union` is set.

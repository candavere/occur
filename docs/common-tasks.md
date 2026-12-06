<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Common tasks

Each task below starts from Layer 1 (`occur::parse`, `occur::next`) and
moves to the Layer 2 modules when it needs more. The table of every public
item and its layer is [API layers](API_LAYERS.md). Every Rust block on this
page is compiled and run as a doc-test.

## The next few dates of one rule

`occur::next` returns the first `n` instances; `occur::parse` returns them
all, lazily. The start (`DTSTART`) is always required.

```rust
let v = occur::next("FREQ=MONTHLY;BYDAY=1MO", "TZID=Europe/Berlin:20260105T090000", 3)?;
assert_eq!(v.len(), 3);
assert_eq!(v[0].to_string(), "2026-01-05T09:00:00+01:00[Europe/Berlin]");

// An all-day rule: the start is a DATE.
let days: Vec<String> = occur::parse("FREQ=YEARLY", "VALUE=DATE:20260219")?
    .take(2)
    .map(|d| d.to_string())
    .collect();
assert_eq!(days, ["2026-02-19", "2027-02-19"]);
# Ok::<(), occur::Error>(())
```

## Parse a whole recurrence set


A recurrence set is the `DTSTART`, `RRULE`, `RDATE` and `EXDATE` content
lines of one event, one per line. `RecurrenceSet::parse` reads them and
returns a typed error for anything RFC 5545 does not allow.

```rust
use occur::sets::RecurrenceSet;

let set = RecurrenceSet::parse(
    "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=5",
)?;
# let _ = set;
# Ok::<(), occur::Error>(())
```

## Iterate, jump, or ask for a window


`iter` lists instances in order, lazily:

```rust
# use occur::sets::RecurrenceSet;
let set = RecurrenceSet::parse(
    "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=5",
)?;
for occ in set.iter()? {
    println!("{occ}");
}
# Ok::<(), occur::Error>(())
```

```text
2026-03-07T02:30:00-05:00[America/New_York]
2026-03-08T03:30:00-04:00[America/New_York]
2026-03-09T02:30:00-04:00[America/New_York]
2026-03-10T02:30:00-04:00[America/New_York]
2026-03-11T02:30:00-04:00[America/New_York]
```

`nth` returns one instance by its 0-based index, without listing the ones
before it when the rule allows that:

```rust
# use occur::sets::RecurrenceSet;
let set = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR")?;
let tenth = set.nth(9)?.expect("the rule has no end");
assert_eq!(tenth.to_string(), "2026-01-21T09:00:00");
# Ok::<(), occur::Error>(())
```

`between` returns the instances in a half-open window `[start, end)`:

```rust
use occur::sets::{RecurrenceSet, parse_dtstart};

let set = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY")?;
let march = set.between(
    &parse_dtstart("20260301T000000")?,
    &parse_dtstart("20260401T000000")?,
)?;
assert_eq!(march.len(), 31);
# Ok::<(), occur::Error>(())
```

`contains`, `iter_rev` and `end_reason` complete the access API. Every call
is bounded by a step budget (`options::Options::with_step_budget`, default 2,000,000
periods) and returns `Error::StepBudgetExceeded` when it is spent.

## From the command line

Expand the first Monday and the last Friday of each month in Berlin:

<!-- BEGIN GENERATED: quick-cli -->
```console
$ occur --dtstart TZID=Europe/Berlin:20260105T090000 --rrule 'FREQ=MONTHLY;BYDAY=1MO,-1FR;COUNT=4'
2026-01-05T09:00:00+01:00[Europe/Berlin]
2026-01-30T09:00:00+01:00[Europe/Berlin]
2026-02-02T09:00:00+01:00[Europe/Berlin]
2026-02-27T09:00:00+01:00[Europe/Berlin]
```
<!-- END GENERATED: quick-cli -->

`occur --help` lists the common options and `occur --help-all` lists
`--between`, `--nth`, `--contains`, `--rev` and the other options.

## From an existing calendar parser

Occur does not read `.ics` files. Take the `DTSTART`, `RRULE`, `RDATE` and
`EXDATE` properties from the parser you already use, write each one back as a
content line (name, parameters, value), and pass the lines to
`RecurrenceSet::parse`. With the [`ical`](https://crates.io/crates/ical)
crate:

```rust
let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:standup\r\n\
DTSTART;TZID=Europe/Paris:20260105T093000\r\n\
RRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR;COUNT=3\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
for cal in ical::IcalParser::new(ics.as_bytes()) {
    for event in cal?.events {
        let mut lines = Vec::new();
        for p in &event.properties {
            if !["DTSTART", "RRULE", "EXDATE", "RDATE"].contains(&p.name.as_str()) {
                continue;
            }
            let params: String = (p.params.iter().flatten())
                .map(|(k, v)| format!(";{k}={}", v.join(",")))
                .collect();
            lines.push(format!("{}{params}:{}", p.name, p.value.as_deref().unwrap_or("")));
        }
        let set = occur::sets::RecurrenceSet::parse(&lines.join("\n"))?;
        assert_eq!(set.iter()?.count(), 3);
    }
}
# Ok::<(), Box<dyn std::error::Error>>(())
```

`ical` is not an Occur dependency; any parser that gives you property names,
parameters and values works the same way. The full recipe is
[examples/ics_expand.rs](https://github.com/candavere/occur/blob/main/examples/ics_expand.rs)
([walkthrough](https://github.com/candavere/occur/blob/main/docs/ics-recipe.md)).

More: the [Guide](guide.md) explains DST, calendars and errors; the
[Cookbook](cookbook.md) has reverse iteration, end reasons, overrides,
compatibility modes and step budgets; the [ecosystem recipes](recipes/README.md)
pair Occur with calendar parsers and time libraries; the migration guides
start from the [rrule crate](migration/rust-rrule.md),
[python-dateutil](migration/python-dateutil.md),
[rrule.js](migration/rrule-js.md), [libical](migration/libical.md) or
[JSCalendar](migration/rfc8984.md); the [Reference](reference/README.md)
has conformance, RFC notes, compatibility modes, benchmarks and security.

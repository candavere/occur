<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Cookbook

Short recipes for the questions that come after
[Common tasks](common-tasks.md). Each one uses the Layer 2 modules
(`occur::sets`, `occur::query`, `occur::options`, `occur::builder`); the
table of every public item and its layer is [API layers](API_LAYERS.md).
Every Rust block on this page is compiled and run as a doc-test.

## The last instances first

`iter_rev` walks a bounded set from its last instance back to DTSTART. A
set needs a COUNT or an UNTIL on every RRULE for that; an unbounded set is
refused with an error instead of walking to the year 9999.

```rust
use occur::sets::RecurrenceSet;

let set = RecurrenceSet::parse(
    "DTSTART;TZID=Europe/Berlin:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=4",
)?;
let last_two: Vec<String> = set.iter_rev()?.take(2).map(|o| o.to_string()).collect();
assert_eq!(
    last_two,
    ["2026-01-26T09:00:00+01:00[Europe/Berlin]", "2026-01-19T09:00:00+01:00[Europe/Berlin]"]
);

let open = RecurrenceSet::parse("DTSTART:20260105T090000\nRRULE:FREQ=WEEKLY")?;
assert!(open.iter_rev().is_err());
# Ok::<(), occur::Error>(())
```

## Why a set ended

`end_reason` says why a set has no more instances: its COUNT, its UNTIL,
the end of the supported range (year 9999), or a rule that can never match
again. `nth_or_end` answers an index and the reason together.

```rust
use occur::query::{EndReason, Nth};
use occur::sets::RecurrenceSet;

let set = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;COUNT=3")?;
assert_eq!(set.end_reason()?, EndReason::Count);
assert!(matches!(set.nth_or_end(2)?, Nth::Instance(_)));
assert!(!matches!(set.nth_or_end(3)?, Nth::Instance(_)));

let forever = RecurrenceSet::parse("DTSTART:20260101T090000\nRRULE:FREQ=YEARLY")?;
assert_eq!(forever.end_reason()?, EndReason::RangeEnd);
# Ok::<(), occur::Error>(())
```

## A moved or cancelled instance (RECURRENCE-ID)

An event that moves one instance has a second component with a
`RECURRENCE-ID` (which instance) and its own `DTSTART` (where it went).
Occur takes that pair as an `Override`; `Override::cancelled` drops an
instance. `instances()` keeps the RECURRENCE-ID next to each start
([ADR-0037](adr/0037-recurrence-id-overrides.md)).

```rust
use occur::sets::{Override, Range, RecurrenceSet, parse_dtstart};

let set = RecurrenceSet::parse(
    "DTSTART;TZID=Europe/Berlin:20260105T093000\nRRULE:FREQ=DAILY;COUNT=3",
)?
.with_override(Override::new(
    parse_dtstart("TZID=Europe/Berlin:20260106T093000")?,
    parse_dtstart("TZID=Europe/Berlin:20260106T140000")?,
    Range::ThisInstance,
))?
.with_override(Override::cancelled(parse_dtstart("TZID=Europe/Berlin:20260107T093000")?))?;

let moved: Vec<(String, String, bool)> = set
    .instances()?
    .map(|i| (i.start().to_string(), i.recurrence_id().to_string(), i.is_moved()))
    .collect();
assert_eq!(moved.len(), 2);
assert_eq!(moved[1].0, "2026-01-06T14:00:00+01:00[Europe/Berlin]");
assert_eq!(moved[1].1, "2026-01-06T09:30:00+01:00[Europe/Berlin]");
assert!(moved[1].2);
# Ok::<(), occur::Error>(())
```

## Read a rule the way another library does

Occur is strict RFC 5545 by default. A compatibility preset reads a rule
the way another library does, for the differences listed in
[Compatibility presets](compat.md); nothing changes unless you ask.

```rust
use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;

let text = "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2";
// RFC 5545: DTSTART (a Thursday) is the first instance.
let strict = RecurrenceSet::parse(text)?;
assert_eq!(strict.iter()?.next().unwrap().to_string(), "2026-01-01T09:00:00");
// python-dateutil, rrule.js and rust-rrule drop a DTSTART the rule does not produce.
let opts = Options::default().with_compat(Compat::dateutil());
let compat = RecurrenceSet::parse_with(text, &opts)?;
assert_eq!(compat.iter()?.next().unwrap().to_string(), "2026-01-05T09:00:00");
assert!(Compat::from_name("rrule-js").is_some());
# Ok::<(), occur::Error>(())
```

## Skip times that do not exist

On the day clocks go forward, 02:30 does not exist in New York. Occur
moves such a time forward by the gap (`GapPolicy::Shift`, the default,
[ADR-0005](adr/0005-gap-policy-shift-default.md)); `GapPolicy::Skip` drops
it instead; COUNT counts only the instances that are produced.

```rust
use occur::options::Options;
use occur::sets::RecurrenceSet;
use occur::tz::GapPolicy;

let text = "DTSTART;TZID=America/New_York:20260307T023000\nRRULE:FREQ=DAILY;COUNT=3";
let shifted: Vec<String> = RecurrenceSet::parse(text)?.iter()?.map(|o| o.to_string()).collect();
assert_eq!(shifted[1], "2026-03-08T03:30:00-04:00[America/New_York]");

let opts = Options::default().with_gap(GapPolicy::Skip);
let skipped: Vec<String> =
    RecurrenceSet::parse_with(text, &opts)?.iter()?.map(|o| o.to_string()).collect();
assert_eq!(skipped.len(), 3);
assert_eq!(skipped[1], "2026-03-09T02:30:00-04:00[America/New_York]");
# Ok::<(), occur::Error>(())
```

## Bound the work on untrusted input

Every query is bounded by a step budget
([ADR-0063](adr/0063-step-budget-contract.md)). Lower it for rules that
come from users; a spent budget is `ErrorKind::StepBudgetExceeded`, never a
hang. `between` also stops at a collection limit
(`options::DEFAULT_COLLECTION_LIMIT`).

```rust
use occur::ErrorKind;
use occur::options::Options;
use occur::sets::RecurrenceSet;

// A leap day that falls on a Monday: rare, so the walk is long.
let text = "DTSTART:20260101T000000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=29;BYDAY=MO";
let opts = Options::default().with_step_budget(10);
let set = RecurrenceSet::parse_with(text, &opts)?;
let err = set.nth(5).unwrap_err();
assert_eq!(err.kind(), ErrorKind::StepBudgetExceeded);
# Ok::<(), occur::Error>(())
```

## Build a rule in code, print it, write it back

`builder::Rule` builds an RRULE without string formatting. `to_text` is a
short English description (English only); `to_ics_lines` writes a set back
as content lines.

```rust
use occur::builder::{Freq, Rule};
use occur::sets::{RecurrenceSet, parse_dtstart};

let rule = Rule::builder(Freq::Weekly).interval(2).count(5).build()?;
assert_eq!(rule.to_string(), "FREQ=WEEKLY;COUNT=5;INTERVAL=2");
assert!(!rule.to_text().is_empty());

let set = RecurrenceSet::new(parse_dtstart("20260105T090000")?).with_rrule(rule)?;
let lines = set.to_ics_lines()?;
assert_eq!(lines[0], "DTSTART:20260105T090000");
assert_eq!(lines[1], "RRULE:FREQ=WEEKLY;COUNT=5;INTERVAL=2");
# Ok::<(), occur::Error>(())
```

## Errors: one line, then the details

`Display` is one plain line. `details()` has the property, the 1-based rule
part and the RFC section, for logs and for pointing at the mistake.

```rust
let Err(err) = occur::parse("FREQ=DAILY;;COUNT=3", "20260101T090000") else {
    unreachable!("the rule has an empty part")
};
assert_eq!(err.to_string(), "invalid RRULE: empty part (two semicolons in a row?)");
let d = err.details();
assert_eq!(d.property, Some("RRULE"));
assert_eq!(d.position, Some(2));
assert!(d.rfc.is_some());
# Ok::<(), occur::Error>(())
```

## Other calendars (RSCALE)

RFC 7529 rules such as `RSCALE=CHINESE` need the
[`occur-icu`](https://github.com/candavere/occur/blob/main/crates/occur-icu/README.md)
crate, which plugs ICU4X calendars in through
`Options::with_calendars`. Its README has the example, and the
[Guide](guide.md#dst-and-calendars) shows the command line.

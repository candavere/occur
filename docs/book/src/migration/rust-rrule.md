<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# From the rrule crate (rust-rrule)

For code that uses [rrule](https://crates.io/crates/rrule) 0.14. The
`rrule` lines are shown in comments; every Rust block on this page is
compiled and run as a doc-test against Occur only.

## The calls side by side

| rrule 0.14 | Occur |
|---|---|
| `let set: RRuleSet = text.parse()?` | `occur::sets::RecurrenceSet::parse(text)?` (DTSTART is required) |
| `set.into_iter()` | `set.iter()?` (lazy, typed end reason) |
| `set.all(n)` | `set.iter()?.take(n)` |
| `set.into_iter().nth(n)` | `set.nth(n)?`, closed form where the rule allows it |
| `set.after(a).before(b).all_unchecked()` (both bounds inclusive) | `set.between(&a, &b)?` (half-open `[a, b)`, collection limit) |
| `chrono::DateTime<rrule::Tz>` values | `occur::Occurrence` (zoned values are `jiff::Zoned`) |
| chrono-tz time zones | jiff's bundled tz database, `occur::tz::tzdb_version()` |
| none | `iter_rev`, `contains`, `end_reason`, RECURRENCE-ID overrides, RSCALE |

## Parse and list

```rust
use occur::sets::RecurrenceSet;

// rrule:  let set: rrule::RRuleSet = text.parse()?;
//         let first: Vec<_> = set.into_iter().take(3).collect();
let text = "DTSTART;TZID=America/New_York:20260105T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR";
let set = RecurrenceSet::parse(text)?;
let first: Vec<String> = set.iter()?.take(3).map(|o| o.to_string()).collect();
assert_eq!(first[0], "2026-01-05T09:00:00-05:00[America/New_York]");
assert_eq!(first[2], "2026-01-09T09:00:00-05:00[America/New_York]");
# Ok::<(), occur::Error>(())
```

## A window and an index

```rust
use occur::sets::{RecurrenceSet, parse_dtstart};

let set = RecurrenceSet::parse("DTSTART:20260101T090000Z\nRRULE:FREQ=DAILY")?;
// rrule:  set.after(lo).before(hi).all_unchecked()  (inclusive at both ends)
// Occur:  [lo, hi), so the instance at hi itself is not included.
let lo = parse_dtstart("20260301T090000Z")?;
let hi = parse_dtstart("20260305T090000Z")?;
assert_eq!(set.between(&lo, &hi)?.len(), 4);
// rrule:  set.into_iter().nth(10_000)
let far = set.nth(10_000)?.expect("the rule has no end");
assert_eq!(far.to_string(), "2053-05-19T09:00:00Z");
# Ok::<(), occur::Error>(())
```

## Read rules the way rrule does

rrule ports python-dateutil's algorithm. The `rust_rrule()` preset drops a
DTSTART the rule does not produce, accepts a UNTIL of another value type,
subtracts EXRULEs and takes the union of several RRULEs, as rrule does
([Compatibility presets](../reference/compat.md)):

```rust
use occur::options::{Compat, Options};
use occur::sets::RecurrenceSet;

let opts = Options::default().with_compat(Compat::rust_rrule());
let set = RecurrenceSet::parse_with(
    "DTSTART:20260101T090000\nRRULE:FREQ=WEEKLY;BYDAY=MO;COUNT=2",
    &opts,
)?;
let days: Vec<String> = set.iter()?.map(|o| o.to_string()).collect();
assert_eq!(days, ["2026-01-05T09:00:00", "2026-01-12T09:00:00"]);
# Ok::<(), occur::Error>(())
```

## Where the answers differ

Measured by `crates/occur-bench` (`compare`) and the seeded differential in
[tools/diff](https://github.com/candavere/occur/blob/main/tools/diff/README.md);
details in [Incompatibilities](../incompatibilities.md#the-rrule-crate-rust-rrule-0140):

- **The hourly spring-forward gap.** rrule returns the instant of a
  nonexistent hour twice; Occur returns it once. Not emulated: two
  instances with one key would break `nth`, `between`, `contains` and
  EXDATE (`DuplicatePreGap` is not implemented).
- **An RDATE equal to an RRULE instance.** rrule returns it twice; Occur
  once (a set has one member per instant, ADR-0013).
- **New York after 2099.** rrule's chrono-tz table ends in 2099 and stays
  on standard time; Occur applies the tz database's rule for later years.
- **A DTSTART in a DST gap or a repeated hour.** rrule rejects it ("not a
  valid datetime in local timezone"); Occur resolves it with its gap and
  fold policies ([ADR-0005](../adr/0005-gap-policy-shift-default.md),
  [ADR-0006](../adr/0006-fold-first-occurrence.md)).
- **BYSETPOS in a first WEEKLY period that starts before DTSTART.** rrule
  counts from DTSTART on; Occur counts the whole period (`SetPosPolicy` is
  not implemented).

Speed: measured on Apple Silicon; see
[Benchmarks](../reference/benchmarks.md) and the full table in
[docs/benchmark-rrule.md](../reference/benchmark-rrule.md).

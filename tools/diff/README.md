<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Differential harnesses (tools/diff)

Seeded random recurrence sets run through Occur and through other
implementations, compared case by case. `gen.py` draws the cases: zoned
DTSTARTs near DST transitions (New York, London, Berlin, Sydney, Lord Howe,
Santiago, Sao Paulo), some UTC and floating ones, RDATE and EXDATE values
(some on instances, some in gaps and folds), COUNT or UNTIL, BYSETPOS, and
the first 30 instances of each set. `run.py` runs each implementation through
a small adapter and Occur under the `Compat` preset that emulates it, then
sorts every disagreement into a class. A class is either a check on the
outputs or, for `dst`, a heuristic (both described below); a disagreement no
class explains is printed as `unclassified` with its case id. Nothing is
dropped: every case is counted as agree, differ (by class), or a reject.

These are development tools. They are not part of any published crate, are
not run by `cargo test`, and Occur's own tests do not depend on them.

## Licence note

The adapters call external libraries that you install yourself; none of
those libraries is vendored or copied into this repository. The files here
(gen.py, run.py, the adapters and the rust-rrule wrapper crate) are
Apache-2.0 like the rest of Occur. The libraries keep their own licences:
python-dateutil (Apache-2.0 and BSD-3-Clause), rrule.js (BSD-3-Clause),
rrule-temporal (MIT), the rrule crate (MIT or Apache-2.0) and libical
(dual-licensed by its authors; see libical's own licence files). libical is
linked only into the local `libical_set` binary you build, which is never
distributed.

## Prerequisites

| Implementation | What run.py needs | Version used for the results below |
|---|---|---|
| Occur | `--occur BIN`: the CLI (`cargo build -p occur-cli`) | this tree |
| python-dateutil | `--pythonpath DIR` holding `dateutil` (`pip install --target "$OUT/py" python-dateutil`) | 4.0.0 |
| rrule.js | `--node-modules DIR` with `rrule` (`npm install rrule@2.8.1` in `$OUT/node`) | 2.8.1 |
| rrule-temporal | the same `--node-modules DIR` with `rrule-temporal` | 2.3.0 |
| rust-rrule | `--rust-rrule BIN`, built from `tools/diff/rust-rrule/` | rrule 0.14.0 |
| libical | `--libical BIN`, built from `adapters/libical_set.c` | 4.0.9 (local build) |
| RFC 8984 | nothing: Occur's own `--to-jscal` / `--from-jscal` | this tree |

Python 3.9 or later (for `zoneinfo`) and Node.js 18 or later. A missing
implementation is reported as `not run` with the reason; the others still run.

`tools/diff/rust-rrule/` is a standalone crate with its own empty
`[workspace]` table, so it is not a member of Occur's workspace and
`cargo build --workspace` at the root never builds it. Build it with a
target directory outside the tree, so no `target/` appears under `tools/`:

```sh
# OUT is any directory outside the tree, for example a temporary one.
cargo build --release --locked --manifest-path tools/diff/rust-rrule/Cargo.toml \
  --target-dir "$OUT/rust-rrule"
cc -O1 -o "$OUT/libical_set" tools/diff/adapters/libical_set.c $(pkg-config --cflags --libs libical) \
  -Wl,-rpath,"$(pkg-config --variable=libdir libical)"
```

## Running

```sh
cargo build -p occur-cli
python3 tools/diff/run.py --occur target/debug/occur --seed 20261203 --cases 200 \
  --pythonpath "$OUT/py" --node-modules "$OUT/node/node_modules" \
  --rust-rrule "$OUT/rust-rrule/release/occur-diff-rust-rrule" \
  --libical "$OUT/libical_set" --json "$OUT/diff.json"
```

`--only dateutil,rrule.js` limits the run. `--occur-wasm` takes Occur's
answers from the WebAssembly build instead (`adapters/occur_wasm_adapter.mjs`,
which loads `crates/occur-wasm/js/node.mjs`; build it first with
`scripts/wasm_test.sh`) and compares every one of them with the CLI's for the
same case and preset; the run exits 1 if any differs. `scripts/wasm_test.sh`
runs `--occur-wasm --only rrule.js --seed 20261203 --cases 200` when rrule.js
is on `NODE_PATH`. The `--json` file holds, per
implementation, the counts, the case ids of every class and the inputs and
both answers of every differing case. `python3 tools/diff/gen.py SEED N`
prints the cases alone, one JSON line each.

## Classes

| Class | Kind | Meaning |
|---|---|---|
| `dtstart` | check | Occur always yields DTSTART first (ADR-0009); the other library drops a DTSTART the rule does not match. For rrule-temporal (compared under `strict`, no preset emulates it) the check is exact: Occur under `DtstartPolicy::OnlyIfMatching` (the `dateutil` preset) gives its answer |
| `dst` | heuristic | The first difference is within about a day of a UTC offset change. Not a check on the outputs; what these cases were on inspection is listed per implementation below |
| `duplicate` | check | The other library returns one instant twice (rust-rrule's duplicate hourly instance before a DST gap, `DuplicatePreGap`, not emulated) and is Occur's list once the repeat is removed |
| `rdate-duplicate` | check | The repeated instant is one of the set's RDATE values: the library returns an RDATE that equals an RRULE instance twice. RFC 5545 section 3.8.5.2 says the set has no duplicates; Occur returns it once |
| `setpos-first-period` | check | python-dateutil and its ports select BYSETPOS from DTSTART on in the first period (`SetPosPolicy`, not emulated): the extra instances lie in DTSTART's first period and the rest equals Occur's list |
| `libical-bysetpos` | check by rule shape | libical's BYSETPOS beyond a DAILY or HOURLY period (libical bug list); Occur's list is contained in libical's |
| `rrulejs-until` | check | rrule.js compares a UTC UNTIL with the wall clock of a TZID DTSTART: Occur's set without UNTIL, cut at UNTIL's digits read as a wall clock, plus the RDATEs, gives rrule.js's answer |
| `rfc8984-inference` | check | The RFC 8984 round trip gives what the original set gives under the `rfc8984` preset |
| `unclassified` | none | No class explains it; each one is described below |

## Results

One seeded batch per implementation: seed 20261203, 200 cases, first 30
instances. The libical row was rerun against libical 4.0.9 on macOS arm64;
the other rows were run on 2026-12-03 (Linux aarch64).

| Implementation | Occur preset | Agree | Differ | Occur rejects | Other rejects | Differ by class |
|---|---|---:|---:|---:|---:|---|
| python-dateutil 4.0.0 | `dateutil` | 129 | 1 | 0 | 70 | setpos-first-period 1 |
| rrule.js 2.8.1 | `rrule-js` | 172 | 28 | 0 | 0 | dst 16, rrulejs-until 11, setpos-first-period 1 |
| rrule-temporal 2.3.0 | `strict` (no preset) | 115 | 81 | 0 | 4 | dtstart 74, dst 7 |
| rust-rrule (rrule 0.14.0) | `rust-rrule` | 189 | 5 | 0 | 6 | rdate-duplicate 3, duplicate 1, setpos-first-period 1 |
| libical 4.0.9 | `libical` | 198 | 1 | 0 | 1 | dst 1 |
| RFC 8984 round trip | `strict` | 200 | 0 | 0 | 0 | |

Every row adds up to 200. Occur rejected none of the 200 cases. The case
ids of every class are printed by `run.py` and kept in the `--json` file.
The full output of this run is reproduced by the command under "Running"
with `--seed 20261203 --cases 200`.

Rejects by the other implementation:
- python-dateutil, 70: every one is `ValueError('unsupported RDATE parm:
  TZID=...')`. python-dateutil 4.0.0 does not accept a TZID parameter on
  RDATE (it does on EXDATE), so every zoned case with an RDATE is
  unmeasured for it.
- rrule-temporal, 4: `Maximum iterations (10000) exceeded in all()`, its
  own iteration cap.
- rust-rrule, 6: `RRule parsing error`: a DTSTART in a DST gap (4) or in a
  repeated hour (2) is "not a valid datetime in local timezone".
- libical, 1 (d00144): timed out after 30 s. `FREQ=HOURLY` from
  2021-04-01 02:00 Australia/Lord_Howe with no end: at the 4 April
  30-minute fold libical repeats the instant 2021-04-04 01:30 without end
  (with `COUNT=200` it returns that instant over a hundred times).

### What each implementation does differently

- **python-dateutil**: d00117 (`FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,SA,SU;
  BYSETPOS=1` from a Friday) adds 5 October, the first BYSETPOS candidate
  from DTSTART on in DTSTART's week; Occur takes position 1 of the whole
  week (Monday 30 September, before DTSTART, so not an instance).
  `SetPosPolicy` is not implemented. Otherwise every measured case agrees.
- **rrule.js**: in 91 of 200 cases `all(iterator)` handed an RDATE to the
  iterator before RRULE instances that come earlier. This is how
  `RRuleSet.all` works in 2.8.1 (RDATEs first, a sort only of the array it
  returns), so a caller that stops the iterator after N values gets them
  out of order and can miss instances. The adapter takes N plus the
  number of RDATEs, sorts and keeps N (the count above is printed by every
  run). `rrulejs-until` (11, each checked): with a TZID DTSTART a UTC UNTIL
  is compared with the wall clock. `dst` (16, heuristic): on inspection
  rrule.js converts a time on the local date of an offset change with the
  offset of the other side of the change: 03:30 on 2023-03-12 in New York
  comes back as 08:30 UTC (EST) instead of 07:30 (EDT) (d00122); the
  Berlin gap time 02:30 on 2028-03-26 as 00:30 UTC (d00131); the repeated
  02:30 in Sydney on 2026-04-05 as the second pass (d00046); and Lord
  Howe's 30-minute change gives times 30 minutes off (d00007, d00068,
  d00071).
- **rrule-temporal**: `dtstart` (74, each checked under
  `OnlyIfMatching`): it drops a DTSTART the rule does not match. `dst` (7,
  heuristic): on inspection it drops an instance whose wall clock is in a
  DST gap (d00077, d00104, d00197; Occur's `GapPolicy::Shift` moves it
  forward), and a DTSTART in a gap is moved forward with the later wall
  clock kept for the instances after it (d00070, d00089, d00131, d00153).
- **rust-rrule**: `rdate-duplicate` (3, checked): an RDATE equal to an
  RRULE instance is returned twice. `duplicate` (1, d00018): the hourly
  gap instant returned twice (`DuplicatePreGap`, not implemented, see
  docs/incompatibilities.md). `setpos-first-period`: d00117 as for
  python-dateutil.
- **libical**: `libical-weekly-bysetpos` (7, checked): BYSETPOS is not
  applied with FREQ=WEEKLY. `libical-bysetpos` (6, by rule shape): the
  known BYSETPOS beyond a DAILY or HOURLY period. `libical-gap-shift` (5,
  checked on wall clocks): a time moved forward by the DST gap where RFC
  5545 gives the plain time, for example d00153 (DTSTART 2025-10-05 02:30
  Sydney, in the gap; libical gives 03:30 on every later 5 November) and
  d00124 (London, 2031-03-28 01:30, two days before the change, comes back
  as 02:30). `dst` (4, heuristic): on inspection d00046, d00068 and d00162
  take the second pass of a repeated time (Occur takes the first,
  ADR-0006); d00161 is BYSETPOS with FREQ=WEEKLY plus the gap of
  2027-09-05 in Santiago. `rdate-duplicate` (3, checked) as for
  rust-rrule. `dtstart` (1, d00131, by the output check): libical leaves out
  DTSTART 2028-03-26 02:30 Berlin, which is in that day's gap (Occur gives
  it as 03:30). `unclassified` (2): d00012
  (`FREQ=WEEKLY;INTERVAL=2;BYDAY=SU` from Wednesday 2021-03-03): libical
  starts on 14 March and Occur on 7 March; this is the WEEKLY period
  difference already described for libical (ADR-0049). d00197 (`FREQ=DAILY`
  from 2023-03-24 02:30 Berlin, EXDATE 2023-03-27 02:30): libical gives
  the gap day 2023-03-26 as 03:30 (as Occur does) and then 2023-03-27 as
  03:30 too, so the EXDATE at 02:30 does not remove it.
- **RFC 8984 round trip**: all 200 agree.

The six libical disagreements of seed 5 that were open when this harness
was first run (d00003, d00022, d00026, d00033, d00045, d00049) were
checked one by one. d00022, d00026 and d00033 were an adapter bug: the
adapter kept at most 4,096 starts, and libical calls back RDATE values
after the RRULE instances, so the RDATEs of unbounded rules were lost; the
array now grows, and the window starts at 40 days and doubles until it
holds N starts. d00003, d00045 and d00049 are libical's own behaviour,
reproduced with an .ics text parsed by libical (no adapter construction):
a DTSTART in a gap carried as 03:00 to later instances (d00003); the
first instance after the Santiago change of 2029-09-02 at 01:30 instead
of 00:30, so the EXDATE at 00:30 misses it (d00045); November instances
at 03:30 instead of 02:30 in the years whose March change falls on 26 to
28 March (d00049, 2026 to 2033).

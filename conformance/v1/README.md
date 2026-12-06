<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Occur conformance suite, version 1

A public, versioned set of recurrence cases that any RRULE implementation
can run, in any language. Cases are JSON Lines (`cases/*.jsonl`, one case
per line) in a neutral schema (`schema.json`); `runner.py` drives an
implementation through a small adapter protocol and prints pass counts per
tier, source and compatibility preset. The occur command-line tool is the
reference adapter (`adapters/occur_cli.py`).

Version 1 is frozen: a change to a case's meaning, the schema or the
protocol is a new version (`conformance/v2/`). Adding a case with a new id
is allowed within v1.

## Running it

```sh
cargo build --release -p occur-cli
python3 conformance/v1/build.py --check      # every sha256 in sources.toml
python3 conformance/v1/runner.py \
  --impl "python3 conformance/v1/adapters/occur_cli.py --bin target/release/occur" \
  --presets strict,libical,dateutil,rust-rrule,rrule-js,shipmonk,rfc8984 \
  --require A:strict,C:strict
```

Optional MPL-2.0 sets (never vendored, see below):

```sh
python3 conformance/v1/fetch_mpl.py           # into conformance/v1/.cache/
python3 conformance/v1/runner.py --with-mpl --impl "..."
```

Python 3.8 or later, standard library only. The same cases run inside
`cargo test` through the library (`crates/occur-icu/tests/conformance_v1.rs`),
which freezes the pass counts below, and `scripts/conformance.sh` runs the
runner against the CLI.

## Tiers (the rubric)

| Tier | What it is | What a pass means |
|---|---|---|
| A | Normative: the RFC 5545 section 3.8.5.3 examples (errata applied, as the vendored file's NOTICE says), the RFC 7529 section 4.3 examples, and Occur's own cases, each citing the RFC 5545 section or verified erratum it follows | The implementation follows the RFC text. A conforming strict mode passes every Tier A case |
| B | Convention probes: what python-dateutil, Ical.Net, PyCalendar, rust-rrule, sabre/vobject, shipmonk's JSCalendar (RFC 8984) expander and shipmonk's libical bug list expect, including their rejects of rules RFC 5545 allows | Agreement with that library's convention, not correctness. Counts are informative |
| C | Bounds and rejects: inputs RFC 5545 forbids (MUST and MUST NOT rules, out-of-range values) from lib-recur, php-rrule, python-dateutil, Ical.Net and Occur, and bounds probes that must end | The input is refused, or the expansion ends (with the answer, or with a reported limit where the case allows it) |

`--require A:strict,C:strict` turns the Tier A and Tier C claims for the
strict preset into the exit status.

## Case schema

One JSON object per line; `schema.json` is the JSON Schema (draft 2020-12).

| Field | Meaning |
|---|---|
| `v` | `1` |
| `id` | Unique across the suite |
| `source`, `license` | Where the case comes from, and its SPDX licence |
| `tier` | `A`, `B` or `C` |
| `ref` | The RFC section, erratum or upstream file the expectation comes from |
| `input` | iCalendar content lines (DTSTART, RRULE, RDATE, EXDATE), LF-separated |
| `expect` | `{"kind": "instances", "instances": [...], "complete": bool}` with optional `from`, `before`, `through` (window on the wall clock) and `or_error: "limit"`; or `{"kind": "error", "error": "reject" \| "limit" \| "any"}` |
| `notes` | Free-form notes from the source or the conversion |

Instances use the iCalendar basic form: `YYYYMMDD` (DATE),
`YYYYMMDDTHHMMSS` (floating), `YYYYMMDDTHHMMSSZ` (UTC) and
`YYYYMMDDTHHMMSS+HHMM` (zoned: wall clock and UTC offset). An expected
value without an offset is compared on the wall clock only, since several
sources list zoned instances that way; a value with an offset or `Z` must
match exactly. `complete: false` means the listed instances are the first
ones and more may follow.

## Adapter protocol

The implementation is any command. The runner starts it once per preset,
writes one request per line to its stdin and reads one response per line
from its stdout. Responses may come in any order; they carry the request
id.

```json
{"id": "rfc5545-examples-001", "input": "DTSTART;TZID=America/New_York:19970902T090000\nRRULE:FREQ=DAILY;COUNT=10", "preset": "strict", "limit": 15}
{"id": "rfc5545-examples-001", "status": "ok", "instances": ["19970902T090000-0400", "..."]}
{"id": "php-rrule-invalid-002", "status": "error", "error": "reject", "message": "..."}
```

`status` is `ok`, `error` (`reject` for refused input, `limit` for an
implementation bound, `timeout`, `internal`) or `unsupported` (an unknown
preset). An adapter for a library with no presets answers `strict` and
`unsupported` for the rest. Return at most `limit` instances, from the
first.

## Sources and licences

Every vendored input is MIT, BSD-3-Clause or Apache-2.0. `sources.toml`
lists each input file, its NOTICE, and each generated case file with its
SHA-256; `build.py --check` fails on any change. The inputs are the
shipmonk/rrule corpus sets vendored in `crates/occur-icu/tests/corpus/shipmonk/`
(shipmonk/rrule is MIT; each set keeps its upstream NOTICE and licence)
and Occur's own cases (`cases/occur.jsonl`, Apache-2.0).

MPL-2.0 sets (libical, Mozilla, ical.js from the same corpus) are never
vendored. `fetch_mpl.py` downloads them at the pinned commit into
`conformance/v1/.cache/`, which is gitignored, and checks the SHA-256
pinned in `sources.toml` before converting them. They are Tier B.

Two conversions are not one-to-one, and both are recorded in the case's
`notes.converted`:

- An `invalid.json` entry that gives only an RRULE value gets a DTSTART
  line (`DTSTART:19970902T090000Z`, or a floating or DATE DTSTART when the
  rule's UNTIL is of that kind), as `tools/shipmonk-corpus/score.py` does.
- The three RFC 7529 examples in a non-Gregorian scale expect the instances
  of the RFC's own tables (kept by the vendored file in
  `notes.rfcInstances`), not the vendoring project's "unsupported calendar
  scale" error.

A reject the source makes although RFC 5545 allows the rule (the
python-dateutil entries whose notes say so) is Tier B, not Tier C.

## Results for the occur CLI

Pass counts from `runner.py` with the reference adapter, all seven presets
(build step 5 of the end state; the library test freezes the same numbers):

| Tier | Source | Cases | strict | libical | dateutil | rust-rrule | rrule-js | shipmonk | rfc8984 |
|---|---|---|---|---|---|---|---|---|---|
| A | occur | 15 | 15 | 12 | 13 | 13 | 13 | 14 | 14 |
| A | rfc5545-examples | 42 | 42 | 42 | 42 | 42 | 42 | 42 | 42 |
| A | rfc7529-examples | 5 | 5 | 5 | 5 | 5 | 5 | 5 | 5 |
| B | dateutil | 245 | 54 | 185 | 189 | 189 | 189 | 54 | 56 |
| B | dateutil/invalid | 6 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| B | ical.net | 83 | 60 | 77 | 70 | 70 | 70 | 64 | 64 |
| B | jscalendar-reference | 1000 | 0 | 0 | 0 | 0 | 0 | 1000 | 1000 |
| B | libical-known-bugs | 6 | 1 | 6 | 5 | 5 | 5 | 2 | 2 |
| B | pycalendar | 15 | 11 | 14 | 14 | 14 | 14 | 11 | 11 |
| B | rust-rrule | 44 | 43 | 44 | 44 | 44 | 44 | 43 | 43 |
| B | sabre | 93 | 87 | 76 | 75 | 75 | 75 | 88 | 89 |
| C | dateutil/invalid | 9 | 9 | 8 | 8 | 8 | 8 | 9 | 8 |
| C | ical.net/invalid | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| C | lib-recur/invalid | 32 | 32 | 29 | 32 | 32 | 32 | 32 | 32 |
| C | occur | 15 | 15 | 10 | 10 | 10 | 10 | 15 | 15 |
| C | php-rrule/invalid | 66 | 66 | 62 | 62 | 62 | 62 | 66 | 65 |
| A | total | 62 | 62 | 59 | 60 | 60 | 60 | 61 | 61 |
| B | total | 1492 | 256 | 402 | 397 | 397 | 397 | 1262 | 1265 |
| C | total | 123 | 123 | 110 | 113 | 113 | 113 | 123 | 121 |

Under `strict`, every Tier A and Tier C case passes. The other presets
emulate libraries on purpose (DTSTART policies, lenient parsing, RFC 8984
inference), so they miss Tier A and Tier C cases by design; why each one
differs is in [docs/incompatibilities.md](../../docs/incompatibilities.md)
and [docs/compat.md](../../docs/compat.md).

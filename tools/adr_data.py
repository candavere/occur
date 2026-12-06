# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""ADR content (ADR-0045). tools/build_docs.py renders docs/adr/NNNN-slug.md,
docs/adr/README.md and docs/DESIGN.md from this file. Every quotation is named by
a source anchor and copied from spec/ by tools/quotes.py; none is typed here.

Source forms:
  ("rfc", file, first-line phrase, last-line phrase, label)
  ("erratum", id)                      RFC 5545 errata page
  ("erratum", id, "errata-rfcNNNN.txt") another saved errata page
"""

R5545 = "rfc5545.txt"
R7529 = "rfc7529.txt"
R7265 = "rfc7265.txt"
R6321 = "rfc6321.txt"

Q_GAP_FOLD = (
    "rfc",
    R5545,
    "If, based on the definition of the referenced time zone",
    "interpreted using the UTC offset before the gap",
    "RFC 5545 §3.3.5",
)
Q_RECUR_GAP = (
    "rfc",
    R5545,
    "If the computed local start time of a recurrence instance does not",
    "specified in Section 3.3.5.",
    "RFC 5545 §3.3.10",
)
Q_INVALID_ORIG = (
    "rfc",
    R5545,
    "Recurrence rules may generate recurrence instances with an invalid",
    "counted as part of the recurrence set.",
    "RFC 5545 §3.3.10 (as published)",
)
Q_UNTIL = (
    "rfc",
    R5545,
    "The UNTIL rule part defines a DATE or DATE-TIME value that bounds",
    'present, the "RRULE" is considered to repeat forever.',
    "RFC 5545 §3.3.10",
)
Q_COUNT = (
    "rfc",
    R5545,
    "The COUNT rule part defines the number of occurrences at which to",
    "counts as the first occurrence.",
    "RFC 5545 §3.3.10",
)
Q_INTERVAL = (
    "rfc",
    R5545,
    "The INTERVAL rule part contains a positive integer representing at",
    'DAILY rule, a value of "8" means every eight days.',
    "RFC 5545 §3.3.10",
)
Q_TIME_PARTS = (
    "rfc",
    R5545,
    "The BYSECOND rule part specifies a COMMA-separated list of seconds",
    "this revision of iCalendar).",
    "RFC 5545 §3.3.10",
)
Q_BYDAY = (
    "rfc",
    R5545,
    "The BYDAY rule part specifies a COMMA-separated list of days of",
    'occurrence of a specific day within the MONTHLY or YEARLY "RRULE".',
    "RFC 5545 §3.3.10",
)
Q_BYWEEKNO = (
    "rfc",
    R5545,
    "The BYWEEKNO rule part specifies a COMMA-separated list of",
    "January 1.",
    "RFC 5545 §3.3.10",
)
Q_WKST = (
    "rfc",
    R5545,
    "The WKST rule part specifies the day on which the workweek starts.",
    "default value is MO.",
    "RFC 5545 §3.3.10",
)
Q_BYSETPOS = (
    "rfc",
    R5545,
    "The BYSETPOS rule part specifies a COMMA-separated list of values",
    "=rule.",
    "RFC 5545 §3.3.10",
)
Q_DERIVED = (
    "rfc",
    R5545,
    "Information, not contained in the rule, necessary to determine the",
    'specified for "DTSTART".',
    "RFC 5545 §3.3.10",
)
Q_ORDER = (
    "rfc",
    R5545,
    "If multiple BYxxx rule parts are specified, then after evaluating",
    "evaluated.",
    "RFC 5545 §3.3.10",
)
Q_TABLE = (
    "rfc",
    R5545,
    "+----------+--------+--------+-------+-------+------+-------+------+",
    "special expand for YEARLY.",
    "RFC 5545 §3.3.10 expand/limit table (as published)",
)
Q_LEAP_SECOND = (
    "rfc",
    R5545,
    "A time value MUST only specify the second 60 when specifying a",
    "the second 60 as equivalent to the second 59.",
    "RFC 5545 §3.3.12",
)
Q_RRULE_SET = (
    "rfc",
    R5545,
    'The recurrence set generated with multiple "RRULE" properties is',
    "Duplicate instances are ignored.",
    "RFC 5545 §3.8.5.3",
)
Q_RANGE = (
    "rfc",
    R5545,
    'The "RANGE" parameter is used to specify the effective range of',
    "subsequent instances are also rescheduled 2 hours later.",
    "RFC 5545 §3.8.4.4",
)
Q_RDATE_GRAMMAR = (
    "rfc",
    R5545,
    "rdtval     = date-time / date / period",
    "rdtval     = date-time / date / period",
    "RFC 5545 §3.8.5.2",
)
Q_VTZ_ONSET = (
    "rfc",
    R5545,
    'The mandatory "DTSTART" property gives the effective onset date',
    "when this observance is in use.",
    "RFC 5545 §3.6.5",
)

Q7529_EXT = (
    "rfc",
    R7529,
    'When "RSCALE" is present, the other changes to "RRULE" are:',
    "handled (see Section 4.1).",
    "RFC 7529 §4",
)
Q7529_GRAMMAR = (
    "rfc",
    R7529,
    "; recur-rule-part is extended from RFC 5545",
    "; month indicator suffix.",
    "RFC 7529 §4",
)
Q7529_ORDER = (
    "rfc",
    R7529,
    'Note that for both "BACKWARD" and "FORWARD", if the month is changed',
    "o  UNTIL",
    "RFC 7529 §4.1",
)
Q7529_LEAP = (
    "rfc",
    R7529,
    "Leap months can occur in different calendar systems.",
    "to iCalendar months 6 through 12.",
    "RFC 7529 §4.2",
)
Q7529_REGISTRY = (
    "rfc",
    R7529,
    "This specification uses the Unicode Consortium's registry of calendar",
    'deprecated in favor of the "islamic-civil" calendar system.',
    "RFC 7529 §5",
)
Q7529_COMPAT = (
    "rfc",
    R7529,
    'For calendar user agents that do not support the "RSCALE" element, or',
    'unrecognized "RSCALE" element or element value.',
    "RFC 7529 §6",
)
Q7529_XCAL = (
    "rfc",
    R7529,
    "xCal [RFC6321] defines how iCalendar data is represented in XML.",
    "defined in Appendix A of this document.",
    "RFC 7529 §8",
)
Q7529_JCAL = (
    "rfc",
    R7529,
    "jCal [RFC7265] defines how iCalendar data is represented in JSON.",
    "then a JSON string value MUST be used.",
    "RFC 7529 §9",
)
Q7265_RECUR = (
    "rfc",
    R7265,
    'Description:  iCalendar "RECUR" property values are represented by a',
    "understand.",
    "RFC 7265 §3.6.10",
)
Q6321_RECUR = (
    "rfc",
    R6321,
    'Description:  iCalendar "RECUR" property values are represented by',
    "</recur>",
    "RFC 6321 §3.6.10",
)

NONE = ("none",)

ADRS = [
    dict(
        num=1,
        slug="scope-and-cuts",
        title="Scope of Occur and what is cut",
        context="The brief asks for a complete RFC 5545 recurrence engine (items A-M) and names explicit cuts.",
        decision="Occur expands recurrence sets: DTSTART, RRULE, RDATE, EXDATE and RECURRENCE-ID overrides, with RFC 7529 RSCALE/SKIP, VTIMEZONE compilation, an access API, jCal/xCal RECUR codecs, a no_std+alloc Gregorian core, a C ABI, PyO3 and WASM bindings, fuzzing, Kani kernels, benches and an mdBook. Not built: a VCALENDAR/VEVENT toolkit, JSCalendar (RFC 8984), CalDAV, iTIP (RFC 5546, RFC 7529 §7), RFC 10051, EXRULE, hand-rolled non-Gregorian calendars, other language bindings, a marketing site.",
        consequences="Callers supply the property values; Occur does not parse whole calendars. EXRULE input is rejected.",
        tests=["tests/repo_policy.rs", "tests/set_semantics.rs", "tests/api_end_state.rs"],
        sources=[Q_RRULE_SET],
    ),
    dict(
        num=2,
        slug="rust-and-jiff-bundled-tzdb",
        title="Rust, jiff, and the bundled tz database",
        context="Results must not depend on the host's zoneinfo, and tests must run offline.",
        decision="Time zones use jiff 1.0.3 with default features off and `tzdb-bundle-always`, through `TimeZoneDatabase::bundled()`. The tzdb version is pinned by `Cargo.lock` (jiff-tzdb). A resolved instance is stored as an instant plus offset.",
        consequences="Updating tz data means updating jiff-tzdb in Cargo.lock and re-running the suite.",
        tests=["tests/dst.rs", "tests/regressions.rs"],
        sources=[Q_GAP_FOLD],
    ),
    dict(
        num=3,
        slug="civil-time-arithmetic",
        title="Rules are evaluated in civil time",
        context="RRULE periods (days, months, years) are calendar units; adding 24 hours across a DST change is not the next day.",
        decision="The cursor and the oracle work on civil (wall-clock) date-times. A zone is applied to each candidate only at the end, with the gap/fold policy of ADR-0005 and ADR-0006.",
        consequences="A DAILY 09:00 rule stays at 09:00 local through DST changes.",
        tests=["tests/dst.rs"],
        sources=[Q_RECUR_GAP, Q_DERIVED],
    ),
    dict(
        num=4,
        slug="byday-union",
        title="BYDAY values form a union",
        context="Some libraries intersect or order BYDAY entries; RFC 5545 lists them as a set of weekdays.",
        decision="Each BYDAY entry contributes the days it selects; the result is their union, de-duplicated and sorted.",
        consequences="BYDAY=MO,1MO in a MONTHLY rule yields every Monday once.",
        tests=["tests/edge_cases.rs", "tests/rfc_examples.rs"],
        sources=[Q_BYDAY],
    ),
    dict(
        num=5,
        slug="gap-policy-shift-default",
        title="Nonexistent local times: Shift by default, Skip opt-in",
        context="RFC 5545 §3.3.10 as published says instances at nonexistent local times are ignored. Verified erratum 4271 replaces that sentence and sends them to §3.3.5, which interprets them with the offset before the gap.",
        decision="`GapPolicy::Shift` is the default: a gap time is interpreted with the UTC offset before the gap (TZID=America/New_York:20070311T023000 is 03:30 EDT) and the instance is kept and counted. `GapPolicy::Skip` is an opt-in compatibility mode that drops such instances. Invalid dates are handled by ADR-0008, not by this policy.",
        consequences="Fixtures, COUNT and property tests follow Shift. Skip has its own tests, including the dateutil #1425 list.",
        tests=["tests/dst.rs", "tests/regressions.rs"],
        sources=[("erratum", 4271), Q_GAP_FOLD, Q_RECUR_GAP],
    ),
    dict(
        num=6,
        slug="fold-first-occurrence",
        title="Repeated local times use the first occurrence",
        context="At a fall-back transition a local time occurs twice.",
        decision="A folded local time resolves to the first occurrence (the earlier, daylight offset), as §3.3.5 states: TZID=America/New_York:20071104T013000 is 01:30 EDT. This matches jiff's `compatible` disambiguation, which Occur uses.",
        consequences="DAILY 01:30 on 2025-11-02 in America/New_York is 01:30 EDT (UTC-04).",
        tests=["tests/dst.rs"],
        sources=[Q_GAP_FOLD],
    ),
    dict(
        num=7,
        slug="sub-daily-wall-clock-walk",
        title="HOURLY and finer rules walk wall-clock time",
        context="RFC 5545 does not say whether an HOURLY rule visits a repeated hour twice.",
        decision="Locked interpretation: sub-daily rules step through civil wall-clock times, so 01:00 appears once on a fall-back day, and each civil time is then resolved with ADR-0006's first-occurrence rule. The RFC does not literally say \"emit once\"; this is Occur's reading.",
        consequences="An HOURLY rule across the New York fall-back emits 00:00, 01:00 EDT, 02:00 EST.",
        tests=["tests/dst.rs"],
        sources=[Q_RECUR_GAP, Q_GAP_FOLD],
    ),
    dict(
        num=8,
        slug="count-semantics",
        title="What COUNT counts",
        context="Erratum 4271 separates invalid dates (still ignored and not counted) from nonexistent local times (handled by §3.3.5).",
        decision="COUNT counts every emitted instance including DTSTART. Invalid dates (30 February, BYMONTHDAY=31 in a 30-day month) are omitted and not counted. Under Shift, a gap instance is shifted and counted. Under Skip it is dropped and not counted.",
        consequences="COUNT=3 across a spring-forward under Shift yields three instances, one shifted.",
        tests=["tests/dst.rs", "tests/edge_cases.rs"],
        sources=[Q_COUNT, ("erratum", 4271)],
    ),
    dict(
        num=9,
        slug="dtstart-first-instance",
        title="DTSTART is always the first instance",
        context="§3.8.5.3 says DTSTART defines the first instance, and that a DTSTART not synchronized with the rule gives an undefined set.",
        decision="DTSTART is always emitted and counted as instance 0, even when it does not match the rule. rrule.js #556 expects DTSTART to be dropped; that expectation is not copied.",
        consequences="FREQ=WEEKLY;BYDAY=MO with a Sunday DTSTART yields the Sunday, then Mondays.",
        tests=["tests/regressions.rs", "tests/set_semantics.rs"],
        sources=[Q_RRULE_SET, Q_COUNT],
    ),
    dict(
        num=10,
        slug="termination-400-interval-years",
        title="Stopping rules that can never match again",
        context="A rule such as FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30 never produces an instance. One empty 400-year cycle is not enough when INTERVAL does not divide the cycle: 400 % 3 = 1 for YEARLY;INTERVAL=3, and 20871 weeks is odd for WEEKLY;INTERVAL=2.",
        decision="For a Gregorian rule, an unbounded rule stops after an empty span of one full 400-year Gregorian cycle measured in its FREQ unit: 400 years, 4,800 months, 20,871 weeks or 146,097 days, and 146,097 x 24 hours, x 1,440 minutes or x 86,400 seconds (`kernels::empty_period_limit`). The counter counts periods, and each period is INTERVAL units long, so the span is 400 x INTERVAL years for every FREQ. Because each period's position in the cycle is k x INTERVAL modulo the cycle length, every reachable position is visited within one cycle's worth of periods, so an empty span of that length proves the rule exhausted. The hour, minute and second multiples hold because a civil day is always 86,400 seconds here: jiff has no leap seconds, and Occur clamps a second value of 60 to 59 (ADR-0025). RSCALE calendars have no such cycle and never end this way (ADR-0054). Sub-daily rules with no day-level part additionally stop after one time-of-day cycle of empty periods (86400 / gcd(step, 86400)), where step is INTERVAL in seconds. Before iterating, a sub-daily rule is checked at plan time (`Plan::sub_daily_unreachable`): (1) period starts step the civil wall clock (ADR-0007), so their unit of the day takes exactly the values u0 mod g + j·g with g = gcd(INTERVAL, units per day), all reached within one time-of-day cycle; if none passes BYHOUR/BYMINUTE/BYSECOND (only parts coarser than FREQ filter; finer ones expand), the rule is empty whatever its day-level parts, since those only remove candidates. (2) With day-level parts and the Gregorian calendar, the calendar repeats every 146097 days, so reachable starts are u = u0 (mod gcd(INTERVAL, 146097·D)); each passing time of day t fixes the day number to one residue class modulo m = g/gcd(g, D), and the rule is empty unless some day of one 146097-day cycle passes the day-level parts and lies in such a class. Either proof ends the rule at once (DTSTART only). While iterating, a day that fails the day-level parts jumps straight to the next day that passes. A time budget backs this up: every access path on any rule must finish within 1 s (release build), checked by `tests/slow_rules.rs` (a fixed-seed sweep of sub-daily rules with day parts, plus a check that every rule found empty is empty for the oracle too) and by the `slow` fuzz target.",
        consequences="A rule whose BYSETPOS values all exceed the most candidates one period can hold (one per MINUTELY period without BYSECOND, for example) yields only DTSTART and stops at once; cargo-fuzz found the timeout that motivated this check. The plan-time proof was added after review: DTSTART;TZID=Asia/Kolkata:20140717T051512 with FREQ=SECONDLY;INTERVAL=2;BYSECOND=59;BYMONTHDAY=15 (even seconds only) walked the whole empty span before it, with or without BYDAY=MO, and the time-budget sweep in `tests/slow_rules.rs` then found rules of a joint kind, such as FREQ=MINUTELY;INTERVAL=7;BYHOUR=6,14,16;BYMINUTE=55,57;BYDAY=FR from some DTSTARTs: every passing time of day is reachable, but only on days of one residue class, none of which is a Friday. `tests/termination.rs` keeps the review rule and one joint rule (`minutely_time_of_day_and_weekday_jointly_unreachable`); timings are not recorded here because they depend on the machine. Rules with no instances terminate with the end reason EmptySpan (ADR-0052). Non-Gregorian RSCALE calendars skip the joint check (their cycle is not 146097 days) and, since the review that found leap-month gaps of more than 400 years, run to the end of the supported range instead of using the span limit (ADR-0054).",
        tests=["tests/termination.rs", "tests/slow_rules.rs"],
        sources=[Q_INTERVAL],
    ),
    dict(
        num=11,
        slug="oracle-and-cursor",
        title="Two expansion strategies that must agree",
        context="Recurrence code fails in corners that examples do not reach.",
        decision="The cursor walks one FREQ period at a time with the expand/limit table. The oracle generates candidates at the finest unit FREQ and the BY* parts need (inheriting unspecified time fields from DTSTART) and filters them. They share the parsed and normalised plan (`Plan` and `Spec`, with the DTSTART-derived defaults), civil date arithmetic (`civil.rs`), the calendar module (and, under RSCALE, the calendar provider), the SKIP kernel and the output type with its `materialize` step. Only the expansion strategy is independent: the expand/limit table, period boundaries, week numbering, ordinal BYDAY and the SKIP mapping are written twice. A bug in a shared part is invisible to the agreement check; that is what the external cross-checks are for (the brute-force counts in `tests/range_end.rs`, the libical differential, and the Hebrew and Chinese calendar comparisons in ADR-0058). Because `occur-icu` uses ICU4X as its calendar backend, ICU cannot serve as an independent calendar oracle. `assert_agree` runs both on every rule-level test; property windows for SECONDLY/MINUTELY are capped.",
        consequences="The oracle is slow by design and only used in tests and as a CLI option with a horizon.",
        tests=["tests/properties.rs", "tests/rfc_examples.rs", "tests/common/mod.rs"],
        sources=[Q_ORDER, Q_TABLE],
    ),
    dict(
        num=12,
        slug="until-comparison",
        title="How UNTIL is compared",
        context="UNTIL must match the kind of DTSTART.",
        decision="With a TZID or UTC DTSTART, UNTIL is UTC and compared as an instant, inclusive. With a floating DTSTART, UNTIL is floating and compared as a civil date-time. With a DATE DTSTART, UNTIL is a DATE. Mismatched kinds are rejected.",
        consequences="See ADR-0017 for erratum 4414.",
        tests=["tests/edge_cases.rs", "tests/set_semantics.rs"],
        sources=[Q_UNTIL, ("erratum", 4414)],
    ),
    dict(
        num=13,
        slug="exdate-rdate-by-instant",
        title="RDATE and EXDATE match by instant",
        context="An EXDATE may be written in UTC while DTSTART has a TZID.",
        decision="Zoned and UTC values are compared as instants, floating values as civil times. An RDATE or EXDATE whose value type differs from DTSTART is rejected. Erratum 6316 (Reported, not Verified) concerns EXDATE only; it is recorded and not applied.",
        consequences="EXDATE:20250310T130000Z removes the 09:00 EDT instance of a New York rule. When an RDATE and a rule instance are the same instant, the set holds one instance in the rule's form, forward and in reverse (the reverse merge breaks ties the same way as the forward one; found by the widened access tests).",
        tests=["tests/set_semantics.rs", "tests/access.rs"],
        sources=[Q_RRULE_SET, ("erratum", 6316)],
    ),
    dict(
        num=14,
        slug="rdate-period-start",
        title="RDATE;VALUE=PERIOD contributes its start",
        context="The recurrence set is a set of start DATE-TIMEs.",
        decision="An RDATE period contributes its start. Its end or duration is out of scope for this crate (instance durations belong to the component, §3.8.5.3).",
        consequences="Callers needing period lengths must read them themselves.",
        tests=["tests/set_semantics.rs"],
        sources=[Q_RDATE_GRAMMAR, Q_RRULE_SET],
    ),
    dict(
        num=15,
        slug="errata-1913-3779-ordinal-scope",
        title="Errata 1913 and 3779: scope of numbered BYDAY in YEARLY rules",
        context="The published text says a numbered BYDAY is an offset within the year when BYWEEKNO or BYMONTH are present, which contradicts itself.",
        decision="Apply verified errata 1913 and 3779: in a YEARLY rule a numbered BYDAY is an offset within the month when BYMONTH is present, within the year when neither BYWEEKNO nor BYMONTH is present. With BYWEEKNO it limits within the selected weeks and the number is rejected.",
        consequences="FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU is the last Sunday of March.",
        tests=["tests/rfc_examples.rs", "tests/edge_cases.rs"],
        sources=[("erratum", 1913), ("erratum", 3779)],
    ),
    dict(
        num=16,
        slug="erratum-3747-note-2",
        title="Erratum 3747: expand/limit Note 2",
        context="The expand/limit table's Note 2 governs BYDAY in YEARLY rules.",
        decision="Apply verified erratum 3747 to Note 2 of the expand/limit table.",
        consequences="The cursor's YEARLY BYDAY handling follows the corrected note.",
        tests=["tests/rfc_examples.rs"],
        sources=[("erratum", 3747), Q_TABLE],
    ),
    dict(
        num=17,
        slug="erratum-4414-until",
        title="Erratum 4414: UNTIL with a floating DTSTART",
        context="The published UNTIL paragraph ends by requiring every DATE-TIME UNTIL to be in UTC format, contradicting the sentence that a floating DTSTART takes a floating UNTIL.",
        decision="Apply verified erratum 4414, which removes only the contradictory sentence. No UTC requirement is re-imposed on floating rules; ADR-0012 gives the comparison.",
        consequences="DTSTART:20250101T090000 with UNTIL=20250105T090000 is valid and inclusive.",
        tests=["tests/edge_cases.rs"],
        sources=[("erratum", 4414), Q_UNTIL],
    ),
    dict(
        num=18,
        slug="erratum-3883-example",
        title="Erratum 3883: corrected RFC example",
        context="One §3.8.5.3 example in RFC 5545 is wrong as published.",
        decision="The RFC example fixtures use the text as corrected by verified erratum 3883. tools/gen_rfc_fixtures.py transcribes the examples from spec/rfc5545.txt and the test guards that the transcription matches the vendored text.",
        consequences="The fixture differs from the published RFC page in the way the erratum states.",
        tests=["tests/rfc_examples.rs"],
        sources=[("erratum", 3883)],
    ),
    dict(
        num=19,
        slug="instant-bench-harness",
        title="Benchmarks use a plain timing harness",
        context="The brief asks for benches without criterion.",
        decision="`benches/expand.rs` has `harness = false` and times scenarios with `std::time::Instant` (one warm-up, then repeated runs; median, min, max and instance count are printed). Competitor timings (dateutil, rust-rrule, rrule.js) are optional in the brief and were not run for this delivery; they would be comparisons only, never oracles. Until they are run, no document claims Occur is faster or slower than any other library; BENCHMARKS.md only compares Occur's own cursor and oracle.",
        consequences="Numbers are machine-specific; BENCHMARKS.md records where they came from.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=20,
        slug="vendored-dependencies",
        title="Vendoring is opt-in; offline builds use a vendored source tarball",
        context="Offline builds must stay possible, but a committed `vendor/` bloats the repository, and a default source replacement breaks a fresh clone that has no `vendor/`. Review asked for an opt-in setup.",
        decision='`vendor/` is not committed (`.gitignore`). `scripts/vendor.sh` fills it with every crate in Cargo.lock and fuzz/Cargo.lock (dev, binding and fuzzing dependencies included). It drops the `[source]` snippet `cargo vendor` prints, which suggests editing `.cargo/config.toml` and would undo the opt-in, and shows `cargo vendor`\'s stderr only when the command fails. The source replacement lives in `.cargo/config.vendored.toml`, which Cargo does not load by default; offline builds pass it explicitly: `cargo --config .cargo/config.vendored.toml <cmd> --offline`. The scripts in `scripts/` do this automatically when `vendor/` exists (`scripts/lib.sh`). A fresh clone builds with plain `cargo build`, which CI checks in its own job. Every other CI Rust job runs `cargo vendor` first and then builds with `--offline`. On each published release, CI runs `scripts/release_tarball.sh` and attaches `occur-<version>-vendored-src.tar.gz` (tracked files plus `vendor/`) and its SHA-256. "Offline" covers crate dependencies only: CI tools (cargo-fuzz, Kani, wasm-bindgen-cli, mdBook, pytest, Node.js, libical) are downloaded or installed separately.',
        consequences="The repository contains no vendored crates; the first offline build needs one networked `scripts/vendor.sh` or a release tarball. Updating a dependency means updating Cargo.lock; vendor/ is regenerated, never edited.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=21,
        slug="msrv",
        title="Minimum supported Rust version",
        context="proptest 1.12 and icu_calendar 2.4 publish rust-version 1.88, which sets the workspace floor.",
        decision='One MSRV for the workspace: Rust 1.88 (`rust-version = "1.88"`) in every crate, for the library with default features, for `no_std` + `alloc`, for the core test suite (proptest 1.12 publishes rust-version 1.88), for `occur-icu` and `occur-cli` (icu_calendar 2.4 publishes 1.88), and for the bindings. CI enforces it with `cargo +1.88 test --workspace`. Locally `scripts/msrv_run.sh` builds the core with both feature sets and runs the workspace tests on 1.88, and records them in `docs/verification/msrv-run.txt`, which CONFORMANCE.md includes. There is no `rust-toolchain.toml`: development and CI use current stable Rust with clippy and rustfmt, the MSRV job uses `+1.88` and fuzzing `+nightly`. Pinning an older proptest to lower the MSRV was considered and not chosen: the tests would then depend on an unmaintained release.',
        consequences="Every crate needs Rust 1.88 or newer, including library users. A new stable release can make `clippy -D warnings` fail without a change here; that is fixed forward.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=22,
        slug="license",
        title="License: Apache-2.0",
        context="Occur is a library meant to be depended on by Rust libraries and applications, by companies, and through its C, Python and WebAssembly bindings by programs in other languages. Its license decides who can use it.",
        decision='Occur is licensed under Apache-2.0 only, chosen for its explicit patent grant; relicensed from MIT OR Apache-2.0 before the first public release, while Deep Mehta was the sole copyright holder. `LICENSE` is the unmodified Apache License 2.0 text from https://www.apache.org/licenses/LICENSE-2.0.txt, and `LICENSE.sha256` records its SHA-256. `scripts/check_license.py` checks that file against the recorded hash (and, with `--fetch`, against the canonical text), and checks that every crate directory carries a byte-identical copy, because a packaged crate and the Python sdist (PEP 639) include only files inside their own directory. `.gitattributes` marks `LICENSE*` `-text`, so no checkout rewrites its bytes. Every first-party source and doc file carries `SPDX-License-Identifier: Apache-2.0` and the notice `Copyright (C) 2026 Deep Mehta` in its first lines (checked by `scripts/check_spdx.py`). Every first-party Cargo.toml sets `license = "Apache-2.0"` and `authors = ["Deep Mehta"]`; the Python package metadata (`crates/occur-py/pyproject.toml`) and `crates/occur-wasm/package.json` declare the same license and list Deep Mehta as author; README.md carries the copyright notice. Repository URLs point at the planned `github.com/candavere/occur`; they are placeholders until the repository exists (ADR-0044). Contributions are accepted under the Apache-2.0 inbound=outbound clause in README.md and CONTRIBUTING.md, with no contributor licence agreement. No git commits are made by the build; the release is published from a fresh repository created by the copyright holder.',
        consequences="The bindings follow the core's license. Dependencies only need to be usable in an Apache-2.0 project: `scripts/third_party_licenses.py` writes THIRD_PARTY_LICENSES.md and fails on any dependency that offers no permissive license or file-level reciprocal license usable unmodified (MPL-2.0); every other license (reciprocal, network-use, non-commercial or unknown) needs a decision. No dependency ships a NOTICE file, so Occur has none. Tests: `tests/repo_policy.rs` checks the license file byte for byte, every manifest's license field, and that no file outside `spec/` and the dependency rows of the license list names a reciprocal license family or the word for it (`no_other_license_is_named`, case-insensitive).",
        tests=["tests/repo_policy.rs", "scripts/test_third_party_licenses.py"],
        sources=[NONE],
    ),
    dict(
        num=23,
        slug="byweekno-week-years",
        title="BYWEEKNO uses week-numbering years",
        context="Week 1 is the first week with at least four days in the year, counted from WKST; a week can belong to the neighbouring year.",
        decision="Week 1 starts on the WKST day on or before 4 January. Week numbers belong to the week-numbering year; days of week 1 that fall in late December, and of week 52/53 that fall in early January, are included when the rule's year selects that week. A non-Monday WKST moves week boundaries accordingly.",
        consequences="libical differs on some of these cases (see the differential report).",
        tests=["tests/edge_cases.rs", "tests/rfc_examples.rs"],
        sources=[Q_BYWEEKNO, Q_WKST],
    ),
    dict(
        num=24,
        slug="dtstart-derived-defaults",
        title="Missing parts come from DTSTART",
        context="§3.3.10 derives information not in the rule from DTSTART, but does not say which parts count as missing when another day-level part is present.",
        decision="BYSECOND, BYMINUTE and BYHOUR missing from a rule coarser than their unit take DTSTART's value. Day and month are derived only when the rule has no day-level part at all (BYDAY, BYMONTHDAY, BYYEARDAY, BYWEEKNO): YEARLY takes DTSTART's month and day-of-month (month only if BYMONTH is absent), MONTHLY its day-of-month, WEEKLY its weekday. When a day-level part is present nothing else is derived, so the expand/limit table applies as written: FREQ=YEARLY;BYMONTHDAY=13 is the 13th of every month, and FREQ=YEARLY;BYWEEKNO=52 is every day of week 52.",
        consequences="FREQ=YEARLY;BYMONTH=1 from 2025-03-15T09:00 yields 15 January at 09:00. libical instead restricts YEARLY;BYMONTHDAY to DTSTART's month and YEARLY;BYWEEKNO to DTSTART's weekday; those cases show up as differences in the libical differential.",
        tests=["tests/edge_cases.rs", "tests/rfc_examples.rs"],
        sources=[Q_DERIVED, Q_TABLE],
    ),
    dict(
        num=25,
        slug="leap-second",
        title="Second 60",
        context="RFC 5545 allows second 60 for a positive leap second; implementations without leap-second support SHOULD treat it as 59. jiff has no leap seconds.",
        decision="A DTSTART, RDATE, EXDATE or UNTIL with second 60 is read as second 59. BYSECOND=60 is accepted and read as 59 in the same way.",
        consequences="No instance is ever emitted at second 60; BYSECOND=59,60 is the same as BYSECOND=59.",
        tests=["tests/edge_cases.rs"],
        sources=[Q_LEAP_SECOND],
    ),
    dict(
        num=26,
        slug="date-dtstart",
        title="DATE-valued DTSTART",
        context="BYSECOND, BYMINUTE and BYHOUR must not be used with a DATE DTSTART and must be ignored if present; sub-daily recurrence of a DATE is not defined.",
        decision="With a DATE DTSTART the time parts are ignored, FREQ finer than DAILY is rejected, and instances are DATEs.",
        consequences="All-day events expand to dates.",
        tests=["tests/edge_cases.rs"],
        sources=[Q_TIME_PARTS],
    ),
    dict(
        num=27,
        slug="bysetpos-ordering",
        title="BYSETPOS is applied per interval, last",
        context="BYSETPOS operates on the set of instances in one interval of the rule.",
        decision="BYSETPOS selects from the sorted instances of one FREQ period after every other BY* part, and before COUNT and UNTIL.",
        consequences="FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1 is the last weekday of each month.",
        tests=["tests/edge_cases.rs", "tests/rfc_examples.rs"],
        sources=[Q_BYSETPOS, Q_ORDER],
    ),
    dict(
        num=28,
        slug="tzid-resolution",
        title="Resolving TZID values",
        context="A TZID may be an IANA name or refer to a VTIMEZONE supplied with the data.",
        decision="An IANA name (with an optional leading '/') resolves in the bundled tzdb. Otherwise the TZID must match a VTIMEZONE given to the parser, which is compiled (ADR-0035). An IANA name wins over a VTIMEZONE with the same TZID. Unknown TZIDs are errors.",
        consequences="Windows zone names work only when their VTIMEZONE is supplied.",
        tests=["tests/vtimezone.rs", "tests/dst.rs"],
        sources=[Q_VTZ_ONSET],
    ),
    dict(
        num=29,
        slug="strict-parsing",
        title="Strict parsing and the MUST NOTs",
        context="RFC 5545 lists combinations that MUST NOT be used.",
        decision="Occur rejects: BYWEEKNO outside YEARLY; BYYEARDAY with DAILY, WEEKLY or MONTHLY; BYMONTHDAY with WEEKLY; numbered BYDAY outside MONTHLY/YEARLY or with BYWEEKNO; BYSETPOS without another BY* part; COUNT with UNTIL; duplicate rule parts; out-of-range values; SKIP without RSCALE; EXRULE; unknown properties. The one RFC-mandated leniency is ADR-0026.",
        consequences="libical accepts some of these (counted as occur_error in the differential).",
        tests=["tests/edge_cases.rs", "tests/fuzz_regressions.rs", "tests/strict_parsing.rs"],
        sources=[Q_BYSETPOS, Q_BYWEEKNO, Q7529_GRAMMAR],
    ),
    dict(
        num=30,
        slug="calendars-and-rscale",
        title="Calendar systems for RSCALE",
        context="RFC 7529 names calendars by CLDR identifiers, case-insensitive, with aliases and deprecated names.",
        decision="The core has a `Calendar` trait and a native Gregorian implementation. `occur-icu` provides the other CLDR calendars through ICU4X `icu_calendar`. RSCALE names are matched case-insensitively against the vendored CLDR list (`spec/cldr-calendar.xml`); aliases map to their calendar and `islamicc` maps to `islamic-civil`. An unknown RSCALE is a hard error (RFC 7529 §6 option 2). DTSTART is converted into the calendar, the rule iterates there, and instances convert back; DATE, DATE-TIME, RDATE and EXDATE stay Gregorian.",
        consequences="Without occur-icu, only RSCALE=GREGORIAN is available.",
        tests=["crates/occur-icu/tests/rfc7529.rs", "tests/rfc7529_gregorian.rs"],
        sources=[Q7529_EXT, Q7529_REGISTRY, Q7529_COMPAT],
    ),
    dict(
        num=31,
        slug="skip-processing-points",
        title="Where SKIP is applied",
        context="RFC 7529 §4.1 places SKIP after BYMONTH (invalid month) and after BYMONTHDAY (invalid day).",
        decision="The month skip runs after BYMONTH and the day skip after BYMONTHDAY, only when those parts expand. When a month skip produces an invalid day, the day rule is re-applied. OMIT (the default) drops the date, BACKWARD moves to the previous valid day or month, FORWARD to the next.",
        consequences="RSCALE=GREGORIAN;FREQ=YEARLY;SKIP=FORWARD from 20120229 gives 1 March in non-leap years.",
        tests=["tests/rfc7529_gregorian.rs", "crates/occur-icu/tests/rfc7529.rs"],
        sources=[Q7529_ORDER],
    ),
    dict(
        num=32,
        slug="leap-month-identifiers",
        title="Leap month identifiers",
        context="RFC 7529 identifies a leap month with an L suffix on the preceding regular month; ICU's Hebrew calendar numbers months 1-13.",
        decision="Months are `MonthId { num, leap }`. ICU Hebrew month 6 maps to iCalendar 5L, ICU 7-13 to 6-12, as §4.2 specifies. Other calendars use ICU's month codes (M05L) directly.",
        consequences="No other Hebrew numbering is accepted.",
        tests=["crates/occur-icu/tests/rfc7529.rs"],
        sources=[Q7529_LEAP],
    ),
    dict(
        num=33,
        slug="rscale-ranges-and-byweekno",
        title="Value ranges under RSCALE",
        context="With RSCALE, numeric ranges are defined by the calendar.",
        decision="Without RSCALE the parser checks RFC 5545 ranges. With RSCALE, ranges are checked against the calendar when the plan is built. BYWEEKNO is only accepted with the Gregorian calendar, because no week numbering is defined for the others.",
        consequences="RSCALE=HEBREW with BYWEEKNO is an error.",
        tests=["crates/occur-icu/tests/rfc7529.rs", "tests/rfc7529_gregorian.rs"],
        sources=[Q7529_EXT],
    ),
    dict(
        num=34,
        slug="kani-kernels",
        title="Kani proofs on isolated kernels",
        context="The brief asks for Kani proofs on kernels only, not the whole expander.",
        decision="`src/kernels.rs` holds pure functions with `#[kani::proof]` harnesses: Gregorian date validity, month-index round trip (period arithmetic), the RFC 7529 day-skip mapping, the empty-period limits (400 x INTERVAL), and the time-of-day cycle. The expanders call these kernels. Proofs run with `cargo kani -p occur`; the real run is recorded in `docs/verification/kani-run.txt`. Proof substitute: the time-of-day cycle harness proves `time_of_day_cycle_is_bounded` (the cycle is at least 1 and divides 86400) for every residue, but the stronger symbolic property that the period start returns to the same time of day after exactly `time_of_day_cycle` periods and not before (return-to-start and minimality) did not finish within 18 minutes in Kani 0.68.0. It is checked instead by the exhaustive unit test `time_of_day_cycle_is_minimal_for_every_residue`, which enumerates all 86400 residues of the step modulo one day (the cycle depends only on that residue), together with `cycle_facts`. That test is a complete enumeration of the finite input space, not a sample; it is not a Kani proof.",
        consequences="Kani is not needed to build or test. CI runs `scripts/kani_run.sh` in the `kani` job, which fails when `cargo kani` fails or when fewer harnesses verify than `src/kernels.rs` defines. The plan-time emptiness check of ADR-0010 is not a Kani proof either: it is tested against the oracle by `tests/slow_rules.rs`.",
        tests=["tests/termination.rs"],
        sources=[Q7529_ORDER],
    ),
    dict(
        num=35,
        slug="vtimezone-compilation",
        title="VTIMEZONE compilation",
        context="Non-IANA TZIDs need their VTIMEZONE.",
        decision="STANDARD and DAYLIGHT sub-components are parsed (DTSTART, TZOFFSETFROM, TZOFFSETTO, RRULE, RDATE, TZNAME). Onsets are DTSTART at TZOFFSETFROM; RRULE UNTIL is UTC. Onsets are expanded with Occur's own engine up to a horizon and compiled into a transition table that answers the same gap/fold queries as a tzdb zone.",
        consequences="Beyond the last onset the final offset continues.",
        tests=["tests/vtimezone.rs"],
        sources=[Q_VTZ_ONSET, Q_UNTIL],
    ),
    dict(
        num=36,
        slug="access-api",
        title="Access API and complexity claims",
        context="The brief asks for iter, iter_rev, nth, between and contains, with O(1) only where proven.",
        decision="`between` and `contains` seek to the period containing the start and walk from there. `nth` is closed-form only for DAILY with no BY* parts and WEEKLY with only BYDAY, in a fixed-offset or floating zone (`nth_is_closed_form`); otherwise it iterates. `iter_rev` reverses a bounded set, or walks backwards from a given instant; like the forward cursor, it jumps over runs of sub-daily periods whose day, hour or minute fails a BY* part (`Gen::rev_jump` in src/cursor.rs) instead of stepping one period at a time. Every method is tested against forward iteration on the same window. No general O(1) claim is made.",
        consequences="nth on complex rules costs a forward walk. `tests/access.rs` runs its two properties with 16 cases by default (`PROPTEST_CASES` overrides it) and cross-checks the cursor against the oracle only where the oracle visits at most 200,000 candidates, so the default run stays short; every case still checks nth, contains, between and iter_rev_from against forward iteration. The `*_full` versions run the oracle on every case; they are `#[ignore]`d and run in CI's `access-heavy` job with PROPTEST_CASES=128. `iter_rev_jumps_over_failing_days` covers the reverse jump.",
        tests=["tests/access.rs", "tests/api_end_state.rs"],
        sources=[NONE],
    ),
    dict(
        num=37,
        slug="recurrence-id-overrides",
        title="RECURRENCE-ID overrides and THISANDFUTURE",
        context="An overriding component moves one instance, or with RANGE=THISANDFUTURE all later ones by the same difference.",
        decision="`Override { recurrence_id, start, this_and_future }`. The RECURRENCE-ID must have DTSTART's value type and match an instance. A plain override replaces that instance; THISANDFUTURE shifts it and all later instances by the same time difference, identified by RECURRENCE-ID (original start), not by their moved start.",
        consequences="Overrides that name no instance are errors.",
        tests=["tests/overrides.rs", "tests/api_end_state.rs"],
        sources=[Q_RANGE],
    ),
    dict(
        num=38,
        slug="multiple-rrules",
        title="Multiple RRULEs are rejected by default",
        context="§3.8.5.3 says the recurrence set from several RRULEs is undefined.",
        decision="A second RRULE is an error unless `MultipleRrules::Union` (CLI `--union`) is chosen, which takes the union and is documented as outside RFC 5545.",
        consequences="Legacy data with several RRULEs needs the explicit opt-in.",
        tests=["tests/set_semantics.rs"],
        sources=[Q_RRULE_SET],
    ),
    dict(
        num=39,
        slug="jcal-xcal-recur-codecs",
        title="jCal and xCal codecs for RECUR",
        context="RFC 7265 §3.6.10 and RFC 6321 §3.6.10, extended by RFC 7529 §8-9.",
        decision="Only the RECUR value is encoded. jCal keys are lowercase; freq and wkst keep case; count and interval are numbers; numeric parts are a number when single and an array when multiple, and both forms are read; bymonth is a string for leap months. xCal follows the RELAX NG element order with rscale and skip. Round trips preserve the iCalendar form.",
        consequences="No VCALENDAR is produced or read.",
        tests=["tests/codecs.rs"],
        sources=[Q7265_RECUR, Q6321_RECUR, Q7529_JCAL, Q7529_XCAL],
    ),
    dict(
        num=40,
        slug="no-std-alloc",
        title="no_std + alloc Gregorian core",
        context="The brief asks for an alloc-only build of the Gregorian core.",
        decision='The `occur` crate is `no_std` when its default `std` feature is off (`#![cfg_attr(not(feature = "std"), no_std)]`) and then needs only `alloc`. jiff is used with default features off. RSCALE/ICU, fuzzing, the CLI and the bindings use std.',
        consequences="The core builds for thumbv7em-none-eabihf.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=41,
        slug="bindings",
        title="C ABI, then PyO3, then WASM",
        context="Bindings come after the core is tested, in that order, and no others.",
        decision='`occur-ffi` exposes a small C ABI (`crates/occur-ffi/include/occur.h`) over the core (ABI version 3 since ADR-0057). ABI version 2 (after review): status-returning functions use distinct codes, OCCUR_SOME (1), OCCUR_NONE (0: end, no n-th instance, not an instance, or success for `occur_iter_new`), OCCUR_ERR_NULL (-1), OCCUR_ERR_LIBRARY (-2) and OCCUR_ERR_PANIC (-3), so an error is never reported as "none". Arguments are checked before any state changes: `occur_iter_next` with a NULL `out` returns OCCUR_ERR_NULL without advancing (version 1 advanced, dropped the instance and reported the end). `occur_iter_new` returns a status and writes the iterator through an out-pointer. `occur_iter_next_string` with a NULL or zero-length buffer reports the length without advancing. It returns `size_t`, so its errors are the `OCCUR_ERR_*` codes converted to `size_t` (`(size_t)OCCUR_ERR_NULL` for a NULL iterator, `(size_t)OCCUR_ERR_PANIC` for a caught panic), which no length can equal; the header\'s `OCCUR_STRING_ERR(n)` macro recovers the code. Earlier builds of ABI 2 returned 0, the end marker, on these paths. The signature is unchanged, so the version stays 2; only the error returns differ. `occur-py` (PyO3) and `occur-wasm` (wasm-bindgen) wrap the same operations. All three are licensed like the core (ADR-0022).',
        consequences="ABI 2 is not source-compatible with ABI 1 for `occur_iter_new`. Tests: `crates/occur-ffi/tests/abi.rs` calls every entry point through its symbol, one test per status case; a unit test covers the library-error and panic codes, which the public parser cannot provoke; `scripts/c_smoke.sh` compiles a C program against the header. The Python module has a pytest suite (`crates/occur-py/tests/test_occur.py`, run by scripts/py_test.sh) and the WASM module a node:test suite (`crates/occur-wasm/tests/bindings.test.mjs`, run by scripts/wasm_test.sh).",
        tests=["crates/occur-ffi/tests/abi.rs"],
        sources=[NONE],
    ),
    dict(
        num=42,
        slug="fuzz-and-differential",
        title="Fuzzing and the libical differential",
        context="The brief asks for cargo-fuzz targets and an optional differential against libical.",
        decision="`fuzz/` has parse, expand (no panic, bounded), codec and slow targets; `slow` fails any input for which iteration, nth or contains takes 1 s or more, and runs without a sanitizer so the budget measures the library. `range_end` (ADR-0052) expands rules whose DTSTART lies in the last 50 years of the Gregorian range or of an RSCALE calendar's year 9999, with large intervals, and requires values, a typed error or an end with a reason, with nth agreeing with iteration; its committed seeds in `fuzz/seeds/range_end/` include every range-end reproduction and the Buddhist DAILY input its first run found (nth's closed form ignored the RSCALE calendar's year range). Every crash input under `fuzz/artifacts/` is replayed on stable by `tests/fuzz_regressions.rs`; `range_end` inputs and seeds are replayed by `crates/occur-icu/tests/fuzz_range_end.rs`. Fuzzing is robustness evidence (no panic, bounded time), not correctness evidence. `tools/libical-diff/` compares random floating Gregorian rules against libical (RSCALE rules are not part of the differential); libical, dateutil, rust-rrule and rrule.js are comparisons, never oracles, where they contradict a verified erratum.",
        consequences="Every case of the differential that is not an exact agreement is persisted in `docs/verification/libical-diff.txt` with its inputs, both outputs or the error message, and an explanation naming the ADR that decides Occur's behaviour (ADR-0009 for DTSTART-first, ADR-0029 for strict-parsing rejections, ADR-0024, ADR-0023, ADR-0027 and ADR-0049 for rule-semantics differences, ADR-0042 for rules libical refuses). Each explanation says whether the stated property was checked on the outputs or only matched on the rule's shape; a case nothing explains is labelled unexplained.",
        tests=[
            "tests/fuzz_regressions.rs",
            "tests/slow_rules.rs",
            "crates/occur-icu/tests/fuzz_range_end.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=43,
        slug="reports-from-real-runs",
        title="CONFORMANCE.md and BENCHMARKS.md come only from real runs",
        context="The brief forbids invented results.",
        decision="CONFORMANCE.md is written by `scripts/conformance.sh` from command output (test counts per suite, clippy, fmt, checks, smoke tests) plus the recorded Kani, fuzz and libical runs, labelled with machine, toolchain and date. BENCHMARKS.md is written by `scripts/bench_report.sh` from one labelled `cargo bench --offline --bench expand` run. Anything not run is listed as not run.",
        consequences="Numbers are specific to the machine that ran them. Output paths are made repo-relative before they are written (`scripts/relpaths.py`, ADR-0050), so the reports name no directory of that machine.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=44,
        slug="docs-site",
        title="mdBook documentation",
        context="The brief asks for a docs site generated from the ADRs, RFC quotes, API, policy and conformance report.",
        decision="`tools/build_docs.py` writes `docs/book/src` (README, DESIGN, every ADR, CONFORMANCE, BENCHMARKS, and the README banner from `docs/assets/`); `scripts/build_book.sh` runs mdBook on it. README.md files become `index.md`. Relative links are rewritten for the book: links between pages of the book stay relative, and links to other repository files point at the repository on GitHub (the placeholder URL https://github.com/candavere/occur until it exists). `.github/workflows/docs.yml` publishes the book to GitHub Pages from the default branch.",
        consequences="The book is regenerated, never edited by hand.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=45,
        slug="adr-process",
        title="How ADRs and quotes are maintained",
        context="Every decision needs an ADR, linked to tests and referenced from code; RFC text must never be typed.",
        decision="ADRs are data in `tools/adr_data.py`, rendered by `tools/build_docs.py` in the Status/Context/Decision/Consequences/Tests/Sources format. Quotes are named by anchors and copied from `spec/` by `tools/quotes.py`. `scripts/check_adrs.py` fails if an ADR is missing from the index, a linked test file does not exist, or no source file references it as `ADR-NNNN`.",
        consequences="Changing a decision means editing adr_data.py and regenerating.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=46,
        slug="errata-status-7529-7265-6321",
        title="Errata for RFC 7529, RFC 7265 and RFC 6321",
        context="Errata pages for these RFCs were saved to spec/.",
        decision="RFC 7529: the saved page reports no errata. RFC 7265: errata 6360, 9035 and 4862 are Reported; none is applied. RFC 6321: the saved errata concern the appendices and examples, not §3.6.10; none changes RECUR. Statuses are taken from the saved pages.",
        consequences="If a RECUR-relevant erratum is verified later, a new ADR applies it.",
        tests=["tests/codecs.rs"],
        sources=[
            ("erratum", 6360, "errata-rfc7265.txt"),
            ("erratum", 4862, "errata-rfc7265.txt"),
        ],
    ),
    dict(
        num=47,
        slug="output-format",
        title="Output format",
        context="The CLI and bindings need one textual form for instances.",
        decision="Instances print as RFC 3339 with offset and, for zoned values, the zone in brackets (jiff's format); floating values print as civil date-times; DATE values as dates.",
        consequences="Output is stable across platforms.",
        tests=["crates/occur-ffi/tests/abi.rs", "crates/occur-cli/src/main.rs"],
        sources=[NONE],
    ),
    dict(
        num=48,
        slug="toolchain-and-verification-tools",
        title="Toolchain and verification tools",
        context="Some checks need tools beyond stable Rust: nightly with cargo-fuzz for fuzzing, Kani for the kernel proofs, mdBook for the book, wasm-bindgen-cli for the WASM tests, Node and Python 3 for the binding and script tests, a C compiler for the C smoke test, libical for the differential test and lychee for link checks.",
        decision="No `rust-toolchain.toml` pins the Rust toolchain; CI installs current stable (with clippy and rustfmt), and the recorded runs used stable Rust 1.100.1. The pinned tools are Kani 0.68.0, wasm-bindgen-cli 0.2.130, lychee 0.24.2 and libical 3.0.20; the MSRV check uses toolchain 1.88. Fuzzing uses nightly with cargo-fuzz. A step whose tool is missing is recorded as not run, never filled in. `docs/verification/kani-run.txt` is the most recent Kani run; `src/kernels.rs`, which holds every harness, has not changed since. `docs/verification/msrv-run.txt` is the most recent full MSRV run.",
        consequences="See CONFORMANCE.md for what ran.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=49,
        slug="weekly-periods-on-wkst",
        title="WEEKLY periods are WKST-started weeks",
        context="RFC 5545 makes WKST significant for a WEEKLY rule with INTERVAL greater than 1 but does not spell out where the first period starts when DTSTART is not on the WKST day.",
        decision="A WEEKLY period is a week that starts on the WKST day. Period 0 is the week containing DTSTART; period k starts k x INTERVAL weeks later (`week_start` in src/cursor.rs). BYDAY then selects days within each period. DTSTART is still the first instance (ADR-0009) even when it is not on a BYDAY day.",
        consequences="FREQ=WEEKLY;INTERVAL=2;BYDAY=SU from Friday 2023-02-03 (WKST=MO) gives Sunday 2023-02-05 and then every other Sunday. libical starts its periods elsewhere for some of these rules; they are classified under this ADR in the libical differential, with the alignment checked on Occur's output.",
        tests=["tests/rfc_examples.rs", "tests/edge_cases.rs"],
        sources=[Q_WKST],
    ),
    dict(
        num=50,
        slug="readme-generation-and-repo-checks",
        title="Generated README output, leak scan and link checks",
        context="The README shows command output and verification counts, which go stale or get typed by hand; generated reports once carried absolute paths of the machine that produced them; and links across the README, ADRs and book had no check.",
        decision="Every command output and every count in README.md sits between `<!-- BEGIN GENERATED: name -->` and `<!-- END GENERATED: name -->` markers and is written by `scripts/gen_readme_examples.py`, which runs the `occur` binary built from the workspace (fixed dates, jiff's bundled tzdb pinned by Cargo.lock) and reads counts from CONFORMANCE.md, docs/verification/ and docs/adr/; `--check` fails when the README differs, in CI and in the conformance run. The Rust example in the README is compiled and run as a doc-test. The banner in docs/assets/ is a single hand-maintained `occur-banner.svg` linked from README.md; `tools/gen_banner.py --check` verifies it when run by hand (it is not a CI step). The README's AI-assisted development section is one sentence, generated into its `ai-disclosure` block from the one constant `AI_DISCLOSURE` in `scripts/gen_readme_examples.py`, and names no tool; the verification counts are generated into `docs/testing.md`. Report generators pipe command output through `scripts/relpaths.py`, which rewrites the repository root, target directory, Cargo and rustup homes, home and temp directories to repo-relative or symbolic forms. `scripts/leak_scan.py` scans every tracked text file for absolute paths, UUIDs, e-mail addresses, private IP addresses, credential patterns, private-key blocks, high-entropy tokens, this machine's hostname and AI tool or model names (a plain-text list in the scanner), prints file:line, the rule and a redacted match (first four characters and length, so a real secret never reaches a log or a report) for each finding and exits 1; its allowlist is spec/ (byte-identical RFC copies), the scanner and its unit test for the process-wording and tool-name rules, and two entries for upstream text in the vendored shipmonk/rrule corpus (e-mail addresses in its NOTICE files, pinned source URLs in its data files). `scripts/conformance.sh` runs it over every tracked file except the report it is about to rewrite (and that report's book copy), then scans the new report at the end and fails if it has a finding. `scripts/check_links.sh` runs lychee offline over every tracked Markdown file and the built book (relative links, images and anchors) on every push and pull request, and with `--external` on a weekly schedule, excluding the placeholder repository and Pages URLs until they exist.",
        consequences="A README change that is not regenerated, a leaked path or a broken relative link fails CI. The verification block reflects the last recorded conformance run, so it is regenerated after `scripts/conformance.sh`. External link failures are reported by the scheduled job without blocking pull requests.",
        tests=["tests/repo_policy.rs", "scripts/test_leak_scan.py"],
        sources=[NONE],
    ),
    dict(
        num=51,
        slug="cross-platform-ci",
        title="Cross-platform CI",
        context="Every CI job ran on ubuntu-latest, so macOS-only symlinked temp paths and Windows line endings and path separators went unnoticed. Occur ships a CLI and C, Python and WASM bindings, and its checks compare bytes exactly (the license files' SHA-256, generator --check and README blocks).",
        decision="`.gitattributes` keeps text files LF, gives `.bat` and `.ps1` CRLF, never rewrites `LICENSE-*` and `spec/**`, and marks `*.wasm` and `*.png` binary. Every generator writes UTF-8 with explicit LF; `scripts/relpaths.py` accepts both separators, either drive-letter case and literal plus resolved prefixes without rewriting URLs, and `scripts/leak_scan.py` also flags Windows drive and UNC paths. The `test-cross` and `bindings-cross` jobs run on macos-latest and windows-latest under bash: cargo test and clippy, the Python unit tests, the byte-identical generator checks, `git diff` after regeneration, `check_license.py`, the README DST-gap CLI example, and the Python, WASM and C smoke tests (clang on macOS, MSVC `cl` on Windows). Kani, fuzzing, the libical differential, both MSRV jobs, no-std, access-heavy, link checks, the release tarball and the docs and external-link workflows stay on Linux because they need Linux-only tools or targets.",
        consequences="A platform-specific path or line-ending regression fails CI before release; Windows behaviour that cannot be reproduced locally is confirmed on the runner.",
        tests=["tests/repo_policy.rs", "scripts/test_leak_scan.py"],
        sources=[NONE],
    ),
    dict(
        num=52,
        slug="supported-range-and-end-reasons",
        title="The supported range and a typed range end",
        context="Expansion ended silently at the end of the representable range: an unbounded FREQ=YEARLY rule from 2026 gave 7974 instances, COUNT=10000 also gave 7974 with exit status 0, and `--nth 7975` said only that the set had no such instance. Three different limits applied (civil 9999-12-31 for floating and UTC values, jiff's largest instant for zoned values, and a parse error for a zoned DTSTART past that instant). ICU4X builds dates only for years -9999..=9999 of each calendar's own numbering, and the cursor computed the next period's year and month starts before its year guard ran, so RSCALE rules panicked at the end of that range (Hebrew after 6236, ETHIOAA after 4504, Buddhist after 9454, Chinese, Dangi and Japanese after 9997), and some on their first period (INTERVAL=5000 in Hebrew).",
        decision="One limit, stated in `src/range.rs`: an occurrence is inside the supported range when its civil value in its own frame (the date, the wall clock, or UTC) is at or before `MAX_CIVIL` = 9999-12-31T23:59:59 and, for a zoned value, its instant is at or before `range::max_instant()` (jiff's largest timestamp, 9999-12-30T22:00:00Z), whichever comes first; for zoned values the instant always comes first. Calendar operations that leave a calendar's own range return `Err(OutOfRange)`: the `Calendar` trait's `date_from_days`, `months`, `month_start`, `days_in_month`, `year_start` and `year_len` return `CalResult`, so a third-party calendar reports the end instead of panicking. The built-in Gregorian calendar computes years -20000..=20000; `occur-icu` checks ICU4X's -9999..=9999 before every call. `year_len` is computed from the year's own months, so the last year of a calendar has a length without asking for the year after it. Both strategies treat `OutOfRange` as the end of the sequence, never as a panic and never as a skipped period; a period whose successor is out of range is marked last. Expansion ends with an `EndReason`: `Exhausted`, `Count`, `Until`, `RangeEnd` or `EmptySpan`, reported by `Iter::end_reason`, `Instances::end_reason` and `SetIter::end_reason` once they have returned `None` (the iterator item type is unchanged). A COUNT reached, or an UNTIL that lies inside the range, is reported as such even when the next period is also past the range. In a set, a rule that ended at the range makes the whole set end there; one rule's reason is the set's; several rules that ended differently report `Exhausted`. `RecurrenceSet::nth_or_end` returns `Nth::Instance` or `Nth::End(reason)`, so a position past the range is `Nth::End(RangeEnd)`; `nth` keeps returning `None` for it. `between` and `contains` return what lies inside the range: a window past it is empty, and a key past it is not contained. DTSTART at the boundary: a DTSTART that can be represented is valid and yields a one-instance set ending in `RangeEnd` (also when the RRULE's RSCALE calendar cannot express it, `Plan::start_out_of_range`); a zoned DTSTART past jiff's largest instant is `Error::OutOfRange`, not a parse error. The CLI prints every instance that fits, then `occur: stopped at the end of the supported range (...)` on standard error, and exits 0; `--nth` past the range says so on standard error and exits 1.",
        consequences="Panics from the calendar's year range are gone; `crates/occur-icu/tests/range_end.rs` and `tests/range_end.rs` keep every reproduction, and `scripts/range_repros.sh` prints them as a CLI transcript. The `Calendar` trait changed shape; there is no release yet, so there is no compatibility promise. The FFI's `catch_unwind` stays as a last line of defence only.",
        tests=[
            "tests/range_end.rs",
            "crates/occur-icu/tests/range_end.rs",
            "crates/occur-cli/src/main.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=53,
        slug="tzdb-version-api",
        title="Naming the bundled tzdb",
        context="Results for zoned values depend on the IANA tz database. jiff's bundled copy is pinned by Cargo.lock (ADR-0002), but a lockfile pin is a build property; a caller holding an output could not tell which tzdb produced it.",
        decision="`occur::tzdb_version()` returns the version string of the bundled database (`jiff_tzdb::VERSION`; `jiff-tzdb` is a direct dependency at the exact version jiff already locks, so the dependency tree is unchanged). The CLI prints it with `--version`, the C ABI with `occur_tzdb_version()`, Python with `occur.tzdb_version()` and WASM with `tzdbVersion()`. Determinism is documented as holding for a given Occur version and Cargo.lock.",
        consequences="An output can be stored with the tzdb version that produced it. Updating jiff-tzdb changes the version string and can change zoned results.",
        tests=["crates/occur-ffi/tests/abi.rs", "crates/occur-cli/src/main.rs"],
        sources=[NONE],
    ),
    dict(
        num=54,
        slug="rscale-termination",
        title="RSCALE rules run to the range end",
        context="The empty-span limit of ADR-0010 is a proof only for the Gregorian calendar, whose dates repeat every 146,097 days. The cursor applied the same Gregorian period counts to every calendar, and the plan-time proof is skipped for non-Gregorian calendars (`Plan::sub_daily_unreachable`). Leap-month rules with a weekday filter have gaps of more than 400 years: RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=5L;BYMONTHDAY=1;BYDAY=WE;COUNT=4 from 2026-02-17 has its fourth instance on 2658-06-23, 592 years after the third, and the cursor stopped after three while the oracle found four. The Hebrew calendar repeats exactly only every 689,472 years, longer than the supported range; the Chinese calendar has no exact cycle.",
        decision="For RSCALE calendars other than Occur's native Gregorian the cursor never stops on the empty-span limit; it runs until the end of the supported range (ADR-0052), bounded by the calendar's own year range. For Gregorian rules, one empty full cycle still proves exhaustion and ends the rule with `EmptySpan` (ADR-0010). The time-of-day cycle check, which involves no calendar, applies to every calendar.",
        consequences="Cursor and oracle agree on the 592-year gap and on a property test over Chinese, Dangi and Hebrew leap-month rules with BYDAY filters run to the range end (`leap_month_weekday_rules_agree_to_the_range_end`). An RSCALE rule that can never match walks to the range end instead of stopping early; ADR-0055 keeps that walk short.",
        tests=[
            "crates/occur-icu/tests/range_end.rs",
            "crates/occur-icu/tests/properties.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=55,
        slug="rscale-month-walk",
        title="Linear month arithmetic for RSCALE calendars",
        context="RSCALE=CHINESE;FREQ=MONTHLY;BYMONTH=11L ran past 120 s with no output, and the time grew with the square of the span (10 instances 0.34 s, 20 instances 1.8 s, 40 instances 8.75 s): `Gen::month_at(k)` stepped from DTSTART to period k for every k, one calendar year at a time, asking the calendar for each year's months.",
        decision="Period k's month is reached from the last visited period (`Gen::last_month`), not from DTSTART, and the months of recently visited years are cached (`MonthWalk`, 8 years). Gregorian keeps its closed form.",
        consequences="The unbounded 11L rule reaches the range end in about 0.07 s in a release build (`scripts/range_repros.sh`). The test bound is a count of calendar operations, not a time: `monthly_leap_month_rule_reaches_the_range_end_in_linear_steps` in `crates/occur-icu/tests/range_end.rs` counts them through a wrapping `Calendar` (404,143 from 2026 to the range end, about 4 per month) and fails above 1,250,000, so it cannot fail on a slow runner. A BENCHMARKS.md row times it.",
        tests=["crates/occur-icu/tests/range_end.rs"],
        sources=[NONE],
    ),
    dict(
        num=56,
        slug="override-shift-past-range",
        title="A THISANDFUTURE shift past the range",
        context="`set.rs` converted a UTC value to DTSTART's zone with `Timestamp::from_second(...).expect(\"range\")`, which panicked for an RDATE such as 99991231T230000Z (after jiff's largest instant) once a RANGE=THISANDFUTURE override applied to it.",
        decision="Where an override is built, a RECURRENCE-ID or new start with no local time in DTSTART's zone is `Error::OutOfRange`. During iteration, an instance whose shifted value lies past the supported range (or has no local time in DTSTART's zone) ends the set: it and everything after it are not produced, and the end reason is `RangeEnd`.",
        consequences="The reproduction yields the three in-range instances and reports the range end. A later THISANDFUTURE override with a negative shift cannot bring instances back once the set has ended there.",
        tests=["tests/range_end.rs"],
        sources=[NONE],
    ),
    dict(
        num=57,
        slug="c-abi-v3",
        title="C ABI version 3",
        context="The C ABI had no way to report why an iterator ended, an iterator returned `OCCUR_NONE` after an earlier `OCCUR_ERR_PANIC`, and the tzdb version was not exposed.",
        decision="ABI version 3: `occur_iter_end_reason` returns an `OCCUR_END_*` code (EXHAUSTED 1, COUNT 2, UNTIL 3, RANGE 4, EMPTY_SPAN 5; NOT_YET 0 before the end). `occur_set_nth_or_end` is `occur_set_nth` that also writes the end reason when there is no n-th instance. An iterator that returned an error is poisoned: every later `occur_iter_next`, `occur_iter_next_string` and `occur_iter_end_reason` call returns the same error, never `OCCUR_NONE`. `occur_tzdb_version` returns a static string (ADR-0053). Every v2 function keeps its signature.",
        consequences="`occur_abi_version()` and `OCCUR_ABI_VERSION` are 3. `crates/occur-ffi/tests/abi.rs` and both C smoke tests check the end reasons and the version.",
        tests=["crates/occur-ffi/tests/abi.rs"],
        sources=[NONE],
    ),
    dict(
        num=58,
        slug="chinese-calendar-after-2100",
        title="Chinese dates after 2100 are ICU4X's approximation",
        context="ICU4X's Chinese and Dangi calendars use a precomputed table up to 2100 and a simplified mean-terms calculation after it. Occur's RSCALE calendars come from ICU4X (ADR-0030), so ICU4X cannot be the reference that checks them.",
        decision="`tools/calendar_crosscheck.py` (run by `scripts/calendar_crosscheck.sh`, output in `docs/verification/calendar-crosscheck.txt`) compares Occur with libraries that do not use ICU4X: sxtwl for the Chinese calendar, and convertdate and pyluach for the Hebrew calendar. Occur claims Chinese dates only up to 2100, where every New Year from 1901 and all 74 leap months from 1900 agree with sxtwl; after 2100 they differ (the first New Year difference is 2104, and 8 of 37 leap months agree from 2101 to 2200). Chinese dates after 2100 are documented as ICU4X's approximation, not astronomical. Hebrew dates agree with both libraries on every 1 Tishrei and every 1 Adar (1 Adar I in leap years) from 1900 to 6199.",
        consequences="The README's RSCALE section and FAQ say that Chinese dates after 2100 are approximate. A second implementation, not a table, is needed to check them. The cross-check needs the three Python packages; without them it reports not run.",
        tests=[
            "crates/occur-icu/tests/range_end.rs",
            "crates/occur-icu/tests/rfc7529.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=59,
        slug="calendar-range-end-per-rule",
        title="Each RSCALE calendar's own range end, in both strategies",
        context="Review after ADR-0052 found the oracle one period short of the cursor near a calendar's range end in 333 of about 2,600 random RSCALE rules (a Japanese MONTHLY rule from 9999-11-01 gave November only): `scan_month` and `scan_year` reported a month or year as out of range when the day after it was, and the MONTHLY INTERVAL walk's `?` dropped the current period when the step after it left the range. The range_end fuzz target never ran the oracle, so CI did not see it. The CLI's range note also said 9999-12-31 for calendars that end earlier (Hebrew in 6239, Ethiopic Amete Alem in 4507, Buddhist in 9456).",
        decision="A month or year is out of range only when the range cuts it: the oracle compares the scanned span with the calendar's own `month_start`/`days_in_month` and `year_start`/`year_len`, so the last period of a calendar is complete. A step past the range ends the walk after the current period, not before it. A period with a candidate day the calendar cannot represent (SKIP=FORWARD past the calendar's last day) is the range end: none of its instances are emitted, since BYSETPOS and SKIP select over the whole period. This is the cursor's existing behaviour, now the oracle's too. Stated exactly: a day is a candidate of its period when it passes every limit that can be tested without the rule's calendar (the plain weekday of BYDAY, which both strategies test first); a period ends the sequence, with none of its instances emitted, when one of its candidates cannot be represented by the calendar or when testing a remaining limit (BYMONTH, BYMONTHDAY, BYYEARDAY, an ordinal BYDAY's month or year) needs a calendar operation that is out of range. A day the weekday test rejects never ends the sequence, whatever its date (ADR-0061, B2). For YEARLY and WEEKLY rules this drops the representable days of the calendar's last, cut period even without BYSETPOS; that is deliberate, so that one rule covers every frequency and BYSETPOS and SKIP never select over a partial period. `RecurrenceSet::calendar_range_end` returns the last Gregorian date an RRULE's calendar can represent when that is earlier than 9999-12-31, found by bisection over `date_from_days` so it holds for any `Calendar`; the CLI's range note uses it.",
        consequences="The range_end fuzz target and `crates/occur-icu/tests/fuzz_range_end.rs` now compare the cursor with the oracle up to the range end for every rule of DAILY or coarser frequency whose DTSTART lies in the last 60 years of its calendar's range; a deterministic sweep covers every calendar the target knows (13 calendars, 2 start years, 4 start days, 7 rule shapes, 4 intervals) and failed before the fix. Sub-daily rules and earlier starts are not compared there because the oracle scans every period.",
        tests=[
            "crates/occur-icu/tests/fuzz_range_end.rs",
            "crates/occur-icu/tests/range_end.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=60,
        slug="huge-indexes",
        title="Indexes past the range in the direct-access path and the bindings",
        context="`nth` with an index of 2^63 or more converted `u64` to `i64` with `as`, which went negative: the WEEKLY closed form panicked indexing its offsets and the others produced a date before DTSTART. An index such as 5,567,833,553,318 on a DAILY rule gave a civil value far past the range, and `DateTime::from_civil_seconds` wrapped its year into i32 (year -1935656659, exit 0). wasm-bindgen converts a JavaScript number to a wasm32 `usize` modulo 2^32, so a large index silently became a small one.",
        decision='Every step of the closed forms is checked (`i64::try_from`, `checked_mul`, `checked_add`), and the civil value is compared with `MAX_CIVIL` before it is converted. An index whose instance would lie past the range, or past i64, is `Nth::End` with the set\'s end reason: `RangeEnd`, or `Until` or `Count` when those end the set inside the range first (ADR-0061). `nth` returns `None`; the C ABI returns `OCCUR_NONE` with the matching `OCCUR_END_*` code; Python returns `None` and `(None, "range-end")` (or the other reason); the CLI exits 1 with the reason. It is never a panic, a wrapped value or a date before DTSTART, as ADR-0052 specifies. The WASM `nth` and `nthEndReason` take a JavaScript number and throw for a negative, non-integer or larger-than-`usize::MAX` value instead of wrapping it. Python raises OverflowError for values outside `usize` (u64 on 64-bit hosts), as PyO3 does; the narrowing on 32-bit hosts is listed under Known issues in the README.',
        consequences="Tests cover 2^63 - 1, 2^63, u64::MAX and 5,567,833,553,318 for SECONDLY, MINUTELY, HOURLY, DAILY and WEEKLY (with and without BYDAY) in Rust, the CLI, the C ABI and Python, and the WASM bounds in Node. The largest WASM index is 4294967295 on wasm32.",
        tests=["tests/range_end.rs", "crates/occur-ffi/tests/abi.rs"],
        sources=[NONE],
    ),
    dict(
        num=61,
        slug="limit-arithmetic",
        title="Arithmetic near a limit: emit first, then step",
        context="Independent review of round 5 found four bugs of one shape: the next step (next period, next day, next index) was computed, and could fail or wrap, before the current result was emitted or the real end reason decided. B1: `FREQ=YEARLY;INTERVAL=2147483647;BYMONTH=6` from 2026-01-01 lost 2026-06-01 in the oracle (`year.checked_add(i as i32)?` ran before period 0 was emitted), the cursor lost it at INTERVAL >= 2^31 (`i32::try_from(i)?` outside the step chain), and at 4294967295 the oracle's `i as i32` was -1 and it walked backwards. B2: the cursor called `date_from_days` before the plain BYDAY test, so a SKIP=FORWARD day past ETHIOAA's range that BYDAY rejects ended the rule one instance early. B3: `nth_or_end` compared n with COUNT before the range, so `FREQ=DAILY;COUNT=10000` from 9999-12-30 said COUNT for n = 10000 while iteration (2 instances) said RangeEnd. B4: `nth` on a rule with no closed form (zoned SECONDLY) walked every instance, so `--nth 18446744073709551615` ran for hours, and the cursor's `emitted: u32` would wrap after 2^32 instances (about 136 years of SECONDLY). The differential that missed them capped INTERVAL at 400 and never asked for huge indexes.",
        decision="Every walk in `src/cursor.rs`, `src/oracle.rs`, `src/access.rs` and `src/set.rs` follows one rule: emit everything the current period legitimately contains; only then compute the next period, with checked arithmetic and no `as` narrowing; if that fails, end with `RangeEnd`. The oracle's YEARLY step and the cursor's next-year bound use `i32::try_from(i).ok().and_then(|i| y.checked_add(i))`, and a failed step marks the current period last. The cursor tests the plain weekday before any calendar call, as the oracle does (the precise candidate rule is in ADR-0059). COUNT is the end reason only when instance COUNT - 1 lies inside the range, so the closed forms ask for that instance instead of comparing n with COUNT. `nth_or_end` first bounds the number of members: base members have distinct keys between the smallest of DTSTART and the RDATEs and the largest of the RDATEs and each rule's range-end key, plus one per override; an index at or past that bound is `Nth::End` with the set's end reason, found without walking the set: a set or rule with at most 3 members is walked; a rule with a closed form answers in O(1); a rule without COUNT is walked from the period before the earlier of its UNTIL and its range end, since a Gregorian rule with 3 members repeats every 400-year cycle and so cannot end by an empty span later (ADR-0010), and RSCALE rules never do (ADR-0054). `Cursor::emitted` is `u64`. `clippy::cast_possible_truncation`, `cast_possible_wrap` and `cast_sign_loss` are denied in the four files; lengths go through `len_i64` / `len_u64` and indexes through `usize::try_from`. `clippy::arithmetic_side_effects` is not denied: it would flag every `+` on day numbers that are bounded by the calendar range; overflow there is caught by debug-build overflow checks in every test and fuzz run instead. A `step-count` feature counts periods visited per thread (`occur::steps`, hidden from the docs) with a budget, so cost bounds are asserted in steps, never in wall-clock time.",
        consequences="The uncapped differential (`fuzz/fuzz_targets/limits_check.rs`, run by the `limits` fuzz target and on a fixed seed by `crates/occur-icu/tests/limits_differential.rs`) draws INTERVAL from the whole u32 range, indexes from the whole u64 range and DTSTART from each calendar's whole range, biased toward the limits, over every supported RSCALE calendar plus Gregorian with DATE, floating, UTC and zoned starts, BYMONTH (with leap months), BYMONTHDAY, BYDAY (with and without ordinals), BYSETPOS, SKIP, COUNT, EXDATE and RDATE. It bounds the work by a horizon of a few periods for the oracle, 400 members compared and a step budget, not by narrowing the inputs. Its four fixed inputs failed on round 5, one per blocker. Residual cost, documented rather than hidden: an index below the member bound on a set with no closed form still walks that many members (at most about 2.5 x 10^11 for SECONDLY from 2026), and a COUNT rule with no closed form asked for an index past its end walks up to COUNT members (at most 2^32 - 1) to tell Count from RangeEnd. The differential skips indexes between 400 and 2^40 on such sets and reports how many it skipped.",
        tests=[
            "crates/occur-icu/tests/limits_differential.rs",
            "tests/range_end.rs",
            "crates/occur-icu/tests/range_end.rs",
        ],
        sources=[NONE],
    ),
    dict(
        num=62,
        slug="portable-gate-scripts",
        title="The gate scripts run on stock macOS",
        context="On macOS the conformance gate failed 2 of 22 steps: `scripts/range_repros.sh` used GNU `timeout` and `date +%s%N`, which BSD date lacks, and `scripts/check_links.sh` used `mapfile`, which macOS's Bash 3.2.57 lacks. The maintainer develops on a Mac, and no CI job ran the gate there.",
        decision='`scripts/timed.py` runs a command with a time limit and prints its exit code (124 on timeout, as GNU timeout does) and run time in milliseconds; `range_repros.sh` uses it. `check_links.sh` fills its file list with a `while read` loop. `conformance.sh` runs each sub-script with `"$BASH"`, so the Bash that runs the gate runs every step. `tests/repo_policy.rs` (`gate_scripts_run_on_stock_macos`) fails when a script the gate runs uses a Bash 4 feature (mapfile, readarray, associative arrays, namerefs, case conversion, `|&`, `&>>`, coproc) or a GNU-only tool or flag (`timeout`, `date %N`, `sed -i`, `readlink -f`, `sha256sum`, `nproc`, `grep -P`, `find -printf`, `xargs -r`). The `gate-macos` CI job runs the whole gate with `/bin/bash` on macos-latest.',
        consequences="The conformance gate has run on macOS arm64. Scripts outside the gate (`release_tarball.sh`, `kani_run.sh`, `fuzz_run.sh`) stay Linux-only, as their CI jobs are.",
        tests=["tests/repo_policy.rs"],
        sources=[NONE],
    ),
    dict(
        num=63,
        slug="step-budget-contract",
        title="Every query call is bounded by a step budget",
        context="Round 6 left one residual cost (ADR-0061): `nth` on a set with no closed form walked every member up to the index, and a COUNT rule asked for an index past its end walked up to COUNT members to tell Count from RangeEnd. On round 6, `occur --nth 18446744073709551615` on a zoned `FREQ=SECONDLY;COUNT=4294967295` rule, the same with 2^63, and zoned SECONDLY `--nth 100000000` each ran past 30 s; `--nth 1000000` took 0.5 s. `between` with COUNT or with overrides scanned from DTSTART. Nothing bounded the work of one public call.",
        decision="A step is one period visited by the cursor, the reverse cursor or the oracle (the unit of `occur::steps`). Every public call that is not a lazy iterator gets a fresh step budget, `Options::step_budget`, default `DEFAULT_STEP_BUDGET` = 2,000,000 (about one second of zoned SECONDLY walking on the reference machine): `nth`, `nth_or_end`, `end_reason`, `between`, `between_keys`, `contains`, `expand`, and the collecting forms of `iter_rev` and `iter_rev_from`. One budget covers the whole call, every RRULE of a union, EXDATE, RDATE and overrides included. When it is spent the walk stops and the call returns `Error::StepBudgetExceeded { steps }`, never a partial or wrong answer; the CLI prints the message and exits 3 (an internal error is now exit 4). Lazy iterators (`iter`, `instances`, `rule_occurrences`, the reverse iterator of a set without COUNT or overrides) are not budgeted: each `next` is bounded by the termination limits of ADR-0010 and ADR-0054, and the caller decides how many to take. Before any walk: a uniform rule answers by its closed form (ADR-0036); when every RRULE has COUNT and the index is at or past the sum of the COUNTs, the RDATEs and the overrides, the answer is `Nth::Beyond { bound }` with zero periods visited (the CLI exits 1 and names the bound); `end_reason` gives the reason within the budget when the caller wants it. `between` starts at the window when a rule has no COUNT, when a COUNT rule's closed form counts the instances before the window's period, and when every override is RANGE=THISINSTANCE; otherwise it walks from DTSTART within the budget. An RSCALE sub-daily rule whose reachable times never fall on a BYDAY weekday ends at once (`Plan::sub_daily_unreachable` runs the weekday part of the joint analysis for every calendar).",
        consequences="The B1 commands answer in milliseconds (exit 1); zoned SECONDLY `--nth 100000000` exits 3 after about one second. `nth` and `nth_or_end` take `u64`, so no index is narrowed to `usize` on 32-bit targets (round 7, B7). The uncapped differential no longer skips indexes: a walked index is compared with iteration, and a budget error is counted and must come after the whole budget. This supersedes the residual-cost paragraph of ADR-0061. ADRs are frozen after this one.",
        tests=[
            "crates/occur-icu/tests/adoption.rs",
            "crates/occur-cli/tests/exit_codes.rs",
            "crates/occur-icu/tests/limits_differential.rs",
        ],
        sources=[NONE],
    ),
]

# Amendments after the ADRs were frozen at ADR-0063 (CONTRIBUTING.md): each is
# also a "Decisions" line in the CHANGELOG entry of the release that made it.
# Rendered as an "Amendments" section of the ADR and after its decision in
# docs/DESIGN.md.
AMENDMENTS = {
    23: [
        "End state (unreleased, version to be chosen by the maintainer): Build step 2 (clarification, behaviour unchanged): the YEARLY period is the calendar year. A day of that year is selected when its week number, counted in the week-numbering year the day belongs to, is listed; negative values count from the end of that week-numbering year. So in FREQ=YEARLY;BYWEEKNO=1 the last days of December that belong to week 1 of the next year are instances of the December year's period, not of the next year's, which matters with INTERVAL > 1 and with BYSETPOS (python-dateutil reads it the same way). The independent oracle first took the whole week-numbering year as the period and disagreed on `DTSTART;TZID=America/Havana:20071026T230800` with `FREQ=YEARLY;BYWEEKNO=1,52;INTERVAL=25;COUNT=10;BYMONTH=1,3,10,12`; the library's reading was kept and is open to the maintainer's review.",
    ],
    9: [
        "0.1.1: The shipmonk/rrule corpus (round 6, docs/incompatibilities.md) has 221 cases whose source drops a DTSTART that does not match the rule and does not count it for COUNT (python-dateutil, ical.js, libical, Ical.Net, pycalendar, rust-rrule). Each matches Occur once that policy is emulated. The decision stands: RFC 5545 §3.8.5.3 leaves such sets undefined, and Occur keeps DTSTART as instance 0. Documented only; no option is added in 0.1.x.",
        "End state (unreleased, version to be chosen by the maintainer): Build step 2 (written down, behaviour unchanged): a candidate whose instant is earlier than DTSTART's is dropped, and COUNT takes the first members by instant (by civil time for floating and DATE values), the same comparisons ADR-0012 and ADR-0013 use for UNTIL, RDATE and EXDATE. They differ from civil-time comparisons only for a time in a DST gap, which resolves to a later instant than its civil order suggests (for example `DTSTART;TZID=Pacific/Chatham:20240929T035723` with `FREQ=HOURLY;INTERVAL=45;BYMINUTE=0,30`: the gap times 03:00:23 and 03:30:23 resolve to 04:00:23 and 04:30:23 +13:45, after DTSTART, and are instances). The independent oracle first compared in civil time and disagreed; this reading was kept.",
    ],
    21: [
        "0.1.1: Corrected. The decision named a `rust-toolchain.toml` pin that is not in the repository; CI has always used current stable.",
    ],
    24: [
        "0.1.1: RFC 8984 (JSCalendar) §4.3.3.1 step 3 decides two cases this ADR leaves to the expand/limit table: for FREQ=YEARLY without BYYEARDAY, a rule with BYMONTHDAY but no BYMONTH (and no BYWEEKNO) takes DTSTART's month, and a rule with BYWEEKNO but no BYDAY or BYMONTHDAY takes DTSTART's weekday. libical, Ical.Net, sabre/vobject, Mozilla and ical.js agree with RFC 8984; python-dateutil agrees with Occur. In the shipmonk/rrule corpus (round 6) 58 cases differ only for this reason (46 in its JSCalendar reference set, 12 in the library cases), each confirmed by re-running with the RFC 8984 part added. BYWEEKNO=-53 without BYDAY is one of them: Occur picks the right weeks (week -53 exists only in a 53-week year, where it is week 1) and returns every day of them. No behaviour change in 0.1.x; an RFC 8984 inference mode is planned as an opt-in for 0.2.0.",
    ],
    29: [
        "0.1.1: One exception, found by the shipmonk/rrule corpus (lib-recur's invalid rules): the RRULE parser skips empty rule parts (`FREQ=DAILY;;COUNT=2`, a leading or trailing `;`), which RFC 5545's `recur` grammar does not allow. It stays accepted in 0.1.x so input that parses today keeps parsing, and is pinned by `empty_rule_parts_are_skipped` in tests/edge_cases.rs. 0.2.0 rejects empty rule parts.",
        "End state (unreleased, version to be chosen by the maintainer): The parser and codec leaks are closed in one pass, reversing the 0.1.1 exception: `Rule::parse` and `RecurParts::from_ical` share one splitter that rejects an empty rule part (`;;`, a leading or trailing `;`, or an empty value) and strips a leading `RRULE:` in any letter case; RDATE and EXDATE lists reject empty values (`a,,b`, a trailing comma, an empty value); RRULE lines in `RecurrenceSet::parse_with` are split by the content-line parser, so a ':' inside a quoted parameter value is not the value separator; a VTIMEZONE with an empty or repeated TZID is rejected; an observance RDATE or EXDATE accepts only `VALUE=DATE-TIME` and `X-` parameters (TZID, `VALUE=DATE`, `VALUE=PERIOD` and other parameters are rejected instead of ignored); BYDAY is kept in one canonical order (weekday, then a plain weekday before its ordinals, then ordinals ascending), so `Rule` equality and `Display` do not depend on the order written; a BYSETPOS value out of range is reported as BYSETPOS (it said BYYEARDAY). `Rule` equality and hashing are canonical, with RSCALE compared case-insensitively (RFC 7529 §4). `empty_rule_parts_are_skipped` became `empty_rule_parts_are_rejected` (tests/edge_cases.rs); the other leaks are pinned in tests/strict_parsing.rs. Three frozen shipmonk/rrule corpus outcomes changed, all from accepted to rejected: lib-recur's invalid rules 005, 006 and 012, now passes. Unknown properties are still rejected by default; skipping them is the opt-in `UnknownProperties::Ignore` (ADR-0001, amended).",
    ],
    34: [
        "0.1.1: The CI `kani` job no longer has `continue-on-error`, and `scripts/kani_run.sh` exits 1 on a failed or missing proof (it used to pipe `cargo kani` into `grep`, losing its exit code).",
        'End state (unreleased, version to be chosen by the maintainer): Build step 2: four more harnesses, each asserting exact equalities rather than bounds: the civil day round trip with the successor day and the 400-year cycle (146,097 days) over the supported range, the civil seconds round trip, the minimality of `time_of_day_cycle_of_residue`, and the WEEKLY closed-form index arithmetic (`weekly_day_after_first_week`, `weekly_instances_before_week`, now used by `access.rs`) with its inverse count. Each harness calls a check function that a unit test also runs over sampled or exhaustive inputs, so the bodies compile and run on stable. `scripts/kani_run.sh` counts every `#[kani::proof]` under `src/`. The arithmetic BYSETPOS harness waits for that code (build step 3).',
    ],
    42: [
        "0.1.1: The CI `fuzz-smoke` job no longer has `continue-on-error`, and `scripts/fuzz_run.sh` exits 1 when any target crashes, times out or runs out of memory (it used to record each exit code and exit 0).",
        'End state (unreleased, version to be chosen by the maintainer): Build step 2: the `expand` target no longer skips the comparison when the internal oracle returns an error; that is a failure unless the cursor returns the same error kind. New targets `cursor_parity`, `compat` (a placeholder over the existing parse options until the Compat policy exists) and `cartesian_dos` (huge BYxxx products within the step budget, run without a sanitizer); their checks are shared with tests/fuzz_regressions.rs. The scripts set `pipefail` where the shell supports it. The full YEARLY cartesian product does not yet meet the cartesian_dos bound; its replay is ignored until build step 3.',
    ],
    48: [
        "0.1.1: Corrected. The decision named a pinned stable Rust 1.100.1; there is no `rust-toolchain.toml`, and 1.100.1 is the version the recorded runs used.",
    ],
    60: [
        "0.1.1: The README has no Known issues section (it was removed before 0.1.0). The narrowing of Python indexes on 32-bit hosts is a limit of the Python binding, which is experimental, unpublished and not supported yet.",
    ],
    50: [
        "0.1.1: The leak scan's tool names are a plain-text list (they were ROT13-encoded, which was not disclosed), and the allowlist grew from one entry to seven, each by path and rule: the scanner and its test, and two entries for upstream text in the vendored shipmonk/rrule corpus (NOTICE addresses and pinned source URLs). `tools/gen_banner.py --check` is not a CI step (it was removed before 0.1.0); this ADR said it was. The README's AI disclosure is one sentence from the constant `AI_DISCLOSURE` and names no tool, and the verification block moved to docs/testing.md.",
    ],
    1: [
        "End state (unreleased, version to be chosen by the maintainer): Three boundary helpers are added and the scope is unchanged (no VEVENT or VCALENDAR parsing): `RecurrenceSet::from_parts` builds a set from values a caller's own iCalendar parser already holds, running the same checks as parsing; `Options::with_unknown_properties(UnknownProperties::Ignore)` (default `Reject`) skips content lines other than DTSTART, RRULE, RDATE, EXDATE and VTIMEZONE so a whole component's lines can be passed (EXRULE is still rejected, and so is an unknown property inside a VTIMEZONE); `RecurrenceSet::to_ics_lines` writes DTSTART, RRULE, RDATE and EXDATE lines back, without overrides or VTIMEZONE blocks. `Rule::to_text` describes a rule in English only; its wording is not an interface.",
    ],
    11: [
        'End state (unreleased, version to be chosen by the maintainer): The oracle is verification scaffolding, not API: `Strategy` is reached as `occur::__internal::Strategy` (it is no longer re-exported at the crate root), and `RecurrenceSet::expand`, `complete_below` and `nth_is_closed_form` are `#[doc(hidden)]`. The `kernels` and `steps` modules, `value::ContentLine` and `tz::{key_floor, key_ceiling, civil_floor, civil_ceiling}` are `#[doc(hidden)]` too and are also re-exported under `occur::__internal`, which the tests, fuzz targets, benchmarks and CLI use. Nothing behind `__internal` is covered by semver.',
        'End state (unreleased, version to be chosen by the maintainer): Build step 2: an independent oracle, `tests/independent_oracle/`, shares no code with the library (own parser, calendar arithmetic and expand/limit logic; jiff only for zone lookups and the local-to-instant step) and is compared with the cursor and every access call on the RFC 5545 examples, the Gregorian RFC 7529 example and 3,000 fixed-seed random zoned, UTC, floating and DATE sets with DST transitions, RDATE, EXDATE, UNTIL, BYSETPOS and overrides. The cursor and the internal oracle described here still share the parser and the calendar arithmetic; the independent oracle is what does not. RSCALE, SKIP, VTIMEZONE, GapPolicy::Skip and multiple RRULEs are outside it (docs/testing.md).',
    ],
    36: [
        "End state (unreleased, version to be chosen by the maintainer): `iter_rev` and `iter_rev_from` return the concrete `RevIter` (they returned `Box<dyn Iterator>`). `Iter`, `Instances`, `SetIter`, `RevIter` and the new `InstancesRev` are `Send + Sync + Debug + FusedIterator`, checked by a compile-time test; the internal rule streams are `Send + Sync + Debug`, and the cursor's month cache moved from `RefCell` to plain fields behind `&mut self` so that the iterators are `Sync`. `between_instances`, `nth_instance`, `instances_rev` and `instances_rev_from` are the access calls with each instance's RECURRENCE-ID, under the same step budget (ADR-0063). `Error::kind()` returns a `#[non_exhaustive]` `ErrorKind`.",
        "End state (unreleased, version to be chosen by the maintainer): `Stamp`, `value::Kind`, `Occurrence`, `Nth`, `Instance`, `Override` and `Range` implement `Eq` and `Hash`. jiff stays in the public enums (it is not wrapped or put behind a feature). `Occurrence` derives both from jiff's `ZonedDateTime`, which compares and hashes by instant, so two zoned occurrences at the same instant are equal whatever their zones. jiff's `TimeZone` has `Eq` but not `Hash`, and its equality resolves IANA aliases (`US/Eastern` equals `America/New_York`), so the `Hash` of `Stamp` and `Kind` leaves the zone out: equal values hash equally, and values that differ only in their zone collide.",
        "End state (unreleased, version to be chosen by the maintainer): Build step 2 (fix): the DAILY and WEEKLY closed forms assumed one instant per civil day, which a zone that skips a whole calendar day breaks (a gap of 24 hours or more: Pacific/Apia and Pacific/Fakaofo on 2011-12-30, or a VTIMEZONE defining one), because the shifted instance of the skipped day lands on the next day's. `nth` and the COUNT-aware start of `between` now check the zone's transitions between DTSTART and the answer and use iteration when such a gap lies there. Found by the independent oracle; pinned by `whole_day_gap_closed_forms_match_iteration` in tests/dst.rs.",
    ],
    37: [
        'End state (unreleased, version to be chosen by the maintainer): `Override` and `Instance` are `#[non_exhaustive]` with private fields (held from 0.1.1) and getters (`recurrence_id()`, `start()`, `range()`; `start()`, `recurrence_id()`, `is_moved()`, `into_parts()`). `Override::cancelled(recurrence_id)` removes one instance, as an overriding component with STATUS:CANCELLED does; like a moved instance, its RECURRENCE-ID must identify an instance of the set, so `Override::start()` returns `Option<&Stamp>`. `Observance`, `VTimeZone` and `tz::Resolved` are `#[non_exhaustive]` too; `Observance` and `VTimeZone` have private fields and getters.',
    ],
    47: [
        'End state (unreleased, version to be chosen by the maintainer): The CLI adds `--json` (one JSON object per instance: `start` and `recurrence_id` as the text output prints them, `value_type`, `tzid`, `utc_offset_seconds`, and `key`, which is `Occurrence::key`), `--text` (each RRULE in English), `--ignore-unknown`, and a stderr notice when `--limit` cuts a finite set short (every RRULE with COUNT or UNTIL, or a `--between` window, or `--rev`); an unbounded set cut at the limit gets no notice.',
    ],
    2: [
        "End state (unreleased, version to be chosen by the maintainer): The bundled tzdb is the Cargo feature `bundled-tzdb` (jiff's `tzdb-bundle-always` plus the optional `jiff-tzdb` dependency for `tzdb_version()`). It is in the default features and `std` implies it, so every std build keeps this decision unchanged; only a no_std build with `default-features = false` can leave it out (about 200 KB smaller). Without it `TimeZoneDatabase::bundled()` is empty, an IANA TZID resolves only through a database passed with `Options::with_tzdb` and is otherwise an unknown TZID, `tzdb_version()` does not exist, and UTC, floating and VTIMEZONE zones work unchanged. The host's zoneinfo is still never read.",
        "End state (unreleased, version to be chosen by the maintainer): jiff stays the zone engine; the optional `chrono` and `time` features only convert at the edge, mirroring the jiff conversions: `civil::Date` and `civil::DateTime` to and from `NaiveDate` / `NaiveDateTime` and `time::Date` / `PrimitiveDateTime` (into Occur infallible with sub-seconds dropped; out of Occur `TryFrom`, failing for a year the other crate cannot hold), `Stamp` from `DateTime<Utc>` / `OffsetDateTime` (a UTC value) and from the naive types (floating, DATE), `TryFrom<&Stamp>` to `DateTime<Utc>` / `OffsetDateTime` (the instant; a zoned value resolved per §3.3.5), and `TryFrom<&Occurrence>` to `DateTime<FixedOffset>` / `OffsetDateTime` with its offset and to the naive local types. Neither crate has IANA zones without another dependency, so no conversion produces a named zone. Both are used with default features off and build for no_std.",
    ],
    40: [
        "End state (unreleased, version to be chosen by the maintainer): occur-icu is `#![no_std]` and needs only `alloc` (`alloc::sync::Arc`, `core::ops::RangeInclusive`); it depends on occur with default features off and the `alloc` feature, and its opt-in `std` feature only turns on `occur/std` (it has no std-only code). ICU4X's `compiled_data` is no_std already. CI builds `occur` (with and without `bundled-tzdb`) and `occur-icu` for thumbv7em-none-eabihf. Fuzzing, the CLI and the bindings still use std.",
    ],
    39: [
        "End state (unreleased, version to be chosen by the maintainer): The optional `serde` feature adds `Serialize` and `Deserialize` for `Rule`, `Freq`, `Weekday`, `ByDay`, `MonthId`, `civil::Date`, `civil::DateTime` and `value::Stamp`, each as one string in the form Occur already prints and parses (a `Rule` is its canonical RRULE value, a `Stamp` its DTSTART value with parameters, such as `TZID=America/New_York:19970902T090000`). This is not the jCal form, which stays in `codec::jcal`. Deserializing runs the parser's checks. A zoned `Stamp` serializes only when its zone is the bundled IANA zone of that name, since deserializing looks the TZID up in the bundled tzdb; a VTIMEZONE zone, a zone from `Options::with_tzdb`, and a year outside 0000..=9999 are refused. Hand-written impls, so serde_derive is not a dependency.",
    ],
}
# Amendment A-PD (progressive disclosure, 2026-12-03). ADRs stay frozen at
# 0063; the change is recorded as amendments.
_APD = "End state (unreleased, version to be chosen by the maintainer): Amendment A-PD (progressive disclosure)"
APD_AMENDMENTS = {
    36: [
        "%s: the access API is presented in three layers. Layer 1 at the crate root is `occur::parse(rule, dtstart)` (a lazy iterator) and `occur::next(rule, dtstart, n)` (the first n), with DTSTART required through the sealed `occur::IntoDtstart` trait (`&str`, `String`, `Stamp`, `civil::Date`, `civil::DateTime`); both are `RecurrenceSet::from_parts` with default options, so they run the same checks and give the same instances. Layer 2 is the named modules `sets`, `query`, `builder`, `options`, `diagnostics`, `tz` and `civil`; Layer 3 is `occur::spec`. The 0.1 root re-exports and the public modules `value`, `rule`, `range`, `calendar`, `codec` and `vtimezone` are removed so each public item has one path; docs/API_LAYERS.md lists every item with its layer and its 0.1 path, and `every_public_item_is_in_the_layer_table` (tests/repo_policy.rs) checks it by a source scan, because rustdoc JSON is nightly-only. The complexity claims are unchanged." % _APD,
    ],
    44: [
        "%s: the book is ordered Common tasks (docs/common-tasks.md), Guide (docs/guide.md), then a Reference section (docs/reference/README.md) holding the API layer table, the conformance report, how this is tested, DESIGN.md, incompatibilities, benchmarks, the benchmark report, SECURITY.md and the third-party licenses; the ADRs follow. The README is a front door of at most 15 lines before its first link (one sentence, the install line, one Layer 1 example), checked by `readme_front_door_is_short` (tests/repo_policy.rs). Content moved out of the README by depth, none deleted: the access examples, the CLI and `.ics` recipes to Common tasks; DST, folds, RSCALE and the limits to the Guide; the rust-rrule comparison to docs/reference/benchmarks.md, its numbers unchanged, with TODO lines for the Mac strict-compare table and the x86 sentence. The Rust blocks of the README, Common tasks and the Guide run as doc-tests (src/lib.rs)." % _APD,
    ],
    47: [
        "%s: the CLI's common form is `occur next \"<RRULE>\" --start <DTSTART> [--count N]`, the same instances and output as `--dtstart`, `--rrule` and `--limit N`, with a default count of 10 and no note when the count cuts a finite set short. The start is required. `--help` shows only the common options; the full list moved to `--help-all`. Every earlier invocation keeps working. Error messages on standard error are the library's one-line `Display` (ADR-0029, amended)." % _APD,
    ],
    29: [
        "%s: an `Error` prints one plain line: `Display` drops the parenthesised RFC, section and ADR references from the message. `Error::details()` returns the kind, the full technical message, the property, the 1-based rule part position (every error raised while reading one RRULE part records it) and the RFC section (the one the message names, else RFC 5545 §3.3.10 for every RRULE error). The variants hold an `occur::diagnostics::Message`, which dereferences to the full text, instead of a `String`. The empty-part error now reads `invalid RRULE: empty part (two semicolons in a row?)`, or says that the rule starts or ends with a semicolon. Which inputs are rejected is unchanged." % _APD,
    ],
    50: [
        "%s: the generated blocks moved with their sections: `dst-gap`, `fold` and `rscale` to docs/guide.md and `quick-cli` to docs/common-tasks.md; the README gains `next-cli` (`occur next`). scripts/gen_readme_examples.py fills all four files and `--check` covers all four. The `ai-disclosure` block and its one constant are unchanged." % _APD,
    ],
    53: [
        "%s: the function is `occur::tz::tzdb_version()`; the 0.1 paths `occur::tzdb_version` and `occur::range::tzdb_version` are gone (docs/API_LAYERS.md)." % _APD,
    ],
}
for _a in ADRS:
    _a["amendments"] = AMENDMENTS.get(_a["num"], []) + APD_AMENDMENTS.get(_a["num"], [])

# Build step 3 of the end state (2026-12-03). ADRs stay frozen at 0063.
_S3 = "End state (unreleased, version to be chosen by the maintainer): Build step 3"
_BENCH = "End state (unreleased, version to be chosen by the maintainer): owner decision of 2026-12-03 06:01 IST"
STEP3_AMENDMENTS = {
    27: [
        "%s: a day-based period is no longer built, sorted and indexed as a whole. Its candidate days are sorted and unique and so are BYHOUR, BYMINUTE and BYSECOND (`Rule::check`), so the day x time product is already in ascending order without duplicates: candidate `i` is day `i / T` and time `i %% T` (`T` times per day, `kernels::product_split`), and BYSETPOS value `p` selects rank `p - 1` or `n + p` (`kernels::set_pos_index`) before any date-time is built. The result is the same set as before, checked period by period against the old construction (`day_candidates_equal_the_materialized_reference`, src/cursor.rs), by the independent oracle and by Kani (`arithmetic_set_pos_is_exact`). Sub-daily periods, at most one BYMINUTE x BYSECOND product, still list their candidates." % _S3,
    ],
    36: [
        "%s: a third uniform shape, U3: FREQ=DAILY with an ordinal-free BYDAY and no other BYxxx part or time list beyond DTSTART's, under the zone conditions of plain DAILY (Shift, no skipped calendar day). DTSTART is instance 0; period k hits when day d0 + k x INTERVAL has a listed weekday, which repeats every 7 periods (every period when INTERVAL is a multiple of 7), so `nth` and the count of instances before a period (for the COUNT-aware start of `between`) are cycle arithmetic (`kernels::daily_byday_day`, `daily_byday_hits_through`). A rule whose periods never hit keeps forward iteration, which reports its end. The WEEKLY closed form's first week is a bitmask instead of a `Vec`. The forward and reverse cursors visit a period of more than 512 candidates 512 at a time, with a key floor (forward) or ceiling (reverse) taken at the next candidate not yet visited, and skip by binary search the candidates whose key cannot reach DTSTART's and, for `between` without COUNT and the reverse cursor, those outside the window. The 400-year super-cycle tier, the further closed forms (constant-count MONTHLY, fixed YEARLY, EXDATE/RDATE rank adjustment) and the explicit tier-3 walk are not built yet." % _S3,
    ],
    34: [
        "%s: two more harnesses with exact equalities: `arithmetic_set_pos_is_exact` (the mixed-radix decomposition of a candidate index recomposes to the index, stays in range and is strictly increasing, and the BYSETPOS index selects the p-th candidate from the start or the end, or nothing exactly when |p| exceeds the count; bounded by the largest lists a rule can have) and `daily_byday_closed_form_is_exact` (instance j is a whole number of periods after DTSTART on a listed weekday, with exactly j instances before it). Their bodies run as unit tests." % _S3,
    ],
    42: [
        "%s: the `cartesian_dos` replay of the full YEARLY product with BYSETPOS runs again (it is no longer `#[ignore]`d) and passes; seeds for the full product without BYSETPOS, with COUNT, and a MONTHLY full product were added." % _S3,
    ],
    63: [
        "%s: a step is one period visited, or one step per candidate when a cursor period materializes more than one, so a period of millions of candidates cannot outrun the budget (SECURITY.md). Rules with at most one candidate per period cost what they did. The timings quoted in this ADR were measured on the Linux aarch64 VM that the maintainer retired on 2026-12-03; they are a record of the bugs and the decision, not performance claims." % _S3,
    ],
    19: [
        "%s: no timing is published until the maintainer's Mac strict run exists. The Linux aarch64 VM run (ARM Neoverse-V2) is dropped from the docs and its raw output deleted; docs/BENCHMARKS.md and the Reference benchmark page say \"pending: Mac strict run\" and how the numbers will be produced; no table carries an Apple Silicon label and no x86 sentence is published until then. The harnesses are unchanged." % _BENCH,
    ],
    43: [
        "%s: docs/CONFORMANCE.md no longer embeds the retired benchmark run (`scripts/conformance.sh` dropped `bench-rrule` from its list of recorded files, and docs/verification/bench-rrule.txt is deleted). docs/BENCHMARKS.md holds a pending notice until `scripts/bench_report.sh` is run on the Mac." % _BENCH,
    ],
    55: [
        "%s: the 0.07 s figure above was measured on the Linux aarch64 VM the maintainer retired; it records the fix, it is not a performance claim. The test bound is the count of calendar operations." % _BENCH,
    ],
    44: [
        "%s: the Reference benchmark page carries no numbers and no TODO table; it says \"pending: Mac strict run\" and how the numbers will be produced." % _BENCH,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP3_AMENDMENTS.get(_a["num"], [])

_S3B = "End state (unreleased, version to be chosen by the maintainer): Build step 3b"
STEP3B_AMENDMENTS = {
    10: [
        "%s: the sub-daily emptiness analysis is charged to the call's step budget, one step per time of day and per day it examines, and stops when the budget is spent (the metered call then returns `StepBudgetExceeded`). It now visits only the reachable times of day (those congruent to DTSTART's unit modulo the gcd it computes), which it used to visit and discard; the verdicts are unchanged (`empty_verdicts_match_the_oracle`, tests/slow_rules.rs)." % _S3B,
    ],
    35: [
        "%s: `VTimeZone::onsets` and `VTimeZone::compile` walk the observance rules under one step budget for the whole VTIMEZONE: `Options::step_budget` when the block is read by `RecurrenceSet::parse_with`, the default budget otherwise. A VTIMEZONE that needs more returns `StepBudgetExceeded` instead of compiling (tests/analysis_budget.rs)." % _S3B,
    ],
    36: [
        "%s: a fourth uniform shape, U4: FREQ=MONTHLY whose BYMONTHDAY values (or DTSTART's day) all lie in 1..=28, with no other BYxxx part or time list beyond DTSTART's, under the zone conditions of plain DAILY. Every month has those days, so the first period yields DTSTART and the listed days after its day, and every later period exactly |BYMONTHDAY| instances in day order; `nth` and the count of instances before a period are that arithmetic. Added `between_limited`, `between_keys_limited` and `between_instances_limited`, which return the first `limit` instances of the matching `between` call and stop the walk there." % _S3B,
    ],
    47: [
        "%s: `--between` collects at most `--limit` + 1 instances (default 20) instead of the whole window; `--limit 0` still collects it all." % _S3B,
    ],
    63: [
        "%s: the two analyses that ran outside the step budget, the sub-daily emptiness analysis and the VTIMEZONE onset walk, are metered (see ADR-0010 and ADR-0035). `occur::options::DEFAULT_COLLECTION_LIMIT` (100,000) is the documented default list size for the language bindings when the caller gives no limit; the library's own calls do not apply it." % _S3B,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP3B_AMENDMENTS.get(_a["num"], [])

_S3C = "End state (unreleased, version to be chosen by the maintainer): Build step 3c"
STEP3C_AMENDMENTS = {
    11: [
        "%s: a set with one RRULE and no RDATE, EXDATE or override is iterated by its cursor directly, with no merge; the merge path is unchanged for every other set. Both are compared with the independent oracle and with each other by the cursor parity checks." % _S3C,
    ],
    36: [
        "%s: four Tier 1 period forms for FREQ=MONTHLY (BYDAY and/or BYMONTHDAY, with or without BYSETPOS) and FREQ=YEARLY (without BYYEARDAY, BYWEEKNO and BYSETPOS, or with BYYEARDAY), taken when every period holds the same number of candidates. That is proved by running the engine's own period builder on one month of each of the 28 month shapes or one year of each of the 14 year shapes (a period's candidates depend only on its shape when there is no BYMONTH for MONTHLY and no BYWEEKNO); `nth` then builds only the period that holds the answer and checks its size. A rank adjustment answers `nth` for one such RRULE plus at most 64 RDATE, EXDATE and THISINSTANCE values by binary search over the rule's closed form, and walks when an added value equals a member. Tier 2: one Gregorian RRULE of DAILY or coarser without a closed form or UNTIL counts one 400-year cycle of periods (the calendar and weekdays repeat every 146,097 days, so `L` periods spanning whole cycles repeat shifted by `D` days) and jumps whole cycles, charged to the step budget like the walk and never visiting more than two cycles of periods. Tier 3 is the step-budgeted walk. The new forms answer an index at or past COUNT with the end reason, as U1 to U4 do. Raw access for bindings: `iter_parts`, `iter_keys`, `between_parts` and `between_keys_fast` return `occur::spec::raw` values (key, local time, offset). Verified by tests/closed_forms_corpus.rs (brute force on the vendored shipmonk corpus and the RFC examples) and the independent oracle." % _S3C,
    ],
    37: [
        "%s: `between` with a THISANDFUTURE override starts the base walk at the window's start minus the largest shift plus 52 hours (more than any two UTC offsets differ) instead of at DTSTART. A base instance before that cannot start inside the window after its shift; which shift governs an instance, and the THISINSTANCE overrides, depend only on keys and the override list; with COUNT the rule starts later only when the instances before are known in closed form (ADR-0063, B6)." % _S3C,
    ],
    40: [
        "%s: steady-state iteration allocates nothing: plans are built once per set, the forward cursor keeps found instances in a fixed ring (a map only near a DST transition where more than 64 wait), day periods are bitmasks and the BYSETPOS buffer is reserved once per cursor. tests/alloc_free.rs asserts it with a counting global allocator." % _S3C,
    ],
    63: [
        "%s: a metered call takes its step counter from a cell the set keeps instead of allocating one (a fresh one only when another call holds it). The Tier 2 cycle count of `nth` charges each period it builds as the walk does (one step, or one per candidate; the period holding the answer only up to the answer), so it never charges more than the walk to the same instance; when a whole cycle holds no candidate it returns to the walk, which pays its own proof of exhaustion again. `between` with a THISANDFUTURE override walks from the window's start minus the largest shift plus 52 hours, metered as before." % _S3C,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP3C_AMENDMENTS.get(_a["num"], [])

# End state, build step 4: compatibility policies and RFC 8984. Frozen at
# 0063; the policies are recorded as amendments. ADR-0023 is unchanged
# (a WeekPolicy would touch its open owner decision and is not implemented).
_S4 = "End state (unreleased, version to be chosen by the maintainer): Build step 4"
STEP4_AMENDMENTS = {
    5: [
        "%s: the gap policy is a field of `Compat` (`Compat::with_gap`); `Options::with_gap` sets that field only, so it composes with `Options::with_compat` in either order. Every preset keeps `GapPolicy::Shift`. Emitting the instant of a nonexistent hourly time twice, as python-dateutil and rust-rrule do (`GapEmission::DuplicatePreGap` in the end-state specification), is not implemented: two instances with one key would break the one-member-per-key invariant that `nth`, `between`, `contains`, EXDATE and overrides rely on (docs/compat.md)." % _S4,
    ],
    9: [
        "%s: opt-in `DtstartPolicy::OnlyIfMatching` (presets `libical`, `dateutil`, `rust_rrule`, `rrule_js`): DTSTART is an instance only when the rule produces it, and COUNT counts only produced instances. A set with no RRULE keeps DTSTART (§3.8.5.3: the set is DTSTART and the RDATEs). An EXRULE under `ExrulePolicy::Exclude` always works this way (RFC 8984 §4.3.4). Under this policy `nth`, `contains` and `between` take the step-budgeted walk, not the closed forms (ADR-0036). `Always` stays the default." % _S4,
    ],
    12: [
        "%s: opt-in `UntilPolicy::LocalInStartZone` (preset `rfc8984`; RFC 8984 §4.3.3 `until` is a LocalDateTime in the event's time zone): a floating UNTIL with a TZID DTSTART is that local time in DTSTART's zone, resolved in a gap to the later instant as DTSTART is; with a UTC DTSTART it is UTC; with a DATE DTSTART it bounds each date's midnight. Opt-in `UntilPolicy::Lenient` (presets `libical`, `dateutil`, `rust_rrule`, `rrule_js`) also accepts a UTC UNTIL with a floating DTSTART (compared as local time), a DATE UNTIL with a DATE-TIME DTSTART (midnight at the start of that day, in DTSTART's zone when it has one) and a UTC UNTIL with a DATE DTSTART. `Strict` stays the default." % _S4,
    ],
    24: [
        "%s: opt-in `spec::InferencePolicy::Rfc8984` (presets `libical`, `shipmonk`, `rfc8984`) applies RFC 8984 §4.3.3.1 rule 3 for FREQ=YEARLY without BYYEARDAY: DTSTART's month for BYMONTHDAY (or no BYDAY) without BYMONTH or BYWEEKNO, and DTSTART's weekday for BYWEEKNO without BYDAY or BYMONTHDAY. Time parts and the WEEKLY and MONTHLY parts are as above. `Rfc5545` stays the default." % _S4,
    ],
    25: [
        "%s: opt-in `LeapSecondPolicy::NoSecond60` (presets `shipmonk`, `rfc8984`): BYSECOND=60 matches no second, as shipmonk's JSCalendar reference expander finds none; a rule whose only BYSECOND is 60 then has no instance but DTSTART. The parsed rule keeps and prints 60. Second 60 in DTSTART, RDATE, EXDATE and UNTIL values is read as 59 under every policy. `ReadAs59` stays the default." % _S4,
    ],
    29: [
        "%s: three opt-in relaxations, each a `Compat` field: `EmptyPartsPolicy::Ignore` skips empty rule parts (an empty value is still an error; preset `libical`, for the trailing `;` of shipmonk case libical-043); `ExrulePolicy::Exclude` parses EXRULE and subtracts its instances (presets `libical`, `dateutil`, `rust_rrule`, `rrule_js`, `rfc8984`); `rscale_skip_without_rscale` reads SKIP without RSCALE as `RSCALE=GREGORIAN` (RFC 8984: rscale defaults to gregorian; presets `shipmonk`, `rfc8984`). `Rule::parse_with` parses a rule under the options' policies. The MUST NOT rule-part combinations stay errors under every preset: a lenient `MustNotPolicy` needs a meaning for every N/A cell of the expand/limit table and is not implemented (docs/compat.md)." % _S4,
    ],
    36: [
        "%s: the closed forms and counted seeks of `nth`, `contains` and `between` are derived for `DtstartPolicy::Always`; under `OnlyIfMatching`, and for a set with an EXRULE, these calls take the step-budgeted walk. The other policies change the rule's plan, which the closed forms read as before. The `compat` fuzz target and its replay compare `nth` and `between` with iteration under every preset and single policy." % _S4,
    ],
    38: [
        "%s: the RRULE policy is a field of `Compat`; `Options::with_multiple_rrules` sets that field only. Presets `libical`, `dateutil`, `rust_rrule`, `rrule_js` and `rfc8984` (RFC 8984 `recurrenceRules` is an array) take `MultipleRrules::Union`; `Reject` stays the default." % _S4,
    ],
    39: [
        "%s: `occur::spec::codec::jscal` (Layer 3) converts one RFC 8984 §4.3.3 RecurrenceRule object to and from an RRULE value, checked by the strict parser both ways; it reads no JSCalendar Event, Task or Group. `until` is a LocalDateTime, so `to_jscal` rejects a UTC UNTIL and writes a DATE UNTIL as midnight; a `skip` without `rscale` becomes `RSCALE=GREGORIAN`; members whose name contains ':' are ignored, other unknown members are errors. CLI: `--to-jscal` and `--from-jscal`." % _S4,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP4_AMENDMENTS.get(_a["num"], [])

# End state, build step 5a: owner decisions of 2026-12-03 19:49 IST. Frozen
# at 0063; the decisions are recorded as amendments.
_S5 = "End state (unreleased, version to be chosen by the maintainer): owner decision of 2026-12-03 19:49 IST"
STEP5_AMENDMENTS = {
    23: [
        "%s: decided. The reading recorded in build step 2 is kept and is no longer open: the YEARLY period is the calendar year, and the late-December days of the next year's ISO week 1 belong to the December year's period (RFC 5545 §3.3.10 speaks of \"weeks of the year\"; python-dateutil reads it the same way). This is the default under every preset except `libical`, which counts INTERVAL in week-numbering years as an opt-in (see the next amendment)." % _S5,
        "%s: opt-in `WeekPolicy::WeekNumberingYear` (preset `libical`; `Compat::with_week`): for FREQ=YEARLY with BYWEEKNO the period is the whole week-numbering year (from week 1's WKST day to the day before the next year's week 1), counted with INTERVAL from the week-numbering year holding DTSTART, as libical and Ical.Net do; BYSETPOS selects within it, and BYMONTH, BYMONTHDAY and BYYEARDAY limit each day by its own calendar date. It passes the six shipmonk corpus cases that need it (ical.net-002, -003, -005, libical-149, -150, -152) and fails libical-140 and -141 (libical issue 1223), where libical starts from DTSTART's calendar year instead. Checked by tests/week_policy.rs against a brute force, the crate's oracle strategy and every access path. `CalendarYear` stays the default." % _S5,
    ],
    39: [
        "%s: `to_jscal` writes a UTC UNTIL as the local time of that instant in DTSTART's zone when it is given the DTSTART line (or through `to_jscal_json_for`), since RFC 8984 §4.3.3 reads `until` in the event's timeZone; a UTC DTSTART keeps the digits (`Etc/UTC`). A UTC UNTIL is rejected only when there is no time zone: a floating or DATE DTSTART, or no DTSTART. An UNTIL in the second pass of a repeated hour has the local time both passes share and reads back as the first pass (RFC 5545 §3.3.5)." % _S5,
    ],
    36: [
        "%s: for a YEARLY rule with BYWEEKNO under `WeekPolicy::WeekNumberingYear`, `nth`, `contains` and `between` take the step-budgeted walk: the period forms and the 400-year cycle are derived for calendar-year periods." % _S5,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP5_AMENDMENTS.get(_a["num"], [])

_S6 = "End state (unreleased, version to be chosen by the maintainer): Build step 5"
STEP6_AMENDMENTS = {
    34: [
        "%s: the return-to-start and minimality property that did not finish within 18 minutes is now proved: `time_of_day_cycle_is_minimal` (unwind 8, unchanged) verified in 119.45 s with Kani 0.68.0 and CBMC 6.11.0 on an aarch64 Linux build host, each harness run alone under a 900 s limit. The exhaustive unit test `time_of_day_cycle_is_minimal_for_every_residue` stays as a second check. In the same run 6 of the 11 harnesses verified and 5 (`civil_day_round_trip_and_cycle`, `civil_seconds_round_trip`, `weekly_closed_form_is_exact`, `daily_byday_closed_form_is_exact`, `arithmetic_set_pos_is_exact`) reached no verdict within 900 s: no counterexample, and not verified. Their unwind values were not changed. `scripts/kani_run.sh` requires every harness to verify, so it fails on this tree until they finish; the gate is kept as it is. The record is `docs/verification/kani-run.txt`." % _S6,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP6_AMENDMENTS.get(_a["num"], [])

# ---- STEP6: Python bindings (end state, build step 6) ----
_S6PY = "End state (unreleased, version to be chosen by the maintainer): Build step 6"
STEP6_PY_AMENDMENTS = {
    41: [
        "%s: the bindings call one shared internal crate, `crates/occur-bindings-core` (`publish = false`, `#![forbid(unsafe_code)]`), which owns the binding options, errors, overrides, the inclusive `after` / `before` / `between`, `nth_or_end`, `iter_rev`, `to_text` and the jCal and xCal codecs, so these mean the same in every host language. Python does not go through `occur-ffi` (nor will the JavaScript package, a later step). `occur-py` is a mixed package (`occur._occur` plus `python/occur/`, typed stubs and `py.typed`) built with maturin for CPython 3.9 and later as one abi3 wheel (`abi3-py39`); a free-threaded CPython 3.13t build is version-specific, since 3.13t has no stable ABI, and the module declares `gil_used = false`. Expansion runs with the GIL released. Its first documented call is `occur.parse(rule, dtstart)` with DTSTART required and options as keyword arguments (A-PD 4); `occur.dateutil` holds drop-in `rrule`, `rruleset` and `rrulestr` read with the `dateutil` preset. `between` raises `LimitExceeded` past the collection limit (default `DEFAULT_COLLECTION_LIMIT`). `extension-module` is a maturin feature in pyproject.toml only, so the crate also builds and links under `cargo test --workspace`. Experimental and unpublished: nothing is registered on PyPI. Tests: `crates/occur-py/tests/` (pytest, including a comparison with python-dateutil on the conformance/v1 cases) and mypy and pyright on the stubs, run by `scripts/py_test.sh`; `crates/occur-bindings-core/src/tests.rs`." % _S6PY,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP6_PY_AMENDMENTS.get(_a["num"], [])

# ---- KANI: ADR-0034 amendment (Kani rework, 2026-12-03) ----
_SK = "End state (unreleased, version to be chosen by the maintainer): Kani rework"
KANI_AMENDMENTS = {
    34: [
        "%s: the five harnesses that reached no verdict within 900 s were reworked without raising the limit and without removing assertions. "
        "`civil_day_round_trip_and_cycle` is split into 13 harnesses `civil_day_round_trip_and_cycle_part01` to `_part13` (Kissat solver) over the day ranges `kernels::CIVIL_CHUNKS`, at most four 400-year eras each, which tile the original domain DAY_LO..=DAY_HI exactly (unit test `civil_chunks_tile_the_range`); all 13 verified. "
        "`civil_seconds_round_trip` is proven for s >= 0 only, compositionally: the seconds code reaches the calendar only through `days_from_civil(civil_from_days(z))`, so `civil_seconds_round_trip_non_negative_weakened` replaces that pair by stubs (`-Z stubbing`) that act as the identity on day numbers and assert that z lies in DAY_LO..=DAY_HI, the domain where the civil day harnesses prove the real pair is the identity; it verified (Kissat). The s < 0 half (DAY_LO x 86400 <= s < 0) reached no verdict within 900 s with Kissat or CaDiCaL, so the full property is not proven. "
        "The `set_pos_index` assertions of `arithmetic_set_pos_is_exact` are proven over their full domain (`arithmetic_set_pos_is_exact_set_pos_index_part`, every n up to 390 x 24 x 60 x 61, a superset of the original products). "
        "So 7 of the 11 original properties are proven over their full domains (the 6 unchanged harnesses and `civil_day_round_trip_and_cycle`). Four could not be bounded over their full domains and have no full-domain harness: `civil_seconds_round_trip` (the s < 0 half), the `product_split` assertions of `arithmetic_set_pos_is_exact` (nh <= 24, nm <= 60, ns <= 61, nd <= 390), `weekly_closed_form_is_exact` (interval up to u32::MAX, m < 2^40) and `daily_byday_closed_form_is_exact` (interval up to u32::MAX, j < 2^32). The last three are nonlinear 64-bit identities (products and divisions of symbolic 64-bit values); every domain tried for them that keeps the original ranges ran out the limit. "
        "Weakened harnesses, which check the same assertions on a smaller domain stated in their doc comments and are not proofs of the original properties, run in the gate instead: `civil_seconds_round_trip_non_negative_weakened` (0 <= s <= DAY_HI x 86400), `arithmetic_set_pos_product_split_small_radices_weakened` (nh, nm, ns in 1..=3 symbolic, nd <= 390), `arithmetic_set_pos_product_split_max_radices_weakened` (nh = 24, nm = 60, ns = 61 fixed, nd <= 390), `weekly_closed_form_is_exact_small_weakened` (interval <= 16, m < 256, every mask) and `weekly_closed_form_is_exact_fixed_rule_weakened` (interval = 1, mask = 0b1010101, m < 2^40). No weakened daily harness verified: interval <= 16 with j < 256, and interval = 1 with a fixed mask and j < 2^32, both reached no verdict within 900 s. "
        "The unit tests `*_sampled` still check all three over sampled inputs. "
        "The Kani counterexamples found three real defects, fixed with regression test `closed_form_checks_near_i64_max`: an overflow in `check_weekly_closed_form` (test and proof code only), an overflow of `z + 3` in `weekday_index_of_day` near i64::MAX, and `daily_byday_day` returning None for a representable day when d0 < 0. None changes a result inside the supported civil range. The same None pattern remains in `weekly_day_after_first_week`, which no assertion covers. "
        "`scripts/kani_run.sh` lists every harness, runs each alone under a 900 s limit (adding `-Z stubbing` for the stubbed pair) and passes only when every listed harness verifies. The recorded run (each harness alone, assembled from individual runs on an aarch64 Linux host with Kani 0.68.0 and CBMC 6.11.0) verified all 25 listed harnesses; that count covers the 7 full-domain properties and the weakened harnesses, not the 4 unbounded properties. The record is `docs/verification/kani-run.txt`." % _SK,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + KANI_AMENDMENTS.get(_a["num"], [])

# Corrections that the Kani rework makes necessary. The decision and
# consequence texts above stay as written (ADRs are frozen); these amend them.
KANI_CORRECTIONS = {
    34: [
        "%s: Corrected. The consequences say that `scripts/kani_run.sh` fails when `cargo kani` fails or when fewer harnesses verify than `src/kernels.rs` defines. The script now runs each harness it lists alone under a time limit (`KANI_HARNESS_TIMEOUT`, default 900 s), fails when a harness under `src/` is not listed or a listed one does not exist, and fails unless every listed harness verifies. The listed harnesses are the full-domain harnesses and the weakened ones, so a passing run does not mean that all 11 original properties are proven: 4 are not (see the Kani rework amendment above)." % _SK,
    ],
    48: [
        "%s: Corrected. The decision says that `src/kernels.rs`, which holds every harness, has not changed since `docs/verification/kani-run.txt` was recorded. The Kani rework changed `src/kernels.rs` and replaced that record. The new record is assembled from individual per-harness runs, not from one run of `scripts/kani_run.sh` on the final file, and its header says so; some of those runs were made on earlier revisions of `src/kernels.rs` (the civil day parts 01 to 11, before other harnesses changed) or under an earlier harness name with the same body. `docs/verification/kani-run.txt` therefore records the harness verdicts, not a run of the final file in one invocation." % _SK,
    ],
    27: [
        "%s: Corrected. The build step 3 amendment above says the arithmetic BYSETPOS result is checked by Kani (`arithmetic_set_pos_is_exact`). Kani proves only the `set_pos_index` assertions of that property over their full domain (`arithmetic_set_pos_is_exact_set_pos_index_part`). Its `product_split` assertions are not proven over their full domain; they are checked by two weakened harnesses on smaller domains (`arithmetic_set_pos_product_split_small_radices_weakened`, `arithmetic_set_pos_product_split_max_radices_weakened`), by the sampled unit test `arithmetic_set_pos_is_exact_sampled` and by the comparison with the old construction and the independent oracle." % _SK,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + KANI_CORRECTIONS.get(_a["num"], [])

# ---- STEP7: JavaScript package (end state, build step 7) ----
_S7JS = "End state (unreleased, version to be chosen by the maintainer): Build step 7"
STEP7_JS_AMENDMENTS = {
    41: [
        "%s: `occur-wasm` calls `crates/occur-bindings-core`, as the Python package does, and no longer `occur` or `occur-icu` directly; it does not go through `occur-ffi`. Its Rust half is a raw wasm-bindgen layer: values cross as one tab-separated record each (kind, key, the shared RFC 3339 / RFC 9557 text, offset, zone, civil fields), errors as a thrown `RawError` (kind, one line, details), and keys and indexes as JavaScript numbers that the Rust side refuses when they are `NaN`, infinite, fractional or past 2^53 - 1. The JavaScript API is a hand-written ESM facade (`js/occur.mjs`, `js/rrule.mjs`) typed by `js/index.d.ts`: Layer 1 `parse(rule, dtstart)` with DTSTART required and options as one object (A-PD 4), `RecurrenceSet`, `Occurrence` (with `toDate()` and Temporal conversion), `OccurError`, and an rrule.js-style drop-in (`RRule`, `RRuleSet`, `rrulestr`) read with the `rrule-js` preset. `between`, `toArray` and the drop-in's `all()` stop at the collection limit (default `DEFAULT_COLLECTION_LIMIT`) and throw `limit-exceeded`. One `package.json` maps `node` to the `--target nodejs` module and `browser`, `worker` and `default` to the `--target web` module (`await init()`); the napi-rs native binaries, the slim `./gregorian` entry and `wasm-opt` are not built, so Node uses the WebAssembly module. The npm name is the single `name` setting in `package.json` (`@occur/rrule`, fallback `occur-rrule`, undecided); the package is `private` and experimental, and nothing is published or registered. Tests: `crates/occur-wasm/tests/*.test.mjs` (`node:test`), `tsc --strict` on `tests/typecheck_sample.ts`, conformance/v1 through `tools/diff/adapters/occur_wasm_adapter.mjs`, and `tools/diff/run.py --occur-wasm` against rrule.js 2.8.1, all run by `scripts/wasm_test.sh`; unit tests in `crates/occur-wasm/src/lib.rs`." % _S7JS,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP7_JS_AMENDMENTS.get(_a["num"], [])

# ---- STEP8: C ABI (end state, build step 8) ----
_S8C = "End state (unreleased, version to be chosen by the maintainer): Build step 8"
STEP8_C_AMENDMENTS = {
    41: [
        "%s: `occur-ffi` calls `crates/occur-bindings-core`, as the Python and JavaScript packages do, and no longer `occur` or `occur-icu` directly; no engine logic is in the C layer. The C ABI is version 4 (see the ADR-0057 amendment). Its header `include/occur.h` is generated from `src/lib.rs` by cbindgen 0.29.2 (`crates/occur-ffi/cbindgen.toml`, `scripts/gen_c_header.sh`, `--check` in CI). `scripts/c_install.sh` installs a pkg-config file and a CMake package (Unix layout). The ABI stays experimental and unpublished." % _S8C,
    ],
    57: [
        "%s: ABI version 4 replaces this version (breaking; nothing was published). Kept: the status codes, the `OCCUR_END_*` reasons (now with `OCCUR_END_BEYOND_COUNT`, which the hand-written header lacked), poisoned iterators, `occur_tzdb_version`. Changed: `occur_set_parse(text, opts, &set)` returns a status and takes an options handle instead of `gap_skip` and an error buffer; `occur_set_between` stops at the collection limit (`OCCUR_ERR_LIMIT`). Added: Layer 1 `occur_parse(rule, dtstart, opts, &set)` with DTSTART required; the opaque `OccurOptions` builder; `occur_set_add_override`, `occur_set_iter_rev`, `occur_set_between_instances`, `occur_set_after`, `occur_set_before`, `occur_set_dtstart`, `occur_parse_key`, `occur_rule_to_text`, `occur_set_to_ics`, `occur_string_free`; the codes `OCCUR_OK`, `OCCUR_ERR_BUDGET`, `OCCUR_ERR_LIMIT`, `OCCUR_ERR_USAGE`; and a per-thread last error (`occur_last_error_code`, `_kind`, `_message` as one line, `_detail`, `_property`, `_position`, `_rfc`, `_clear`). Panics are still caught at every entry point. Thread safety is documented in the header: a set may be read from several threads at once, writes and frees need exclusive access, an iterator is used by one thread at a time. Tests: `crates/occur-ffi/tests/abi.rs`, `src/tests.rs`, and the C suite `tests/c/abi_test.c` (static and shared linking, AddressSanitizer + UndefinedBehaviorSanitizer and Valgrind when available) run by `scripts/c_smoke.sh`; conformance/v1 runs through `tests/c/occur_c_cli.c`." % _S8C,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP8_C_AMENDMENTS.get(_a["num"], [])

# ---- STEP9: documentation (end state, build step 9) ----
_S9D = "End state (unreleased, version to be chosen by the maintainer): Build step 9"
STEP9_DOCS_AMENDMENTS = {
    34: [
        "%s: the current Kani status, which every Kani mention in the documentation matches: 7 of 11 properties proven over their full domains; 4 not bounded; 25 of 25 gate harnesses verified, 5 weakened (`docs/verification/kani-run.txt`). The counts in the build step 5 amendment above describe the run before the Kani rework and are superseded. Kani was not run again in build step 9." % _S9D,
    ],
    44: [
        "%s: the book has three parts. Part I, the user guide: Common tasks, the Guide, a Cookbook (`docs/cookbook.md`), ecosystem recipes (`docs/recipes/`: Rust with `ical`, the `.ics` recipe, Python `icalendar`, JavaScript Temporal, C next to libical), Incompatibilities and FAQ, and the package READMEs. Part II, migration guides (`docs/migration/`: the rrule crate, python-dateutil, rrule.js and rrule-temporal, libical, RFC 8984). Part III, the reference (API layers, conformance, testing, design, compatibility presets, the benchmark pages, security, third-party licenses, contributing, changelog), then the ADRs. `tools/build_docs.py` fails when a Markdown file under `docs/` or a crate README is not a page of the book, and turns absolute links to this repository's files into links inside the book when the file is a page. Built and link-checked with mdBook 0.5.4 and lychee 0.24.2 (offline and `--external`)." % _S9D,
    ],
    50: [
        "%s: every code example in the documentation is compiled or run by a test, checked by `tests/repo_policy.rs` (`every_doc_example_is_tested`): Rust blocks are doc-tests (pages included by `src/lib.rs`, the occur-icu README by `crates/occur-icu/src/lib.rs`), Python blocks run in `crates/occur-py/tests/test_docs.py`, JavaScript blocks in `crates/occur-wasm/tests/docs.test.mjs`, and a C block must be a C file that `scripts/c_smoke.sh` builds. Two new generated blocks: `c-libical` (`docs/recipes/c-libical.md`, from `examples/c/libical_migration.c`) and `ics-example` (`docs/ics-recipe.md`, from `examples/ics_expand.rs`). The Python, JavaScript and C name tables of `docs/API_LAYERS.md` are checked against `occur.__all__`, the Node entry's exports and `occur.h`." % _S9D,
    ],
}
for _a in ADRS:
    _a["amendments"] = _a["amendments"] + STEP9_DOCS_AMENDMENTS.get(_a["num"], [])

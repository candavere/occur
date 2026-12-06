<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Security policy

## Reporting a vulnerability

Please use GitHub's private vulnerability reporting for
[candavere/occur](https://github.com/candavere/occur/security/advisories/new).
Do not open a public issue for a security problem: a report there can be read
before a fix is available.

## Supported versions

The latest published 0.x release is supported. Occur is pre-1.0, so a 0.x
minor version may change the API; security fixes are made on the current
release line.

## Threat model

A recurrence library mostly consumes data, not privileges. The risk from
untrusted RRULE or iCalendar input is cost: a rule can ask for a very large
index, a fine frequency, a far-fetched start date, or a calendar whose days
are hard to represent, using CPU and memory in proportion to the work it
asks for. Occur bounds that work:

- `Options::step_budget` caps a query at 2,000,000 steps by default and
  returns the typed `Error::StepBudgetExceeded` when the budget is spent. A
  step is one period visited, or one candidate when a period materializes
  more than one (see below).
- VTIMEZONE onsets are capped, observance rules finer than DAILY are
  rejected, and the observance rules are walked under the step budget.
- The sub-daily emptiness analysis is charged to the step budget too.
- Invalid rules are rejected when they are built, so an expanded rule cannot
  carry a value the parser would refuse.

Results are lazy iterators: each step is bounded, but taking an unbounded
number of steps is not. Callers should bound how many instances they consume
from `iter()`, `iter_rev()` and `expand()`.
`between_limited` and its variants stop collecting at a limit, and the
command line and the bindings use one by default (`--limit 20` in
`occur-cli`, `DEFAULT_COLLECTION_LIMIT` for the bindings).

## Known issues and fixes

### One period with millions of candidates (fixed in 0.2.0)

BYxxx lists multiply inside one period. `FREQ=YEARLY` with every BYMONTH,
BYMONTHDAY, BYHOUR, BYMINUTE and BYSECOND value has 12 x 31 x 24 x 60 x 60 =
32,140,800 candidates in each year. Up to 0.1.x the step budget counted
periods only, so such a period cost one step however much work it was, and
the cursor built, sorted and indexed every candidate of the period before
returning the first one (or before applying BYSETPOS).
`iter().take(4)` on that rule with `BYSETPOS=-1` took over a second on the
build machine before the fix, and a
`between` over a few weeks of a rule with tens of thousands of candidates per
period answered after two steps of a 1,000-step budget. The cost was CPU time
and memory per call, bounded by the size of one period (at most
390 x 24 x 60 x 61 candidates); it was not unbounded and did not affect
correctness.

The end state:

- builds no period's candidates as a whole. A day-based period keeps its
  candidate days and computes candidate `i` from its rank (day `i / T`, time
  `i % T`, with `T` times a day), so `BYSETPOS` picks ranks arithmetically
  before any date-time is built;
- visits a large period lazily, 512 candidates at a time, skipping by binary
  search the candidates before DTSTART or before a query window;
- charges the step budget one step per candidate a period materializes (a
  period still costs at least one step).

Tests: `tests/candidate_budget.rs`
(`a_window_inside_large_periods_costs_its_candidates` fails on the build step 2
tree: the call answered with 57,600 values instead of
`StepBudgetExceeded`) and the `cartesian_dos` fuzz target, whose seed
`fuzz/seeds/cartesian_dos/yearly-full-product-setpos` failed its 500 ms bound
before the fix (replayed on stable by `cartesian_dos_inputs` in
`tests/fuzz_regressions.rs`). The results are unchanged: the independent
oracle (`tests/independent_oracle/`, including
`large_candidate_products_oracle_cursor_access`) and the cursor parity checks
compare them.

Not covered yet: the internal verification strategy (`Strategy::Oracle`,
hidden) still builds whole periods. The two analyses this paragraph used to
list are metered now (next section).

### Work outside the step budget (fixed in 0.2.0)

Two pieces of work ran outside `step_budget` up to build step 3, bounded
only by their own caps:

- The sub-daily emptiness analysis (ADR-0010), run once per cursor of a
  `FREQ=HOURLY`, `MINUTELY` or `SECONDLY` rule with day-level parts. To
  prove a rule such as `FREQ=MINUTELY;INTERVAL=10080;BYDAY=TU` (from a
  Monday) empty, it examines every reachable time of day and all 146,097
  days of the Gregorian cycle, up to 86,400 + 146,097 checks for SECONDLY.
  A call with a budget of 1,000 steps answered after that work.
- `VTimeZone::onsets` (and with it `VTimeZone::compile` and a VTIMEZONE
  block in `RecurrenceSet::parse_with`) walked every observance rule to
  year 9999, stopping only at `MAX_ONSETS` collected onsets. An observance
  rule that visits many periods but yields few onsets, such as
  `FREQ=DAILY;BYMONTH=2;BYMONTHDAY=29` (about 2.9 million periods for about
  2,000 onsets), was walked in full, once per such observance in the block.

The cost was CPU time per call, bounded by those caps and by the input
size; memory stayed bounded and results were correct.

The end state charges both to the step budget. The analysis counts one
step per time of day and per day it examines, in batches of 1,024, and
stops when the budget is spent; the metered call then returns
`Error::StepBudgetExceeded`. A VTIMEZONE's observance rules share one
budget: `Options::step_budget` when it is parsed by
`RecurrenceSet::parse_with`, the default otherwise. Lazy iterators keep
their unlimited meter, so the analysis there is still bounded by its cap
alone.

Tests: `tests/analysis_budget.rs`. Three of its four tests fail on the
build step 3 tree (the calls answered, or compiled the zone, instead of
returning `StepBudgetExceeded`) and pass now; the fourth checks that a
reachable rule still answers under a small budget.

## Panics

A panic on any input, valid or invalid, is a bug. Please report it through
private vulnerability reporting if it could be security-relevant, or as a
regular issue with the input and backtrace otherwise.

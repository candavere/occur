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

- `Options::step_budget` caps a query at 2,000,000 periods by default and
  returns the typed `Error::StepBudgetExceeded` when the budget is spent.
- VTIMEZONE onsets are capped, and observance rules finer than DAILY are
  rejected.
- Invalid rules are rejected when they are built, so an expanded rule cannot
  carry a value the parser would refuse.

Results are lazy iterators: each step is bounded, but taking an unbounded
number of steps is not. Callers should bound how many instances they consume
from `iter()`, `iter_rev()` and `expand()`.

## Panics

A panic on any input, valid or invalid, is a bug. Please report it through
private vulnerability reporting if it could be security-relevant, or as a
regular issue with the input and backtrace otherwise.

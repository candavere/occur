<!-- SPDX-License-Identifier: Apache-2.0 -->
<!-- Copyright (C) 2026 Deep Mehta -->
# Reference

The material for checking Occur's answers rather than getting started.

## Conformance

Two expansion strategies that must agree, RFC example tests, Kani proofs
(7 of 11 properties proven over their full domains; 4 not bounded; 25 of
25 gate harnesses verified, 5 weakened), fuzzing, a libical differential
and calendar cross-checks. The checks, the
latest recorded numbers and the decision records are on one page:
[How this is tested](https://github.com/candavere/occur/blob/main/docs/testing.md).

The latest recorded conformance run is
[CONFORMANCE.md](https://github.com/candavere/occur/blob/main/docs/CONFORMANCE.md).

## RFC notes

Every decision and the RFC text it rests on, quoted from the vendored RFCs
in `spec/`, is in [DESIGN.md](https://github.com/candavere/occur/blob/main/docs/DESIGN.md) and the
[architecture decision records](https://github.com/candavere/occur/blob/main/docs/adr/README.md). Where
Occur's answers differ from libical, python-dateutil and other libraries:
[incompatibilities and FAQ](https://github.com/candavere/occur/blob/main/docs/incompatibilities.md).

## Compatibility modes

Occur is strict by default. These options, in `occur::options` and
`occur::tz` (Layer 2), relax or change one behaviour each. The policies and
the seven presets (`strict`, `libical`, `dateutil`, `rust-rrule`,
`rrule-js`, `shipmonk`, `rfc8984`; `--compat NAME` on the command line) are
described in [compatibility presets](../compat.md).

| Option | Default | Opt-in | Decision |
|---|---|---|---|
| `Options::with_compat` | `Compat::strict()` | a preset (`Compat::libical()`, `dateutil()`, `rust_rrule()`, `rrule_js()`, `shipmonk()`, `rfc8984()`) or `Compat::strict()` with `with_dtstart`, `with_inference`, `with_leap_second`, `with_until`, `with_exrule`, `with_empty_parts`, `with_rscale_skip_without_rscale` | ADR-0009, 0012, 0024, 0025, 0029 |
| `Options::with_multiple_rrules` | `MultipleRrules::Reject` | `MultipleRrules::Union` (the union of several `RRULE`s; not RFC 5545; sets the `Compat` field) | ADR-0038 |
| `Options::with_unknown_properties` | `UnknownProperties::Reject` | `UnknownProperties::Ignore` (skip properties other than DTSTART, RRULE, RDATE, EXDATE and VTIMEZONE; `EXRULE` is rejected unless `ExrulePolicy::Exclude`) | ADR-0029 |
| `Options::with_gap` | `GapPolicy::Shift` | `GapPolicy::Skip` (drop a nonexistent local time; sets the `Compat` field) | ADR-0005 |
| `Options::with_step_budget` | `DEFAULT_STEP_BUDGET` (2,000,000 steps: periods, or candidates when a period materializes more than one) | any other bound | ADR-0063 |
| `Options::with_calendars` | Gregorian only | an `RSCALE` calendar provider, such as `occur_icu::IcuCalendars` | ADR-0030 |

## Benchmarks

[Benchmarks](benchmarks.md): pending: Mac strict run, and how the numbers
will be produced.

## Security

Untrusted recurrence input can cost CPU and memory; see
[SECURITY.md](https://github.com/candavere/occur/blob/main/SECURITY.md) for the threat model,
the bounds and how to report a problem privately.

## API layers

[API layers](../API_LAYERS.md) lists every public item of the `occur` crate
and its layer.

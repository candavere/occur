// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Regressions from other implementations' bug reports. Every expected list
//! below is derived by hand from RFC 5545 and its verified errata (see the
//! derivation comments), never copied from a library's output or from an
//! issue's "expected" block.

mod common;
use common::{agree, agree_with, strs};
use occur::tz::GapPolicy;

/// dateutil #1588 (https://github.com/dateutil/dateutil/issues/1588):
/// BYDAY=MO,1FR must be a union (ADR-0004).
/// January 2024: Mondays 1, 8, 15, 22, 29; first Friday is the 5th.
#[test]
fn dateutil_1588_mo_1fr_is_a_union() {
    let got = agree(
        "DTSTART:20240101T000000\nRRULE:FREQ=MONTHLY;COUNT=5;BYDAY=MO,1FR",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2024-01-01T00:00:00",
            "2024-01-05T00:00:00",
            "2024-01-08T00:00:00",
            "2024-01-15T00:00:00",
            "2024-01-22T00:00:00",
        ])
    );
}

/// dateutil #1588, second case: BYDAY=FR,1FR means every Friday.
/// The issue's DTSTART (Monday 2024-01-01) does not match the rule; per
/// ADR-0009 it is still the first instance and counts toward COUNT, so the
/// list is DTSTART plus the Fridays 5, 12, 19, 26. The issue's own list
/// omits DTSTART and is not used.
#[test]
fn dateutil_1588_fr_1fr_unsynchronised_dtstart() {
    let got = agree(
        "DTSTART:20240101T000000\nRRULE:FREQ=MONTHLY;COUNT=5;BYDAY=FR,1FR",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2024-01-01T00:00:00",
            "2024-01-05T00:00:00",
            "2024-01-12T00:00:00",
            "2024-01-19T00:00:00",
            "2024-01-26T00:00:00",
        ])
    );
}

/// Same rule with a synchronised DTSTART: every Friday, Jan 5 2024 onward.
#[test]
fn dateutil_1588_fr_1fr_synchronised() {
    let got = agree(
        "DTSTART:20240105T000000\nRRULE:FREQ=MONTHLY;COUNT=5;BYDAY=FR,1FR",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2024-01-05T00:00:00",
            "2024-01-12T00:00:00",
            "2024-01-19T00:00:00",
            "2024-01-26T00:00:00",
            "2024-02-02T00:00:00",
        ])
    );
}

/// YEARLY;BYMONTH=1;BYDAY=SU,1MO (named in dateutil #1588's fix): January
/// 2024 Sundays 7, 14, 21, 28 plus the first Monday, the 1st.
#[test]
fn dateutil_1588_yearly_su_1mo() {
    let got = agree(
        "DTSTART:20240101T000000\nRRULE:FREQ=YEARLY;COUNT=5;BYMONTH=1;BYDAY=SU,1MO",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2024-01-01T00:00:00",
            "2024-01-07T00:00:00",
            "2024-01-14T00:00:00",
            "2024-01-21T00:00:00",
            "2024-01-28T00:00:00",
        ])
    );
}

/// rust-rrule #153 (https://github.com/fmeringdal/rust-rrule/issues/153):
/// BYDAY=TH,-2SA limited by BYMONTHDAY=30. The second-to-last Saturday of
/// a month falls on day 15..24, so only Thursdays the 30th match:
/// 2026-04-30, 2026-07-30, 2027-09-30. DTSTART 2026-01-01 does not match
/// and is emitted first (ADR-0009).
#[test]
fn rust_rrule_153_union_limited_by_monthday() {
    let got = agree(
        "DTSTART:20260101T000000Z\nRRULE:FREQ=MONTHLY;COUNT=4;BYDAY=TH,-2SA;BYMONTHDAY=30",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2026-01-01T00:00:00Z",
            "2026-04-30T00:00:00Z",
            "2026-07-30T00:00:00Z",
            "2027-09-30T00:00:00Z",
        ])
    );
}

const D1425: &str = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5";

/// dateutil #1425 (https://github.com/dateutil/dateutil/issues/1425),
/// default Shift policy (ADR-0005, erratum 4271): 2025-03-09 02:30 does
/// not exist in New York and is interpreted with the offset before the gap
/// (-05:00), i.e. 03:30 EDT. It counts toward COUNT (ADR-0008).
#[test]
fn dateutil_1425_shift_default() {
    assert_eq!(
        agree(D1425, 10),
        strs(&[
            "2025-03-07T02:30:00-05:00",
            "2025-03-08T02:30:00-05:00",
            "2025-03-09T03:30:00-04:00",
            "2025-03-10T02:30:00-04:00",
            "2025-03-11T02:30:00-04:00",
        ])
    );
}

/// dateutil #1425 under the opt-in Skip policy (pre-erratum §3.3.10 text):
/// the gap instance is dropped and not counted.
#[test]
fn dateutil_1425_skip_policy() {
    assert_eq!(
        agree_with(D1425, GapPolicy::Skip, 10),
        strs(&[
            "2025-03-07T02:30:00-05:00",
            "2025-03-08T02:30:00-05:00",
            "2025-03-10T02:30:00-04:00",
            "2025-03-11T02:30:00-04:00",
            "2025-03-12T02:30:00-04:00",
        ])
    );
}

/// rrule.js #556 (https://github.com/jkbrzt/rrule/issues/556):
/// weekly BYDAY in America/Denver at 01:00 must use local weekdays
/// (ADR-0003). DTSTART Sunday 2022-09-25 01:00 MDT does not match
/// BYDAY=MO,WE,TH; per ADR-0009 it is the first instance and counts, so
/// COUNT=3 gives Sun 25, Mon 26, Wed 28. The issue's list starts on the
/// Monday and is not used.
#[test]
fn rrule_js_556_local_weekdays() {
    let got = agree(
        "DTSTART;TZID=America/Denver:20220925T010000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,TH;INTERVAL=1;COUNT=3",
        10,
    );
    assert_eq!(
        got,
        strs(&[
            "2022-09-25T01:00:00-06:00",
            "2022-09-26T01:00:00-06:00",
            "2022-09-28T01:00:00-06:00",
        ])
    );
}

/// rrule.js #556 with a synchronised DTSTART: Mon 26, Wed 28, Thu 29.
#[test]
fn rrule_js_556_synchronised() {
    let set = common::set(
        "DTSTART;TZID=America/Denver:20220926T010000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,TH;COUNT=3",
    );
    let got = common::agree_set(&set, 10);
    let wds: Vec<_> = got
        .iter()
        .map(|o| o.local().date().weekday().code())
        .collect();
    assert_eq!(wds, ["MO", "WE", "TH"]);
    assert_eq!(
        got.iter().map(common::short).collect::<Vec<_>>(),
        strs(&[
            "2022-09-26T01:00:00-06:00",
            "2022-09-28T01:00:00-06:00",
            "2022-09-29T01:00:00-06:00",
        ])
    );
}

/// rust-rrule #109 (https://github.com/fmeringdal/rust-rrule/issues/109):
/// the offset must follow the zone, not stay at DTSTART's. Daily 10:45 in
/// Europe/Amsterdam from 2025-01-01: index 0 is CET (+01:00); index 182 is
/// 2025-07-02 (day 183 of a common year), CEST (+02:00). The issue's own
/// test uses 1970, when the Netherlands had no DST, so it is not reused.
#[test]
fn rust_rrule_109_offset_follows_zone() {
    let got = agree(
        "DTSTART;TZID=Europe/Amsterdam:20250101T104500\nRRULE:FREQ=DAILY",
        183,
    );
    assert_eq!(got[0], "2025-01-01T10:45:00+01:00");
    assert_eq!(got[182], "2025-07-02T10:45:00+02:00");
}

/// rust-rrule #109 follow-up: the gap day with a zoned DTSTART. 2007-03-11
/// 02:30 New York is shifted to 03:30 EDT (§3.3.5 example, erratum 4271).
#[test]
fn rust_rrule_109_gap_shift() {
    assert_eq!(
        agree(
            "DTSTART;TZID=America/New_York:20070310T023000\nRRULE:FREQ=DAILY;UNTIL=20070312T235959Z",
            10
        ),
        strs(&[
            "2007-03-10T02:30:00-05:00",
            "2007-03-11T03:30:00-04:00",
            "2007-03-12T02:30:00-04:00",
        ])
    );
}

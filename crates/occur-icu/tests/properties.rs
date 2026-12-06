// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Property tests for RSCALE rules (ADR-0011, ADR-0031): cursor and oracle
//! agree, output is strictly increasing, and COUNT is a prefix of the same
//! rule without COUNT.

#[path = "../../../tests/common/mod.rs"]
mod common;

use occur::Occurrence;
use occur::options::Options;
use occur_icu::IcuCalendars;
use proptest::prelude::*;
use std::sync::Arc;

fn opts() -> Options {
    Options::default().with_calendars(Arc::new(IcuCalendars::new()))
}

fn case() -> impl Strategy<Value = (String, String)> {
    (
        prop_oneof![
            Just("HEBREW"),
            Just("CHINESE"),
            Just("ETHIOPIC"),
            Just("ISLAMIC-CIVIL"),
            Just("PERSIAN"),
            Just("GREGORIAN")
        ],
        prop_oneof![Just("YEARLY"), Just("MONTHLY")],
        1u32..3,
        (1990i32..2030, 1u8..13, 1u8..29),
        prop_oneof![
            Just(""),
            Just(";SKIP=OMIT"),
            Just(";SKIP=FORWARD"),
            Just(";SKIP=BACKWARD")
        ],
        prop_oneof![
            Just(String::new()),
            (1i16..31).prop_map(|d| format!(";BYMONTHDAY={d}")),
            (1i16..31).prop_map(|d| format!(";BYMONTHDAY=-{d}")),
            Just(";BYDAY=1MO,-1FR".to_string()),
        ],
        prop_oneof![
            Just(String::new()),
            (1u8..13).prop_map(|m| format!(";BYMONTH={m}")),
            (1u8..13).prop_map(|m| format!(";BYMONTH={m}L"))
        ],
    )
        .prop_map(|(cal, freq, i, (y, m, d), skip, day, month)| {
            let skip = if cal == "GREGORIAN" && skip.is_empty() {
                ""
            } else {
                skip
            };
            let dt = format!("DTSTART;VALUE=DATE:{y:04}{m:02}{d:02}");
            (
                dt,
                format!("RSCALE={cal};FREQ={freq};INTERVAL={i}{day}{month}{skip}"),
            )
        })
}

fn keys(v: &[Occurrence]) -> Vec<i64> {
    v.iter().map(Occurrence::key).collect()
}

proptest! {
    #![proptest_config(common::proptest_config(96))]

    #[test]
    fn rscale_rules((dt, rule) in case(), count in 1u32..8) {
        let text = format!("{dt}\nRRULE:{rule}");
        // Rules a calendar rejects (e.g. 13L, day 31 in Hebrew) are skipped.
        let Ok(set) = occur::sets::RecurrenceSet::parse_with(&text, &opts()) else { return Ok(()) };
        let all = common::agree_set(&set, 12);
        let k = keys(&all);
        prop_assert!(k.windows(2).all(|w| w[0] < w[1]), "{}", text);
        let counted = common::set_opts(&format!("{text};COUNT={count}"), &opts());
        let c = common::agree_set(&counted, 12);
        let m = (count as usize).min(all.len());
        prop_assert_eq!(keys(&c), k[..m].to_vec(), "{}", text);
    }
}

fn leap_case() -> impl Strategy<Value = (String, String)> {
    (
        prop_oneof![Just("CHINESE"), Just("DANGI"), Just("HEBREW")],
        prop_oneof![Just("YEARLY"), Just("MONTHLY")],
        1u8..13,
        prop_oneof![
            Just("MO"),
            Just("TU"),
            Just("WE"),
            Just("TH"),
            Just("FR"),
            Just("SA"),
            Just("SU")
        ],
        prop_oneof![
            Just(String::new()),
            (1i16..30).prop_map(|d| format!(";BYMONTHDAY={d}"))
        ],
        (8800i32..9990, 1u8..13, 1u8..29),
    )
        .prop_map(|(cal, freq, m, wd, day, (y, mo, d))| {
            // Hebrew has only one leap month, 5L.
            let m = if cal == "HEBREW" { 5 } else { m };
            (
                format!("DTSTART;VALUE=DATE:{y:04}{mo:02}{d:02}"),
                format!("RSCALE={cal};FREQ={freq};BYMONTH={m}L;BYDAY={wd}{day}"),
            )
        })
}

proptest! {
    #![proptest_config(common::proptest_config(24))]

    /// ADR-0054: leap-month rules with a weekday filter can have gaps of
    /// several hundred years, so the cursor runs them to the range end and
    /// must agree with the oracle there, end reason included.
    #[test]
    fn leap_month_weekday_rules_agree_to_the_range_end((dt, rule) in leap_case()) {
        let text = format!("{dt}\nRRULE:{rule}");
        let Ok(set) = occur::sets::RecurrenceSet::parse_with(&text, &opts()) else { return Ok(()) };
        let mut it = set.iter().unwrap();
        let cursor: Vec<Occurrence> = it.by_ref().collect();
        prop_assert_eq!(it.end_reason(), Some(occur::query::EndReason::RangeEnd), "{}", text);
        let oracle = set
            .expand(occur::__internal::Strategy::Oracle, occur::spec::range::MAX_CIVIL, usize::MAX)
            .unwrap();
        prop_assert_eq!(keys(&cursor), keys(&oracle), "{}", text);
    }
}

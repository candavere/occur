// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Compatibility policies (end state, build step 4). Every `Compat` preset,
//! each single opt-in policy on top of the strict default, and the other
//! parse options are run on one input. Shared by the `compat` fuzz target
//! and its replay in tests/fuzz_regressions.rs.
//!
//! Checked for every configuration that parses: no panic, strictly
//! increasing output, and these facts:
//! * the policies only widen what parses: an input the defaults accept
//!   parses under every configuration (20 of them, `configs`);
//! * `Compat::strict()` passed explicitly gives the defaults' output;
//! * `MultipleRrules`, `UnknownProperties`, `EmptyPartsPolicy`,
//!   `ExrulePolicy` and `rscale_skip_without_rscale` only matter for inputs
//!   the defaults reject, so on an input the defaults accept they leave the
//!   output unchanged;
//! * under `GapPolicy::Skip` every member is also a member under `Shift`
//!   when the set has no COUNT (Skip only drops gap instances, ADR-0005);
//! * under `DtstartPolicy::OnlyIfMatching` without COUNT, the members are
//!   the strict members, less DTSTART at most (ADR-0009);
//! * under every configuration, `nth(i)` and `between` agree with
//!   iteration on the members compared (the access tiers are disabled for
//!   the policies that change membership, so this checks that the walk and
//!   the seek agree under them).

#[path = "../../tests/independent_oracle/oracle.rs"]
#[allow(dead_code)]
mod oracle;

use occur::Occurrence;
use occur::options::{
    Compat, DtstartPolicy, EmptyPartsPolicy, ExrulePolicy, LeapSecondPolicy, MultipleRrules,
    Options, UnknownProperties, UntilPolicy, WeekPolicy,
};
use occur::sets::RecurrenceSet;
use occur::spec::InferencePolicy;
use occur::tz::GapPolicy;

fn oracle_policy_for(name: &str, compat: &Compat, unknown: UnknownProperties) -> oracle::Policy {
    let mut p = match name {
        "libical" => oracle::Policy::libical(),
        "dateutil" => oracle::Policy::dateutil(),
        "rust-rrule" => oracle::Policy::rust_rrule(),
        "rrule-js" => oracle::Policy::rrule_js(),
        "shipmonk" => oracle::Policy::shipmonk(),
        "rfc8984" | "rfc8984-ignore-unknown" => oracle::Policy::rfc8984(),
        _ => oracle::Policy::strict(),
    };
    if unknown == UnknownProperties::Ignore {
        p.ignore_unknown = true;
    }
    p.gap_skip = matches!(compat.gap(), GapPolicy::Skip);
    p.dtstart_only_if_matching = matches!(compat.dtstart(), DtstartPolicy::OnlyIfMatching);
    p.inference_rfc8984 = matches!(compat.inference(), InferencePolicy::Rfc8984);
    p.no_second_60 = matches!(compat.leap_second(), LeapSecondPolicy::NoSecond60);
    p.until = match compat.until() {
        UntilPolicy::Strict => oracle::UntilMode::Strict,
        UntilPolicy::LocalInStartZone => oracle::UntilMode::LocalInStartZone,
        UntilPolicy::Lenient => oracle::UntilMode::Lenient,
        _ => unreachable!(),
    };
    p.exrule_exclude = matches!(compat.exrule(), ExrulePolicy::Exclude);
    p.multiple_rrules_union = matches!(compat.multiple_rrules(), MultipleRrules::Union);
    p.empty_parts_ignore = matches!(compat.empty_parts(), EmptyPartsPolicy::Ignore);
    p.week_numbering_year = matches!(compat.week(), WeekPolicy::WeekNumberingYear);
    p.rscale_skip_without_rscale = compat.rscale_skip_without_rscale();
    p
}

/// Members compared per input.
pub const LIMIT: usize = 48;
/// Library step budget for every call.
pub const STEP_BUDGET: u64 = 200_000;
/// `nth` calls compared per configuration.
const NTH: usize = 6;

fn expand(set: &RecurrenceSet) -> Option<Vec<Occurrence>> {
    set.iter().ok().map(|it| it.take(LIMIT).collect())
}

fn strs(v: &[Occurrence]) -> Vec<String> {
    v.iter().map(|o| o.to_string()).collect()
}

/// The configurations: name, compat, whether it only widens parsing (so an
/// input the defaults accept expands the same), and the unknown-property
/// option.
pub fn configs() -> Vec<(String, Compat, bool, UnknownProperties)> {
    let s = Compat::strict();
    let mut v: Vec<(String, Compat, bool, UnknownProperties)> = Compat::NAMES
        .iter()
        .map(|n| {
            (
                n.to_string(),
                Compat::from_name(n).unwrap(),
                false,
                UnknownProperties::Reject,
            )
        })
        .collect();
    let single = [
        ("gap-skip", s.with_gap(GapPolicy::Skip), false),
        ("union", s.with_multiple_rrules(MultipleRrules::Union), true),
        (
            "empty-ignore",
            s.with_empty_parts(EmptyPartsPolicy::Ignore),
            true,
        ),
        ("exrule", s.with_exrule(ExrulePolicy::Exclude), true),
        (
            "skip-gregorian",
            s.with_rscale_skip_without_rscale(true),
            true,
        ),
        (
            "only-if-matching",
            s.with_dtstart(DtstartPolicy::OnlyIfMatching),
            false,
        ),
        (
            "rfc8984-inference",
            s.with_inference(InferencePolicy::Rfc8984),
            false,
        ),
        (
            "no-second-60",
            s.with_leap_second(LeapSecondPolicy::NoSecond60),
            false,
        ),
        (
            "until-local",
            s.with_until(UntilPolicy::LocalInStartZone),
            true,
        ),
        ("until-lenient", s.with_until(UntilPolicy::Lenient), true),
        (
            "week-numbering-year",
            s.with_week(WeekPolicy::WeekNumberingYear),
            false,
        ),
    ];
    for (n, c, widen) in single {
        v.push((n.to_string(), c, widen, UnknownProperties::Reject));
    }
    v.push(("ignore-unknown".into(), s, true, UnknownProperties::Ignore));
    // A preset together with UnknownProperties::Ignore, so an input with
    // two RRULEs and another property parses under one configuration.
    v.push((
        "rfc8984-ignore-unknown".into(),
        Compat::rfc8984(),
        false,
        UnknownProperties::Ignore,
    ));
    v
}

/// Returns the number of configurations that parsed.
pub fn check(data: &[u8]) -> usize {
    let Ok(s) = std::str::from_utf8(data) else {
        return 0;
    };
    let text = if s.contains("DTSTART") {
        s.to_string()
    } else {
        format!("DTSTART;TZID=America/New_York:20250309T013000\nRRULE:{s}")
    };
    let base_opts = Options::default().with_step_budget(STEP_BUDGET);
    let default = RecurrenceSet::parse_with(&text, &base_opts).ok();
    let default_out = default.as_ref().and_then(expand);
    let mut parsed = 0;
    for (name, compat, widen, unknown) in configs() {
        let opts = base_opts
            .clone()
            .with_compat(compat)
            .with_unknown_properties(unknown);
        let set = match RecurrenceSet::parse_with(&text, &opts) {
            Ok(set) => set,
            Err(e) => {
                assert!(
                    default.is_none(),
                    "defaults accept but {name} rejects ({e}): {text:?}"
                );
                continue;
            }
        };
        parsed += 1;
        let Some(v) = expand(&set) else { continue };
        assert!(
            v.windows(2).all(|w| w[0].key() < w[1].key()),
            "not increasing under {name}: {text:?}"
        );
        // Access paths agree with iteration.
        for (i, o) in v.iter().enumerate().take(NTH) {
            if let Ok(n) = set.nth(i as u64) {
                assert_eq!(n.as_ref(), Some(o), "{name}: nth({i}) differs: {text:?}");
            }
        }
        if v.len() >= 3 {
            let (lo, hi) = (v[1].key(), v[v.len() - 1].key());
            if let Ok(b) = set.between_keys(lo, hi) {
                assert_eq!(
                    strs(&b),
                    strs(&v[1..v.len() - 1]),
                    "{name}: between differs: {text:?}"
                );
            }
        }
        // Independent oracle cross-check under each compatibility configuration.
        let policy = oracle_policy_for(&name, &compat, unknown);
        if let Ok(os) = oracle::parse_set_with(&text, &policy)
            && !v.is_empty()
        {
            let last = v.last().unwrap();
            let cut = set.complete_below(last.local()).min(last.key());
            let dt0 = oracle::resolve(os.dtstart.civil, &os.dtstart.kind);
            let min_unit = os
                .rules
                .iter()
                .map(|r| {
                    let u: i64 = match r.freq {
                        oracle::Freq::Secondly => 1,
                        oracle::Freq::Minutely => 60,
                        oracle::Freq::Hourly => 3600,
                        oracle::Freq::Daily => 86_400,
                        oracle::Freq::Weekly => 7 * 86_400,
                        oracle::Freq::Monthly => 28 * 86_400,
                        oracle::Freq::Yearly => 365 * 86_400,
                    };
                    u.saturating_mul(r.interval.max(1))
                })
                .min()
                .unwrap_or(86_400);
            if cut.saturating_sub(dt0.key) / min_unit.max(1) <= 20_000 {
                let (insts, _) = oracle::expand_instances_with(&os, cut + 1, &policy);
                let want: Vec<String> = insts
                    .into_iter()
                    .filter(|i| i.start.key <= cut)
                    .map(|i| i.start.canon())
                    .collect();
                let got: Vec<String> = v
                    .iter()
                    .filter(|o| o.key() <= cut)
                    .map(|o| format!("{}|{}|{:?}", o.key(), o.local(), o.offset_seconds()))
                    .collect();
                assert_eq!(got, want, "{name}: independent oracle differ: {text:?}");
            }
        }
        let Some(d) = &default_out else { continue };
        if name == "strict" || widen {
            assert_eq!(
                strs(&v),
                strs(d),
                "{name} changed an input the defaults accept: {text:?}"
            );
        }
        let no_count = set.rrules().iter().all(|r| r.count().is_none());
        let complete = v.len() < LIMIT && d.len() < LIMIT;
        if name == "gap-skip" && no_count && complete {
            let shift: std::collections::BTreeSet<String> = strs(d).into_iter().collect();
            for o in strs(&v) {
                assert!(
                    shift.contains(&o),
                    "Skip produced {o} that Shift lacks: {text:?}"
                );
            }
        }
        if name == "only-if-matching" && no_count && complete {
            let dt = set.dtstart().to_occurrence().ok().map(|o| o.to_string());
            let mut strict = strs(d);
            if strs(&v).first() != dt.as_ref() {
                strict.retain(|o| Some(o) != dt.as_ref());
            }
            assert_eq!(
                strs(&v),
                strict,
                "OnlyIfMatching is not the strict set less DTSTART: {text:?}"
            );
        }
    }
    parsed
}

// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Compatibility policies (end state, build step 4). Each decision is an
//! amendment to the ADR whose default the policy relaxes.
//!
//! [`Compat::default`] is [`Compat::strict`]: RFC 5545 with RFC 7529 and
//! verified erratum 4271, exactly the behaviour Occur has without any
//! policy. Every other value is opt-in and changes one documented point,
//! named by the field that controls it. The named constructors bundle the
//! fields another implementation's behaviour needs, as far as Occur
//! implements that behaviour; `docs/compat.md` lists what each preset sets
//! and what it still does not emulate.

use crate::plan::GapPolicy;
use crate::set::MultipleRrules;

/// Whether DTSTART is an instance when it does not match the rule
/// (ADR-0009).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DtstartPolicy {
    /// DTSTART is always the first instance and counts toward COUNT, even
    /// when the rule would not produce it (the default; RFC 5545
    /// §3.8.5.3, RFC 8984 §4.3.3.1).
    #[default]
    Always,
    /// Opt-in: DTSTART is an instance only when the rule produces it, and
    /// COUNT counts only instances the rule produces (python-dateutil,
    /// rust-rrule, rrule.js; the shipmonk corpus calls this
    /// `OnlyIfMatching`). A set with no RRULE still has DTSTART (§3.8.5.3:
    /// DTSTART and the RDATEs), and an EXRULE always works this way
    /// (RFC 8984 §4.3.4).
    OnlyIfMatching,
}

/// How a rule's missing parts are derived from DTSTART.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum InferencePolicy {
    /// ADR-0024 (the default): time parts come from DTSTART when the rule
    /// is coarser than their unit; day and month only when the rule has no
    /// day-level part at all (BYDAY, BYMONTHDAY, BYYEARDAY, BYWEEKNO), so
    /// `FREQ=YEARLY;BYMONTHDAY=13` is the 13th of every month and
    /// `FREQ=YEARLY;BYWEEKNO=52` every day of week 52, as RFC 5545's
    /// expand/limit table reads.
    #[default]
    Rfc5545,
    /// Opt-in: RFC 8984 §4.3.3.1, "When determining the set of occurrence
    /// dates", rule 3. The time parts and the WEEKLY and MONTHLY parts are
    /// the same as ADR-0024; for YEARLY without BYYEARDAY, a rule with
    /// BYMONTHDAY (or with no BYDAY) and no BYMONTH or BYWEEKNO takes
    /// DTSTART's month, and a rule with BYWEEKNO and no BYMONTHDAY or BYDAY
    /// takes DTSTART's weekday. libical, Ical.Net and shipmonk/rrule read
    /// these rules the same way.
    Rfc8984,
}

/// What a BYSECOND value of 60 means (ADR-0025). Second 60 in a DTSTART,
/// RDATE, EXDATE or UNTIL value is read as 59 under every policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LeapSecondPolicy {
    /// BYSECOND=60 is read as 59 (the default; RFC 5545 §3.3.5: a second
    /// of 60 "SHOULD" be treated as 59 where leap seconds are not
    /// supported).
    #[default]
    ReadAs59,
    /// Opt-in: BYSECOND=60 matches no second, since Occur's minutes have
    /// seconds 0 to 59 (RFC 8984 §4.3.3.1 compares candidates "against"
    /// bySecond; shipmonk's JSCalendar reference expander finds no second
    /// 60). A rule whose only BYSECOND value is 60 then has no instance
    /// but DTSTART. The parsed rule keeps 60 and prints it.
    NoSecond60,
}

/// How an UNTIL whose value type differs from DTSTART's is read
/// (ADR-0012, ADR-0017, ADR-0029).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum UntilPolicy {
    /// The value types must match (the default; RFC 5545 §3.3.10: DATE
    /// with DATE, local time with a floating DTSTART, UTC with a UTC or
    /// TZID DTSTART). Anything else is an error.
    #[default]
    Strict,
    /// Opt-in, RFC 8984 §4.3.3 (`until` is a `LocalDateTime` "interpreted
    /// in the time zone specified in the JSCalendar object's timeZone
    /// property"): a floating UNTIL with a TZID DTSTART is that local time
    /// in DTSTART's zone (a gap time is resolved as DTSTART's own value is,
    /// to the later instant), with a UTC DTSTART it is UTC, and with a DATE
    /// DTSTART it bounds each date's midnight. Every other mismatch is
    /// still an error.
    LocalInStartZone,
    /// Opt-in, the readings of libical, Ical.Net, ical.js and dateutil
    /// (shipmonk corpus runner rule 2): everything
    /// [`LocalInStartZone`](UntilPolicy::LocalInStartZone) accepts, plus a
    /// UTC UNTIL with a floating DTSTART compared as local time (the `Z`
    /// dropped), a DATE UNTIL with a DATE-TIME DTSTART read as midnight at
    /// the start of that day (in DTSTART's zone when it has one), and a UTC
    /// UNTIL with a DATE DTSTART bounding each date's midnight.
    Lenient,
}

/// What parsing does with an EXRULE line (ADR-0029).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExrulePolicy {
    /// Reject the input (the default; RFC 5545 removed EXRULE, Appendix A).
    #[default]
    Reject,
    /// Opt-in: subtract each EXRULE's instances from the set, as RFC 2445
    /// §4.8.5.2 and RFC 8984 §4.3.4 (`excludedRecurrenceRules`) do. An
    /// EXRULE is expanded from the set's DTSTART with the set's policies,
    /// except that DTSTART is one of its instances only when the EXRULE
    /// produces it, and its COUNT counts only instances it produces
    /// (RFC 8984 §4.3.4). Its walk is charged to the call's step budget
    /// like the RRULE's. An EXRULE removes only instances whose key it
    /// produces; it never adds any. Applied with EXDATE before overrides.
    Exclude,
}

/// What the RRULE parser does with an empty rule part: `;;`, or a leading
/// or trailing `;` (ADR-0029).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum EmptyPartsPolicy {
    /// Reject the rule (the default; RFC 5545 §3.3.10 `recur` has no empty
    /// part).
    #[default]
    Reject,
    /// Opt-in: skip empty parts, as Occur 0.1.x did. An RRULE value that
    /// is empty or only semicolons is still an error.
    Ignore,
}

/// How FREQ=YEARLY with BYWEEKNO counts its periods (ADR-0023).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum WeekPolicy {
    /// The YEARLY period is the calendar year (the default; ADR-0023,
    /// decided 2026-12-03). RFC 5545 §3.3.10 calls BYWEEKNO values "weeks
    /// of the year": a day of the year is selected when its own week
    /// number is listed, so the late-December days of the next year's
    /// week 1 belong to the December year's period, and INTERVAL counts
    /// calendar years from DTSTART's year. python-dateutil reads it the
    /// same way.
    #[default]
    CalendarYear,
    /// Opt-in, as libical and Ical.Net read it: for FREQ=YEARLY with
    /// BYWEEKNO the period is a whole week-numbering year (from week 1's
    /// WKST day to the day before the next year's week 1; the ISO 8601
    /// week-year when WKST is MO), and INTERVAL counts week-numbering
    /// years from the one holding DTSTART. BYSETPOS selects within that
    /// period. The other day parts still limit each day by its own
    /// calendar date (BYMONTH, BYMONTHDAY, and BYYEARDAY in the day's own
    /// calendar year). Rules without BYWEEKNO, and other frequencies, are
    /// unchanged.
    WeekNumberingYear,
}

/// A bundle of compatibility policies. Build it from a named constructor
/// or from [`Compat::strict`] with the `with_*` methods; the fields are
/// private, with a getter each. Passed to parsing and expansion through
/// [`Options::with_compat`](crate::options::Options::with_compat).
///
/// ```
/// use occur::options::{Compat, Options};
/// use occur::sets::RecurrenceSet;
///
/// let text = "DTSTART:20260105T090000\nRRULE:FREQ=DAILY;;COUNT=2";
/// assert!(RecurrenceSet::parse(text).is_err());
/// let opts = Options::default().with_compat(
///     Compat::strict().with_empty_parts(occur::options::EmptyPartsPolicy::Ignore),
/// );
/// assert_eq!(RecurrenceSet::parse_with(text, &opts)?.iter()?.count(), 2);
/// # Ok::<(), occur::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Compat {
    dtstart: DtstartPolicy,
    inference: InferencePolicy,
    leap_second: LeapSecondPolicy,
    until: UntilPolicy,
    exrule: ExrulePolicy,
    gap: GapPolicy,
    multiple_rrules: MultipleRrules,
    empty_parts: EmptyPartsPolicy,
    week: WeekPolicy,
    rscale_skip_without_rscale: bool,
}

impl Default for Compat {
    fn default() -> Compat {
        Compat::strict()
    }
}

impl Compat {
    /// RFC 5545 + RFC 7529 + erratum 4271: Occur's behaviour with no
    /// policy (the default).
    pub const fn strict() -> Compat {
        Compat {
            dtstart: DtstartPolicy::Always,
            inference: InferencePolicy::Rfc5545,
            leap_second: LeapSecondPolicy::ReadAs59,
            until: UntilPolicy::Strict,
            exrule: ExrulePolicy::Reject,
            gap: GapPolicy::Shift,
            multiple_rrules: MultipleRrules::Reject,
            empty_parts: EmptyPartsPolicy::Reject,
            week: WeekPolicy::CalendarYear,
            rscale_skip_without_rscale: false,
        }
    }

    /// libical's expansion, as far as Occur emulates it (docs/compat.md).
    /// libical also skips empty rule parts, such as the trailing `;` that
    /// Google Calendar has written (shipmonk corpus case `libical-043`),
    /// and counts INTERVAL with BYWEEKNO in week-numbering years
    /// ([`WeekPolicy::WeekNumberingYear`], as Ical.Net does too).
    pub const fn libical() -> Compat {
        Compat::strict()
            .with_dtstart(DtstartPolicy::OnlyIfMatching)
            .with_empty_parts(EmptyPartsPolicy::Ignore)
            .with_week(WeekPolicy::WeekNumberingYear)
            .with_until(UntilPolicy::Lenient)
            .with_exrule(ExrulePolicy::Exclude)
            .with_inference(InferencePolicy::Rfc8984)
            .with_multiple_rrules(MultipleRrules::Union)
    }

    /// python-dateutil's `rrule` / `rruleset`, as far as Occur emulates it.
    pub const fn dateutil() -> Compat {
        Compat::strict()
            .with_dtstart(DtstartPolicy::OnlyIfMatching)
            .with_until(UntilPolicy::Lenient)
            .with_exrule(ExrulePolicy::Exclude)
            .with_multiple_rrules(MultipleRrules::Union)
    }

    /// The `rrule` crate (rust-rrule), as far as Occur emulates it.
    pub const fn rust_rrule() -> Compat {
        Compat::strict()
            .with_dtstart(DtstartPolicy::OnlyIfMatching)
            .with_until(UntilPolicy::Lenient)
            .with_exrule(ExrulePolicy::Exclude)
            .with_multiple_rrules(MultipleRrules::Union)
    }

    /// rrule.js (and rrule-temporal), as far as Occur emulates it.
    pub const fn rrule_js() -> Compat {
        Compat::strict()
            .with_dtstart(DtstartPolicy::OnlyIfMatching)
            .with_until(UntilPolicy::Lenient)
            .with_exrule(ExrulePolicy::Exclude)
            .with_multiple_rrules(MultipleRrules::Union)
    }

    /// shipmonk/rrule (PHP), as far as Occur emulates it.
    pub const fn shipmonk() -> Compat {
        Compat::strict()
            .with_inference(InferencePolicy::Rfc8984)
            .with_leap_second(LeapSecondPolicy::NoSecond60)
            .with_rscale_skip_without_rscale(true)
    }

    /// RFC 8984 (JSCalendar) §4.3.3 recurrence rules on iCalendar input.
    pub const fn rfc8984() -> Compat {
        Compat::strict()
            .with_exrule(ExrulePolicy::Exclude)
            .with_inference(InferencePolicy::Rfc8984)
            .with_until(UntilPolicy::LocalInStartZone)
            .with_leap_second(LeapSecondPolicy::NoSecond60)
            .with_multiple_rrules(MultipleRrules::Union)
            .with_rscale_skip_without_rscale(true)
    }

    /// The preset for a command-line name: `strict`, `libical`,
    /// `dateutil`, `rust-rrule`, `rrule-js`, `shipmonk` or `rfc8984`
    /// (ASCII case-insensitive; `_` is accepted for `-`).
    pub fn from_name(name: &str) -> Option<Compat> {
        let n = name.to_ascii_lowercase().replace('_', "-");
        Some(match n.as_str() {
            "strict" => Compat::strict(),
            "libical" => Compat::libical(),
            "dateutil" => Compat::dateutil(),
            "rust-rrule" => Compat::rust_rrule(),
            "rrule-js" => Compat::rrule_js(),
            "shipmonk" => Compat::shipmonk(),
            "rfc8984" => Compat::rfc8984(),
            _ => return None,
        })
    }

    /// The names [`from_name`](Compat::from_name) accepts.
    pub const NAMES: [&'static str; 7] = [
        "strict",
        "libical",
        "dateutil",
        "rust-rrule",
        "rrule-js",
        "shipmonk",
        "rfc8984",
    ];

    /// True for [`Compat::strict`] (the default).
    pub fn is_strict(&self) -> bool {
        *self == Compat::strict()
    }

    /// Whether a DTSTART the rule does not produce is an instance
    /// (ADR-0009).
    pub const fn with_dtstart(mut self, p: DtstartPolicy) -> Compat {
        self.dtstart = p;
        self
    }
    /// How missing parts are derived from DTSTART (ADR-0024).
    pub const fn with_inference(mut self, p: InferencePolicy) -> Compat {
        self.inference = p;
        self
    }
    /// What BYSECOND=60 means (ADR-0025).
    pub const fn with_leap_second(mut self, p: LeapSecondPolicy) -> Compat {
        self.leap_second = p;
        self
    }
    /// How an UNTIL of another value type than DTSTART is read
    /// (ADR-0012).
    pub const fn with_until(mut self, p: UntilPolicy) -> Compat {
        self.until = p;
        self
    }
    /// What parsing does with an EXRULE line (ADR-0029).
    pub const fn with_exrule(mut self, p: ExrulePolicy) -> Compat {
        self.exrule = p;
        self
    }
    /// The DST-gap policy (ADR-0005).
    pub const fn with_gap(mut self, gap: GapPolicy) -> Compat {
        self.gap = gap;
        self
    }
    /// How more than one RRULE is treated (ADR-0038).
    pub const fn with_multiple_rrules(mut self, m: MultipleRrules) -> Compat {
        self.multiple_rrules = m;
        self
    }
    /// What the parser does with an empty rule part (ADR-0029).
    pub const fn with_empty_parts(mut self, p: EmptyPartsPolicy) -> Compat {
        self.empty_parts = p;
        self
    }
    /// How FREQ=YEARLY with BYWEEKNO counts its periods (ADR-0023).
    pub const fn with_week(mut self, p: WeekPolicy) -> Compat {
        self.week = p;
        self
    }
    /// Read `SKIP` in a rule without `RSCALE` as `RSCALE=GREGORIAN`
    /// (RFC 8984 §4.3.3: `rscale` defaults to `"gregorian"`). Off by
    /// default: RFC 7529 §4 says SKIP "MUST NOT be present unless RSCALE
    /// is present". The parsed rule then has `RSCALE=GREGORIAN` and prints
    /// it.
    pub const fn with_rscale_skip_without_rscale(mut self, on: bool) -> Compat {
        self.rscale_skip_without_rscale = on;
        self
    }

    pub const fn dtstart(&self) -> DtstartPolicy {
        self.dtstart
    }
    pub const fn inference(&self) -> InferencePolicy {
        self.inference
    }
    pub const fn leap_second(&self) -> LeapSecondPolicy {
        self.leap_second
    }
    pub const fn until(&self) -> UntilPolicy {
        self.until
    }
    pub const fn exrule(&self) -> ExrulePolicy {
        self.exrule
    }
    pub const fn gap(&self) -> GapPolicy {
        self.gap
    }
    pub const fn multiple_rrules(&self) -> MultipleRrules {
        self.multiple_rrules
    }
    pub const fn empty_parts(&self) -> EmptyPartsPolicy {
        self.empty_parts
    }
    pub const fn week(&self) -> WeekPolicy {
        self.week
    }
    pub const fn rscale_skip_without_rscale(&self) -> bool {
        self.rscale_skip_without_rscale
    }
}

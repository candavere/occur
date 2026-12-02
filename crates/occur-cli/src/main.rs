// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! `occur`: expand an iCalendar recurrence set from the command line.
//!
//! Input is content lines (DTSTART, RRULE, RDATE, EXDATE, VTIMEZONE
//! blocks) from `--file`, standard input, positional arguments, or the
//! `--dtstart` / `--rrule` / `--rdate` / `--exdate` options. Output is one instance per line,
//! written as each instance is produced (ADR-0052): a failure after some
//! instances leaves those on standard output and reports the error on
//! standard error. Reaching the end of the supported range is not an
//! error; it is reported on standard error after the instances, with
//! exit status 0.
//!
//! Exit status: 0 success; 1 `--nth` found no such instance; 2 an error
//! in the input or the options; 3 the step budget ran out before the
//! answer (ADR-0063; raise it with `--step-budget`); 4 an internal error.

use occur::codec::{jcal, xcal};
use occur::value::{Kind, parse_dtstart};
use occur::{
    EndReason, GapPolicy, MultipleRrules, Nth, Options, Override, Range, RecurrenceSet, Stamp,
    Strategy,
};
use std::io::{BufWriter, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "usage: occur [INPUT] [MODE] [OPTIONS]

input (content lines; default: standard input):
  LINE ...               content lines as arguments, e.g. 'RRULE:FREQ=DAILY'
  --file PATH            read content lines from PATH
  --dtstart VALUE        e.g. 'TZID=America/New_York:20250307T023000'
  --rrule VALUE          e.g. 'FREQ=DAILY;COUNT=5' (repeatable with --union)
  --rdate VALUE          e.g. '20250310T090000' (repeatable)
  --exdate VALUE         (repeatable)
  --override RID=START[;THISANDFUTURE]
                         reschedule an instance (RECURRENCE-ID values)

mode (default: list):
  --between START END    instances in [START, END)
  --contains T           print true/false
  --nth N                the Nth instance (0-based)
  --rev                  descending order (bounded sets; with --before T any set)
  --before T             with --rev: instances before T
  --to-jcal RRULE | --from-jcal JSON | --to-xcal RRULE | --from-xcal XML

options:
  --limit N              at most N instances (default 20; 0 = no limit)
  --strategy cursor|oracle   (oracle needs --horizon)
  --horizon DATETIME     last civil time the oracle visits (e.g. 20300101T000000)
  --gap shift|skip       DST-gap policy (default shift, RFC 5545 erratum 4271)
  --union                allow several RRULEs (their union; not RFC 5545)
  --step-budget N        most periods one query may visit (default 2000000)
  --version              print the version and the bundled tzdb version

exit status: 0 success (including a set that ends at the supported range,
noted on stderr); 1 --nth found no such instance; 2 usage or parse error;
3 step budget exceeded (raise it with --step-budget); 4 internal error
(3 meant an internal error before 0.1.0, round 7)
";

/// Set when a library call stopped at the step budget (ADR-0063), so that
/// `main` exits with status 3 rather than 2.
static BUDGET_EXCEEDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A library error as the message `run` reports.
fn lib(e: occur::Error) -> String {
    if matches!(e, occur::Error::StepBudgetExceeded { .. }) {
        BUDGET_EXCEEDED.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    e.to_string()
}

/// How `run` ended without an I/O-level failure.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    Done,
    /// `--nth` has no such instance (exit 1).
    NotFound,
}

fn main() -> ExitCode {
    let args = std::env::args().skip(1).collect();
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = BufWriter::new(stdout.lock());
    let mut err = stderr.lock();
    // The FFI-style catch is a last line of defence only; values already
    // produced are flushed before the error is reported (ADR-0052).
    let r = catch_unwind(AssertUnwindSafe(|| run(args, &mut out, &mut err)));
    let flushed = out.flush();
    let code = match r {
        Ok(Ok(Outcome::Done)) => ExitCode::SUCCESS,
        Ok(Ok(Outcome::NotFound)) => ExitCode::from(1),
        Ok(Err(e)) => {
            let _ = writeln!(err, "occur: {e}");
            if BUDGET_EXCEEDED.load(std::sync::atomic::Ordering::Relaxed) {
                ExitCode::from(3)
            } else {
                ExitCode::from(2)
            }
        }
        Err(_) => {
            let _ = writeln!(err, "occur: internal error (please report it)");
            ExitCode::from(4)
        }
    };
    if let Err(e) = flushed {
        let _ = writeln!(err, "occur: {e}");
        return ExitCode::from(2);
    }
    code
}

/// The stderr note for a set that ended at the supported range.
fn range_note(set: &RecurrenceSet) -> String {
    // ADR-0059: an RSCALE calendar can end before 9999-12-31 (Hebrew in 6239,
    // Ethiopic Amete Alem in 4507, Buddhist in 9456); the note names the
    // range end the set actually has.
    if let Ok(Some(day)) = set.calendar_range_end() {
        let limit = match set.dtstart().kind() {
            Kind::Date => day.to_string(),
            Kind::Zoned(_) => format!("{day}, the last day the RRULE's calendar supports"),
            _ => format!("{day}T23:59:59"),
        };
        return format!("stopped at the end of the supported range ({limit})");
    }
    let limit = match set.dtstart().kind() {
        Kind::Zoned(_) => "9999-12-30T22:00:00Z, the last supported instant",
        Kind::Date => "9999-12-31",
        _ => "9999-12-31T23:59:59",
    };
    format!("stopped at the end of the supported range ({limit})")
}

fn stamp(s: &str, set: &RecurrenceSet) -> Result<Stamp, String> {
    // Accept `TZID=..:value`, `VALUE=DATE:value` or a bare value, parsed
    // like a DTSTART, then checked by the set against its kind.
    let _ = set;
    parse_dtstart(s).map_err(|e| e.to_string())
}

fn run(args: Vec<String>, out: &mut dyn Write, err: &mut dyn Write) -> Result<Outcome, String> {
    let io = |e: std::io::Error| e.to_string();
    let mut lines: Vec<String> = Vec::new();
    let mut file = None;
    let mut mode = "list".to_string();
    let mut mode_args: Vec<String> = Vec::new();
    let mut limit = 20usize;
    let mut strategy = Strategy::Cursor;
    let mut horizon = None;
    let mut gap = GapPolicy::Shift;
    let mut union = false;
    let mut before = None;
    let mut overrides = Vec::new();
    let mut step_budget = occur::DEFAULT_STEP_BUDGET;
    let mut it = args.into_iter();
    let need = |it: &mut std::vec::IntoIter<String>, f: &str| {
        it.next()
            .ok_or_else(|| format!("{f} needs a value\n\n{USAGE}"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                out.write_all(USAGE.as_bytes()).map_err(io)?;
                return Ok(Outcome::Done);
            }
            "--version" => {
                writeln!(
                    out,
                    "occur {} (tzdb {})",
                    env!("CARGO_PKG_VERSION"),
                    occur::tzdb_version()
                )
                .map_err(io)?;
                return Ok(Outcome::Done);
            }
            "--file" => file = Some(need(&mut it, &a)?),
            "--dtstart" => lines.push(format!("DTSTART{}", prefix(&need(&mut it, &a)?))),
            "--rrule" => lines.push(format!("RRULE:{}", need(&mut it, &a)?)),
            "--rdate" => lines.push(format!("RDATE{}", prefix(&need(&mut it, &a)?))),
            "--exdate" => lines.push(format!("EXDATE{}", prefix(&need(&mut it, &a)?))),
            "--override" => overrides.push(need(&mut it, &a)?),
            "--between" => {
                mode = a.clone();
                mode_args = vec![need(&mut it, &a)?, need(&mut it, &a)?];
            }
            "--contains" | "--nth" | "--to-jcal" | "--from-jcal" | "--to-xcal" | "--from-xcal" => {
                mode = a.clone();
                mode_args = vec![need(&mut it, &a)?];
            }
            "--rev" => mode = a.clone(),
            "--before" => before = Some(need(&mut it, &a)?),
            "--limit" => {
                limit = need(&mut it, &a)?
                    .parse()
                    .map_err(|_| "--limit needs a number")?
            }
            "--strategy" => {
                strategy = match need(&mut it, &a)?.as_str() {
                    "cursor" => Strategy::Cursor,
                    "oracle" => Strategy::Oracle,
                    s => return Err(format!("unknown strategy '{s}'")),
                }
            }
            "--horizon" => horizon = Some(need(&mut it, &a)?),
            "--gap" => {
                gap = match need(&mut it, &a)?.as_str() {
                    "shift" => GapPolicy::Shift,
                    "skip" => GapPolicy::Skip,
                    s => return Err(format!("unknown gap policy '{s}'")),
                }
            }
            "--union" => union = true,
            "--step-budget" => {
                step_budget = need(&mut it, &a)?
                    .parse()
                    .map_err(|_| "--step-budget needs a number")?
            }
            // A positional argument is a content line (round 7, B1).
            line if !line.starts_with('-') => lines.push(line.to_string()),
            other => return Err(format!("unknown argument '{other}'\n\n{USAGE}")),
        }
    }
    // Codec modes need no recurrence set.
    // INVARIANT: every mode that reads `mode_args[i]` set exactly that many
    // values when it was parsed above.
    let codec = match mode.as_str() {
        "--to-jcal" => Some(jcal::to_jcal(&mode_args[0])),
        "--from-jcal" => Some(jcal::from_jcal(&mode_args[0])),
        "--to-xcal" => Some(xcal::to_xcal(&mode_args[0])),
        "--from-xcal" => Some(xcal::from_xcal(&mode_args[0])),
        _ => None,
    };
    if let Some(r) = codec {
        writeln!(out, "{}", r.map_err(|e| e.to_string())?).map_err(io)?;
        return Ok(Outcome::Done);
    }
    let mut text = lines.join("\n");
    if let Some(f) = file {
        text = std::fs::read_to_string(&f).map_err(|e| format!("{f}: {e}"))? + "\n" + &text;
    } else if lines.is_empty() {
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| e.to_string())?;
    }
    let opts = Options::default()
        .with_calendars(Arc::new(occur_icu::IcuCalendars))
        .with_gap(gap)
        .with_multiple_rrules(if union {
            MultipleRrules::Union
        } else {
            MultipleRrules::Reject
        })
        .with_step_budget(step_budget);
    let mut set = RecurrenceSet::parse_with(&text, &opts).map_err(lib)?;
    for o in overrides {
        let (rid, rest) = o.split_once('=').ok_or("--override needs RID=START")?;
        let (start, range) = match rest.split_once(';') {
            Some((s, r)) if r.eq_ignore_ascii_case("THISANDFUTURE") => (s, Range::ThisAndFuture),
            Some((_, r)) => return Err(format!("unknown override range '{r}'")),
            None => (rest, Range::ThisInstance),
        };
        let ov = Override {
            recurrence_id: stamp(rid, &set)?,
            start: stamp(start, &set)?,
            range,
        };
        set = set.with_override(ov).map_err(lib)?;
    }
    let lim = if limit == 0 { usize::MAX } else { limit };
    let mut push = |o: &occur::Occurrence| writeln!(out, "{o}").map_err(io);
    match mode.as_str() {
        "list" => match strategy {
            Strategy::Oracle => {
                let h = horizon.ok_or("--strategy oracle needs --horizon")?;
                let h = match parse_dtstart(&h).map_err(|e| e.to_string())? {
                    Stamp::Floating(dt) | Stamp::Utc(dt) | Stamp::Zoned(dt, _) => dt,
                    Stamp::Date(d) => occur::civil::DateTime::midnight(d),
                    _ => return Err("--horizon: unsupported value".to_string()),
                };
                for o in set.expand(Strategy::Oracle, h, lim).map_err(lib)? {
                    push(&o)?;
                }
            }
            // Strategy is #[non_exhaustive]; the cursor is the default.
            _ => {
                let mut it = set.iter().map_err(lib)?;
                for o in it.by_ref().take(lim) {
                    push(&o)?;
                }
                if it.end_reason() == Some(EndReason::RangeEnd) {
                    writeln!(err, "occur: {}", range_note(&set)).map_err(io)?;
                }
            }
        },
        "--between" => {
            let (a, b) = (stamp(&mode_args[0], &set)?, stamp(&mode_args[1], &set)?);
            for o in set.between(&a, &b).map_err(lib)?.iter().take(lim) {
                push(o)?;
            }
        }
        "--contains" => {
            let t = stamp(&mode_args[0], &set)?;
            let c = set.contains(&t).map_err(lib)?;
            writeln!(out, "{c}").map_err(io)?;
        }
        "--nth" => {
            // B7: parsed as u64 and passed on unnarrowed.
            let n: u64 = mode_args[0].parse().map_err(|_| "--nth needs a number")?;
            match set.nth_or_end(n).map_err(lib)? {
                Nth::Instance(o) => push(&o)?,
                Nth::End(why) => {
                    let because = match why {
                        EndReason::RangeEnd => range_note(&set),
                        EndReason::Count => "COUNT ends it first".to_string(),
                        EndReason::Until => "UNTIL ends it first".to_string(),
                        EndReason::EmptySpan => "no later period can match".to_string(),
                        _ => "it has fewer instances".to_string(),
                    };
                    writeln!(err, "occur: the set has no instance {n}: {because}").map_err(io)?;
                    return Ok(Outcome::NotFound);
                }
                Nth::Beyond { bound } => {
                    writeln!(
                        err,
                        "occur: the set has no instance {n}: its COUNT allows at most {bound}"
                    )
                    .map_err(io)?;
                    return Ok(Outcome::NotFound);
                }
                _ => return Ok(Outcome::NotFound),
            }
        }
        "--rev" => {
            let it = match before {
                Some(t) => set.iter_rev_from(&stamp(&t, &set)?),
                None => set.iter_rev(),
            }
            .map_err(lib)?;
            for o in it.take(lim) {
                push(&o)?;
            }
        }
        // INVARIANT: `mode` is only ever set to one of the arms above.
        _ => unreachable!(),
    }
    Ok(Outcome::Done)
}

/// `TZID=X:v` -> `;TZID=X:v`; `v` -> `:v`.
fn prefix(v: &str) -> String {
    if v.contains(':') {
        format!(";{v}")
    } else {
        format!(":{v}")
    }
}

#[cfg(test)]
mod tests {
    use super::{Outcome, run};

    /// (outcome, stdout, stderr)
    fn full(args: &[&str]) -> (Result<Outcome, String>, String, String) {
        let (mut o, mut e) = (Vec::new(), Vec::new());
        let r = run(args.iter().map(|s| s.to_string()).collect(), &mut o, &mut e);
        (
            r,
            String::from_utf8(o).unwrap(),
            String::from_utf8(e).unwrap(),
        )
    }

    fn r(args: &[&str]) -> String {
        let (res, out, _) = full(args);
        assert_eq!(res, Ok(Outcome::Done));
        out
    }

    #[test]
    fn range_end_is_noted_on_stderr_and_is_not_an_error() {
        // ADR-0052: all instances that fit, then a note; exit status 0.
        let (res, out, err) = full(&["--dtstart", "99991230T090000", "--rrule", "FREQ=DAILY"]);
        assert_eq!(res, Ok(Outcome::Done));
        assert_eq!(out, "9999-12-30T09:00:00\n9999-12-31T09:00:00\n");
        assert_eq!(
            err,
            "occur: stopped at the end of the supported range (9999-12-31T23:59:59)\n"
        );
        // A limit that cuts the list first prints no note.
        let (_, _, err) = full(&[
            "--dtstart",
            "99991230T090000",
            "--rrule",
            "FREQ=DAILY",
            "--limit",
            "1",
        ]);
        assert_eq!(err, "");
        // COUNT met inside the range is not a range end.
        let (_, _, err) = full(&[
            "--dtstart",
            "99991230T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=2",
        ]);
        assert_eq!(err, "");
    }

    #[test]
    fn nth_past_the_range_says_so() {
        let (res, out, err) = full(&[
            "--dtstart",
            "20260101T090000",
            "--rrule",
            "FREQ=YEARLY",
            "--nth",
            "7974",
        ]);
        // Instances 0..=7973 are 2026..=9999.
        assert_eq!(
            r(&[
                "--dtstart",
                "20260101T090000",
                "--rrule",
                "FREQ=YEARLY",
                "--nth",
                "7973"
            ]),
            "9999-01-01T09:00:00\n"
        );
        assert_eq!(res, Ok(Outcome::NotFound));
        assert_eq!(out, "");
        assert_eq!(
            err,
            "occur: the set has no instance 7974: stopped at the end of the supported range \
             (9999-12-31T23:59:59)\n"
        );
        let (res, _, err) = full(&[
            "--dtstart",
            "20260101T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=2",
            "--nth",
            "5",
        ]);
        assert_eq!(res, Ok(Outcome::NotFound));
        assert!(err.ends_with("COUNT ends it first\n"), "{err}");
    }

    /// S1: the range note names the calendar's own range end. Before the
    /// fix every note said 9999-12-31.
    #[test]
    fn range_note_uses_the_calendars_range_end() {
        for (dtstart, rule, limit) in [
            (
                "VALUE=DATE:20260101",
                "RSCALE=HEBREW;FREQ=YEARLY",
                "6239-09-25",
            ),
            (
                "VALUE=DATE:20260101",
                "RSCALE=ETHIOAA;FREQ=YEARLY",
                "4507-09-30",
            ),
            (
                "20260101T090000",
                "RSCALE=BUDDHIST;FREQ=YEARLY",
                "9456-12-31T23:59:59",
            ),
            (
                "VALUE=DATE:20260101",
                "RSCALE=GREGORIAN;FREQ=YEARLY",
                "9999-12-31",
            ),
        ] {
            let (res, _, err) = full(&["--dtstart", dtstart, "--rrule", rule, "--limit", "0"]);
            assert_eq!(res, Ok(Outcome::Done), "{rule}");
            assert_eq!(
                err,
                format!("occur: stopped at the end of the supported range ({limit})\n"),
                "{rule}"
            );
        }
    }

    /// F2: huge --nth values report the range end (exit 1); before the fix
    /// the first panicked and the second printed year -1935656659.
    #[test]
    fn huge_nth_is_not_found() {
        for (rule, n) in [
            ("FREQ=WEEKLY;BYDAY=MO,WE", "18446744073709551614"),
            ("FREQ=DAILY", "5567833553318"),
            ("FREQ=SECONDLY", "9223372036854775808"),
        ] {
            let (res, out, err) =
                full(&["--dtstart", "20260101T090000", "--rrule", rule, "--nth", n]);
            assert_eq!(res, Ok(Outcome::NotFound), "{rule}");
            assert_eq!(out, "");
            assert_eq!(
                err,
                format!(
                    "occur: the set has no instance {n}: stopped at the end of the supported \
                     range (9999-12-31T23:59:59)\n"
                )
            );
        }
    }

    #[test]
    fn version_names_the_tzdb() {
        let v = r(&["--version"]);
        assert!(
            v.contains(&format!("tzdb {}", occur::tzdb_version())),
            "{v}"
        );
    }

    #[test]
    fn list_both_strategies() {
        let base = [
            "--dtstart",
            "TZID=America/New_York:20250307T023000",
            "--rrule",
            "FREQ=DAILY;COUNT=5",
        ];
        let a = r(&base);
        let mut o = base.to_vec();
        o.extend(["--strategy", "oracle", "--horizon", "20250401T000000"]);
        assert_eq!(a, r(&o));
        assert_eq!(
            a.lines().nth(2),
            Some("2025-03-09T03:30:00-04:00[America/New_York]")
        );
    }

    #[test]
    fn modes() {
        let base = [
            "--dtstart",
            "20250101T090000",
            "--rrule",
            "FREQ=DAILY;COUNT=5",
        ];
        let with = |extra: &[&str]| {
            let mut v = base.to_vec();
            v.extend_from_slice(extra);
            r(&v)
        };
        assert_eq!(with(&["--nth", "2"]), "2025-01-03T09:00:00\n");
        assert_eq!(with(&["--contains", "20250104T090000"]), "true\n");
        assert_eq!(
            with(&["--between", "20250102T000000", "20250104T000000"])
                .lines()
                .count(),
            2
        );
        assert_eq!(with(&["--rev"]).lines().next(), Some("2025-01-05T09:00:00"));
        assert_eq!(
            r(&["--to-jcal", "FREQ=YEARLY;BYMONTH=10"]),
            "{\"freq\":\"YEARLY\",\"bymonth\":10}\n"
        );
    }

    #[test]
    fn rscale_through_icu() {
        let out = r(&[
            "--dtstart",
            "VALUE=DATE:20130210",
            "--rrule",
            "RSCALE=CHINESE;FREQ=YEARLY;COUNT=2",
        ]);
        assert_eq!(out, "2013-02-10\n2014-01-31\n");
    }
}

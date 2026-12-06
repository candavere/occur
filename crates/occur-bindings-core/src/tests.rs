// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Unit tests of the shared binding layer.

use super::*;

fn daily(extra: &str) -> Set {
    Set::parse(
        &format!("DTSTART:20260105T090000\nRRULE:FREQ=DAILY{extra}"),
        &BindingOptions::new(),
    )
    .unwrap()
}

fn texts(v: &[Value]) -> Vec<String> {
    v.iter().map(Value::to_string).collect()
}

fn civil(y: i32, m: u8, d: u8, h: u8) -> i64 {
    DateTime::new(Date::new(y, m, d).unwrap(), h, 0, 0)
        .unwrap()
        .civil_seconds()
}

#[test]
fn threads_can_share_and_move_everything() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Set>();
    send_sync::<Values>();
    send_sync::<RevValues>();
    send_sync::<Instances>();
    send_sync::<BindingError>();
}

#[test]
fn options_default_to_the_collection_limit() {
    let o = BindingOptions::new();
    assert_eq!(o.limit(), DEFAULT_COLLECTION_LIMIT);
    assert_eq!(o.limit(), 100_000);
    assert_eq!(o.compat(), "strict");
    let s = daily(";COUNT=3");
    assert_eq!(s.limit(), DEFAULT_COLLECTION_LIMIT);
    assert_eq!(s.step_budget(), DEFAULT_STEP_BUDGET);
}

#[test]
fn compat_and_gap_by_name() {
    let o = BindingOptions::new().with_compat("Rust_RRule").unwrap();
    assert_eq!(o.compat(), "rust-rrule");
    assert_eq!(o.to_options().compat(), Compat::rust_rrule());
    let e = BindingOptions::new().with_compat("nope").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Usage);
    assert!(e.message().contains("strict, libical, dateutil"));
    let e = BindingOptions::new().with_gap("later").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Usage);
    // The gap policy applies on top of the preset, as `--gap` does.
    let o = BindingOptions::new()
        .with_compat("dateutil")
        .unwrap()
        .with_gap("skip")
        .unwrap();
    assert_eq!(o.to_options().gap(), GapPolicy::Skip);
    assert_eq!(
        o.to_options().compat().dtstart(),
        Compat::dateutil().dtstart()
    );
    for n in compat_names() {
        assert!(BindingOptions::new().with_compat(n).is_ok(), "{n}");
    }
}

#[test]
fn step_budget_and_unknown_properties() {
    let o = BindingOptions::new().with_step_budget(5);
    let s = Set::parse(
        "DTSTART:20260105T090000\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
        &o,
    )
    .unwrap();
    assert_eq!(s.step_budget(), 5);
    let e = s.nth(3).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::StepBudgetExceeded);
    let text = "DTSTART:20260105T090000\nX-FOO:1\nRRULE:FREQ=DAILY;COUNT=1";
    assert!(Set::parse(text, &BindingOptions::new()).is_err());
    let s = Set::parse(text, &BindingOptions::new().with_ignore_unknown(true)).unwrap();
    assert_eq!(s.iter().unwrap().count(), 1);
}

#[test]
fn errors_are_one_line_with_details() {
    let e = Set::from_rule(
        "FREQ=DAILY;;COUNT=3",
        "20260105T090000",
        &BindingOptions::new(),
    )
    .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Rule);
    assert_eq!(
        e.message(),
        "invalid RRULE: empty part (two semicolons in a row?)"
    );
    assert!(!e.message().contains('\n'));
    let d = e.details();
    assert_eq!(d.property.as_deref(), Some("RRULE"));
    assert_eq!(d.position, Some(2));
    assert_eq!(d.rfc.as_deref(), Some("RFC 5545 §3.3.10"));
    assert!(!d.message.is_empty());
    let e = daily("").iter_rev().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Unbounded);
    assert_eq!(e.kind().as_str(), "unbounded");
    assert!(!e.details().message.is_empty());
}

#[test]
fn from_rule_mirrors_layer_1() {
    for (rule, start) in [
        (
            "FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4",
            "TZID=Europe/Berlin:20260105T090000",
        ),
        (
            "FREQ=DAILY;COUNT=4",
            "TZID=America/New_York:20260307T023000",
        ),
        (
            "RRULE:FREQ=MONTHLY;BYMONTHDAY=-1;COUNT=3",
            "VALUE=DATE:20260131",
        ),
        ("FREQ=HOURLY;COUNT=3", "20260105T090000Z"),
        ("FREQ=YEARLY;COUNT=2", "DTSTART:20260105T090000"),
    ] {
        let want: Vec<String> = occur::parse(rule, start)
            .unwrap()
            .map(|o| o.to_string())
            .collect();
        let s = Set::from_rule(rule, start, &BindingOptions::new()).unwrap();
        let got: Vec<String> = s.iter().unwrap().map(|v| v.to_string()).collect();
        assert_eq!(got, want, "{rule} {start}");
    }
    let e = Set::from_rule(
        "FREQ=DAILY\nCOUNT=2",
        "20260105T090000",
        &BindingOptions::new(),
    )
    .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Rule);
    assert_eq!(
        e,
        BindingError::from(
            occur::parse("FREQ=DAILY\nCOUNT=2", "20260105T090000")
                .err()
                .unwrap()
        )
    );
    let e = Set::from_rule("FREQ=DAILY", "", &BindingOptions::new()).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Value);
}

#[test]
fn values_carry_kind_offset_and_zone() {
    let s = Set::from_rule(
        "FREQ=DAILY;COUNT=3",
        "TZID=America/New_York:20260307T023000",
        &BindingOptions::new(),
    )
    .unwrap();
    assert_eq!(s.kind(), ValueKind::Zoned);
    let v: Vec<Value> = s.iter().unwrap().collect();
    assert_eq!(v[0].offset, Some(-5 * 3600));
    // 8 March 02:30 does not exist; shifted to 03:30 EDT (ADR-0005).
    assert_eq!(
        (v[1].hour, v[1].minute, v[1].offset),
        (3, 30, Some(-4 * 3600))
    );
    assert_eq!(v[1].zone.as_deref(), Some("America/New_York"));
    assert_eq!(v[1].kind.as_str(), "zoned");
    let skip = BindingOptions::new().with_gap("skip").unwrap();
    let s = Set::from_rule(
        "FREQ=DAILY;COUNT=3",
        "TZID=America/New_York:20260307T023000",
        &skip,
    )
    .unwrap();
    let days: Vec<u8> = s.iter().unwrap().map(|v| v.day).collect();
    assert_eq!(days, [7, 9, 10]);
    let d = Set::from_rule(
        "FREQ=DAILY;COUNT=1",
        "VALUE=DATE:20260105",
        &BindingOptions::new(),
    )
    .unwrap();
    let v = d.iter().unwrap().next().unwrap();
    assert_eq!(
        (v.kind, v.offset, v.to_string().as_str()),
        (ValueKind::Date, None, "2026-01-05")
    );
}

#[test]
fn after_and_before_follow_dateutil() {
    let s = daily("");
    let at = civil(2026, 1, 7, 9);
    assert_eq!(
        s.after(at, false).unwrap().unwrap().to_string(),
        "2026-01-08T09:00:00"
    );
    assert_eq!(
        s.after(at, true).unwrap().unwrap().to_string(),
        "2026-01-07T09:00:00"
    );
    assert_eq!(
        s.before(at, false).unwrap().unwrap().to_string(),
        "2026-01-06T09:00:00"
    );
    assert_eq!(
        s.before(at, true).unwrap().unwrap().to_string(),
        "2026-01-07T09:00:00"
    );
    // Nothing before DTSTART, nothing after the end of a bounded set.
    assert_eq!(s.before(civil(2026, 1, 5, 9), false).unwrap(), None);
    let c = daily(";COUNT=3");
    assert_eq!(c.after(civil(2026, 1, 7, 9), false).unwrap(), None);
    assert_eq!(
        c.before(civil(2030, 1, 1, 0), false).unwrap().unwrap().day,
        7
    );
    // Far ends of the range.
    assert_eq!(s.after(i64::MAX, true).unwrap(), None);
    assert_eq!(s.before(i64::MIN, true).unwrap(), None);
    assert!(s.before(i64::MAX, false).unwrap().is_some());
}

#[test]
fn before_on_dates_and_zones() {
    let d = Set::from_rule("FREQ=DAILY", "VALUE=DATE:20260105", &BindingOptions::new()).unwrap();
    let k = civil(2026, 1, 7, 0);
    assert_eq!(
        d.before(k, true).unwrap().unwrap().to_string(),
        "2026-01-07"
    );
    assert_eq!(
        d.before(k, false).unwrap().unwrap().to_string(),
        "2026-01-06"
    );
    assert_eq!(
        d.before(k + 3600, false).unwrap().unwrap().to_string(),
        "2026-01-07"
    );
    let z = Set::from_rule(
        "FREQ=DAILY",
        "TZID=Europe/Berlin:20260105T090000",
        &BindingOptions::new(),
    )
    .unwrap();
    let first = z.iter().unwrap().next().unwrap();
    assert_eq!(z.before(first.key, true).unwrap().unwrap(), first);
    assert_eq!(z.before(first.key, false).unwrap(), None);
    assert_eq!(z.after(first.key - 1, false).unwrap().unwrap(), first);
}

#[test]
fn between_is_exclusive_or_inclusive() {
    let s = daily("");
    let (lo, hi) = (civil(2026, 1, 6, 9), civil(2026, 1, 9, 9));
    let ex = s.between(lo, hi, false).unwrap();
    assert_eq!(
        texts(&ex.values),
        ["2026-01-07T09:00:00", "2026-01-08T09:00:00"]
    );
    assert!(!ex.truncated);
    let inc = s.between(lo, hi, true).unwrap();
    assert_eq!(inc.values.len(), 4);
    let half = s.between_half_open(lo, hi).unwrap();
    assert_eq!(half.values.len(), 3);
    assert!(s.between(hi, lo, true).unwrap().values.is_empty());
}

#[test]
fn collecting_calls_stop_at_the_limit() {
    let o = BindingOptions::new().with_limit(3);
    let s = Set::parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY", &o).unwrap();
    let c = s
        .between(civil(2026, 1, 1, 0), civil(2027, 1, 1, 0), true)
        .unwrap();
    assert_eq!(c.values.len(), 3);
    assert!(c.truncated);
    let e = c.into_result(3).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::LimitExceeded);
    assert!(e.message().contains("more than 3 instances"));
    // Exactly the limit is not a cut.
    let c = s
        .between(civil(2026, 1, 5, 9), civil(2026, 1, 7, 9), true)
        .unwrap();
    assert_eq!((c.values.len(), c.truncated), (3, false));
    let r = Set::parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=5", &o).unwrap();
    let c = r.collect_rev().unwrap();
    assert_eq!((c.values.len(), c.truncated), (3, true));
    assert_eq!(c.values[0].day, 9);
}

#[test]
fn default_limit_applies_to_between() {
    // DEFAULT_COLLECTION_LIMIT (100,000) with no option given: a
    // SECONDLY rule over two days has 172,800 instances.
    let s = Set::parse(
        "DTSTART:20260105T000000Z\nRRULE:FREQ=SECONDLY",
        &BindingOptions::new(),
    )
    .unwrap();
    let lo = s.dtstart().unwrap().key;
    let c = s.between_half_open(lo, lo + 2 * 86_400).unwrap();
    assert_eq!(c.values.len(), DEFAULT_COLLECTION_LIMIT);
    assert!(c.truncated);
}

#[test]
fn nth_or_end_and_iteration() {
    let s = daily(";COUNT=3");
    assert!(matches!(s.nth_or_end(2).unwrap(), NthOrEnd::Instance(v) if v.day == 7));
    // The closed form knows COUNT ends the set; a COUNT rule without one
    // answers Beyond (ADR-0063).
    assert_eq!(s.nth_or_end(3).unwrap(), NthOrEnd::End("count"));
    let b = Set::parse(
        "DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3\nRDATE:20260101T090000",
        &BindingOptions::new(),
    )
    .unwrap();
    assert!(matches!(
        b.nth_or_end(9).unwrap(),
        NthOrEnd::Beyond(4) | NthOrEnd::End(_)
    ));
    let u = daily(";UNTIL=20260107T090000");
    assert_eq!(u.nth_or_end(5).unwrap(), NthOrEnd::End("until"));
    assert_eq!(s.end_reason().unwrap(), "count");
    let mut it = s.iter().unwrap();
    assert_eq!(it.take_batch(2).len(), 2);
    assert_eq!(it.take_batch(5).len(), 1);
    assert_eq!(it.end_reason(), Some("count"));
    let rev: Vec<u8> = s.iter_rev().unwrap().map(|v| v.day).collect();
    assert_eq!(rev, [7, 6, 5]);
    assert_eq!(s.nth(0).unwrap().unwrap().day, 5);
    assert!(s.contains(civil(2026, 1, 6, 9)).unwrap());
    assert!(!s.contains(civil(2026, 1, 6, 10)).unwrap());
}

#[test]
fn overrides_and_instances() {
    let s = daily(";COUNT=3")
        .with_override("20260106T090000", Some("20260106T150000"), false)
        .unwrap()
        .with_override("20260107T090000", None, false)
        .unwrap();
    let o = s.overrides().unwrap();
    assert_eq!(o.len(), 2);
    assert_eq!(o[0].recurrence_id.to_string(), "2026-01-06T09:00:00");
    assert_eq!(o[0].start.as_ref().unwrap().hour, 15);
    assert!(!o[0].this_and_future);
    assert_eq!(o[1].start, None);
    let i: Vec<Instance> = s.instances().unwrap().collect();
    assert_eq!(i.len(), 2);
    assert_eq!(i[1].start.hour, 15);
    assert_eq!(i[1].recurrence_id.hour, 9);
    let e = daily("").with_override("TZID=Europe/Berlin:20260106T090000", None, false);
    assert_eq!(e.unwrap_err().kind(), ErrorKind::Value);
}

#[test]
fn text_codecs_and_lines() {
    let s = daily(";INTERVAL=2;COUNT=10");
    assert_eq!(
        s.to_text(),
        [Rule::parse("FREQ=DAILY;INTERVAL=2;COUNT=10")
            .unwrap()
            .to_text()]
    );
    assert_eq!(
        rule_to_text("FREQ=DAILY;INTERVAL=2;COUNT=10").unwrap(),
        s.to_text()[0]
    );
    assert_eq!(
        s.to_ics_lines().unwrap(),
        [
            "DTSTART:20260105T090000",
            "RRULE:FREQ=DAILY;COUNT=10;INTERVAL=2"
        ]
    );
    let j = to_jcal("FREQ=WEEKLY;BYDAY=MO,WE").unwrap();
    assert_eq!(from_jcal(&j).unwrap(), "FREQ=WEEKLY;BYDAY=MO,WE");
    let x = to_xcal("FREQ=WEEKLY;BYDAY=MO,WE").unwrap();
    assert_eq!(from_xcal(&x).unwrap(), "FREQ=WEEKLY;BYDAY=MO,WE");
    assert_eq!(rule_to_text("FREQ=").unwrap_err().kind(), ErrorKind::Rule);
    assert!(!tzdb_version().is_empty());
}

#[test]
fn rscale_uses_the_icu_calendars() {
    let s = Set::parse(
        "DTSTART;VALUE=DATE:20260217\nRRULE:RSCALE=CHINESE;FREQ=YEARLY;COUNT=2",
        &BindingOptions::new(),
    )
    .unwrap();
    assert_eq!(s.iter().unwrap().count(), 2);
}

#[test]
fn between_instances_keeps_recurrence_ids_and_the_limit() {
    // End state, build step 8 (the C ABI's occur_set_between_instances).
    let s = daily(";COUNT=5");
    let plain = s
        .between_half_open(civil(2026, 1, 6, 0), civil(2026, 1, 9, 0))
        .unwrap();
    let with_ids = s
        .between_instances(civil(2026, 1, 6, 0), civil(2026, 1, 9, 0))
        .unwrap();
    assert!(!with_ids.truncated);
    let starts: Vec<Value> = with_ids.instances.iter().map(|i| i.start.clone()).collect();
    assert_eq!(starts, plain.values);
    assert!(
        with_ids
            .instances
            .iter()
            .all(|i| i.start == i.recurrence_id)
    );
    let moved = s
        .with_override("20260106T090000", Some("20260106T150000"), false)
        .unwrap();
    let c = moved
        .between_instances(civil(2026, 1, 6, 0), civil(2026, 1, 7, 0))
        .unwrap();
    assert_eq!(c.instances.len(), 1);
    assert_eq!(
        (c.instances[0].start.hour, c.instances[0].recurrence_id.hour),
        (15, 9)
    );
    assert!(
        moved
            .between_instances(civil(2026, 1, 7, 0), civil(2026, 1, 7, 0))
            .unwrap()
            .instances
            .is_empty()
    );
    let o = BindingOptions::new().with_limit(2);
    let l = Set::parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY", &o).unwrap();
    let c = l
        .between_instances(civil(2026, 1, 1, 0), civil(2026, 2, 1, 0))
        .unwrap();
    assert_eq!((c.instances.len(), c.truncated), (2, true));
    assert_eq!(
        c.into_result(2).unwrap_err().kind(),
        ErrorKind::LimitExceeded
    );
    // Date sets: a key inside a day stands for the next midnight.
    let d = Set::parse(
        "DTSTART;VALUE=DATE:20260105\nRRULE:FREQ=DAILY;COUNT=3",
        &BindingOptions::new(),
    )
    .unwrap();
    let c = d
        .between_instances(civil(2026, 1, 5, 1), civil(2026, 1, 8, 0))
        .unwrap();
    let days: Vec<u8> = c.instances.iter().map(|i| i.start.day).collect();
    assert_eq!(days, [6, 7]);
}

#[test]
fn parse_key_matches_the_instance_keys() {
    let s = Set::parse(
        "DTSTART;TZID=America/New_York:20260105T090000\nRRULE:FREQ=DAILY;COUNT=2",
        &BindingOptions::new(),
    )
    .unwrap();
    let first = s.nth(0).unwrap().unwrap();
    let v = parse_key("TZID=America/New_York:20260105T090000").unwrap();
    assert_eq!((v.key, v.kind), (first.key, ValueKind::Zoned));
    assert_eq!(parse_key("20260105T140000Z").unwrap().key, first.key);
    let d = parse_key("VALUE=DATE:19700102").unwrap();
    assert_eq!((d.key, d.kind), (86_400, ValueKind::Date));
    assert_eq!(
        parse_key("19700101T000001").unwrap().kind,
        ValueKind::Floating
    );
    assert_eq!(
        parse_key("not a date").unwrap_err().kind(),
        ErrorKind::Value
    );
}

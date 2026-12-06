// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The C ABI called through its extern "C" symbols (ADR-0041; ABI 4, end
//! state build step 8).

use occur_ffi::*;
use std::ffi::{CStr, CString, c_char};
use std::ptr::{null, null_mut};

const DAILY5: &str = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5";
const FIRST: &str = "2025-03-07T02:30:00-05:00[America/New_York]";

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

fn last_message() -> String {
    unsafe { CStr::from_ptr(occur_last_error_message()) }
        .to_str()
        .unwrap()
        .to_string()
}

fn last_kind() -> String {
    unsafe { CStr::from_ptr(occur_last_error_kind()) }
        .to_str()
        .unwrap()
        .to_string()
}

unsafe fn parse_with(text: &str, opts: *const OccurOptions) -> *mut OccurSet {
    let t = c(text);
    let mut set = null_mut();
    let rc = unsafe { occur_set_parse(t.as_ptr(), opts, &mut set) };
    assert_eq!(rc, OCCUR_OK, "{}", last_message());
    assert!(!set.is_null());
    set
}

unsafe fn parse(text: &str) -> *mut OccurSet {
    unsafe { parse_with(text, null()) }
}

unsafe fn layer1(rule: &str, start: &str, opts: *const OccurOptions) -> *mut OccurSet {
    let (r, s) = (c(rule), c(start));
    let mut set = null_mut();
    let rc = unsafe { occur_parse(r.as_ptr(), s.as_ptr(), opts, &mut set) };
    assert_eq!(rc, OCCUR_OK, "{}", last_message());
    set
}

unsafe fn iter(set: *const OccurSet) -> *mut OccurIter {
    let mut it = null_mut();
    assert_eq!(unsafe { occur_iter_new(set, &mut it) }, OCCUR_OK);
    assert!(!it.is_null());
    it
}

unsafe fn drain(it: *mut OccurIter) -> Vec<OccurInstance> {
    let mut v = Vec::new();
    let mut inst = OccurInstance::default();
    while unsafe { occur_iter_next(it, &mut inst) } == OCCUR_SOME {
        v.push(inst);
    }
    v
}

unsafe fn all(set: *const OccurSet) -> Vec<OccurInstance> {
    let it = unsafe { iter(set) };
    let v = unsafe { drain(it) };
    unsafe { occur_iter_free(it) };
    v
}

unsafe fn strings(it: *mut OccurIter) -> Vec<String> {
    let mut v = Vec::new();
    let mut buf = [0 as c_char; 128];
    while unsafe { occur_iter_next_string(it, buf.as_mut_ptr(), buf.len()) } > 0 {
        v.push(
            unsafe { CStr::from_ptr(buf.as_ptr()) }
                .to_str()
                .unwrap()
                .to_string(),
        );
    }
    v
}

#[test]
fn abi_version_is_four() {
    assert_eq!(OCCUR_ABI_VERSION, 4);
    assert_eq!(occur_abi_version(), OCCUR_ABI_VERSION);
}

#[test]
fn library_information() {
    let v = unsafe { CStr::from_ptr(occur_tzdb_version()) };
    assert_eq!(v.to_str().unwrap(), occur_bindings_core::tzdb_version());
    assert_eq!(
        occur_default_collection_limit(),
        occur_bindings_core::DEFAULT_COLLECTION_LIMIT
    );
    assert_eq!(
        occur_default_step_budget(),
        occur_bindings_core::DEFAULT_STEP_BUDGET
    );
}

#[test]
fn layer1_parse_requires_dtstart() {
    unsafe {
        let set = layer1("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "20260105T090000", null());
        let it = iter(set);
        let got = strings(it);
        occur_iter_free(it);
        assert_eq!(
            got,
            [
                "2026-01-05T09:00:00",
                "2026-01-07T09:00:00",
                "2026-01-12T09:00:00",
                "2026-01-14T09:00:00"
            ]
        );
        occur_set_free(set);
        // DTSTART is required: NULL is an error, never a default.
        let r = c("FREQ=DAILY");
        let mut set: *mut OccurSet = std::ptr::dangling_mut();
        assert_eq!(
            occur_parse(r.as_ptr(), null(), null(), &mut set),
            OCCUR_ERR_NULL
        );
        assert!(set.is_null());
        assert!(last_message().contains("DTSTART is required"));
        let empty = c("");
        assert_eq!(
            occur_parse(r.as_ptr(), empty.as_ptr(), null(), &mut set),
            OCCUR_ERR_LIBRARY
        );
        assert_eq!(last_kind(), "value");
        assert_eq!(
            occur_parse(null(), empty.as_ptr(), null(), null_mut()),
            OCCUR_ERR_NULL
        );
    }
}

#[test]
fn errors_are_one_line_with_details() {
    unsafe {
        let (r, s) = (c("FREQ=DAILY;;COUNT=3"), c("20260105T090000"));
        let mut set = null_mut();
        assert_eq!(
            occur_parse(r.as_ptr(), s.as_ptr(), null(), &mut set),
            OCCUR_ERR_LIBRARY
        );
        assert_eq!(occur_last_error_code(), OCCUR_ERR_LIBRARY);
        assert_eq!(last_kind(), "rule");
        assert_eq!(
            last_message(),
            "invalid RRULE: empty part (two semicolons in a row?)"
        );
        let prop = CStr::from_ptr(occur_last_error_property());
        assert_eq!(prop.to_str().unwrap(), "RRULE");
        assert_eq!(occur_last_error_position(), 2);
        let rfc = CStr::from_ptr(occur_last_error_rfc());
        assert!(rfc.to_str().unwrap().starts_with("RFC 5545"));
        assert!(!CStr::from_ptr(occur_last_error_detail()).is_empty());
        // Content lines without DTSTART.
        let bad = c("RRULE:FREQ=DAILY");
        assert_eq!(
            occur_set_parse(bad.as_ptr(), null(), &mut set),
            OCCUR_ERR_LIBRARY
        );
        assert!(set.is_null());
        assert!(last_message().contains("DTSTART"), "{}", last_message());
        // Not UTF-8.
        let raw = [0xffu8 as c_char, 0];
        assert_eq!(
            occur_set_parse(raw.as_ptr(), null(), &mut set),
            OCCUR_ERR_USAGE
        );
    }
}

#[test]
fn options_builder() {
    unsafe {
        let o = occur_options_new();
        assert!(!o.is_null());
        let bad = c("nope");
        assert_eq!(occur_options_set_compat(o, bad.as_ptr()), OCCUR_ERR_USAGE);
        assert_eq!(last_kind(), "usage");
        assert_eq!(occur_options_set_gap(o, bad.as_ptr()), OCCUR_ERR_USAGE);
        assert_eq!(occur_options_set_compat(o, null()), OCCUR_ERR_NULL);
        assert_eq!(
            occur_options_set_compat(null_mut(), bad.as_ptr()),
            OCCUR_ERR_NULL
        );
        let skip = c("skip");
        assert_eq!(occur_options_set_gap(o, skip.as_ptr()), OCCUR_OK);
        let strict = c("dateutil");
        assert_eq!(occur_options_set_compat(o, strict.as_ptr()), OCCUR_OK);
        assert_eq!(occur_options_set_ignore_unknown(o, 1), OCCUR_OK);
        assert_eq!(occur_options_set_limit(o, 1000), OCCUR_OK);
        assert_eq!(occur_options_set_step_budget(o, 1_000_000), OCCUR_OK);
        // Skip drops the DST-gap instance (2025-03-09 02:30 New York); it
        // does not count against COUNT.
        let days = |v: Vec<OccurInstance>| v.iter().map(|i| i.day).collect::<Vec<_>>();
        let set = parse_with(&format!("{DAILY5}\nX-FOO:1"), o);
        assert_eq!(days(all(set)), [7, 8, 10, 11, 12]);
        occur_set_free(set);
        // The options are copied: freeing them first is fine.
        let set = layer1(
            "FREQ=DAILY;COUNT=5",
            "TZID=America/New_York:20250307T023000",
            o,
        );
        occur_options_free(o);
        assert_eq!(days(all(set)), [7, 8, 10, 11, 12]);
        occur_set_free(set);
        let set = parse(DAILY5);
        assert_eq!(days(all(set)), [7, 8, 9, 10, 11]);
        occur_set_free(set);
    }
}

#[test]
fn step_budget_is_its_own_code() {
    unsafe {
        let o = occur_options_new();
        assert_eq!(occur_options_set_step_budget(o, 5), OCCUR_OK);
        let set = layer1("FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30", "20260105T090000", o);
        occur_options_free(o);
        let mut inst = OccurInstance::default();
        assert_eq!(occur_set_nth(set, 3, &mut inst), OCCUR_ERR_BUDGET);
        assert_eq!(last_kind(), "step-budget-exceeded");
        assert_eq!(occur_last_error_code(), OCCUR_ERR_BUDGET);
        occur_set_free(set);
    }
}

#[test]
fn collection_limit_is_enforced() {
    unsafe {
        let o = occur_options_new();
        assert_eq!(occur_options_set_limit(o, 3), OCCUR_OK);
        let set = layer1("FREQ=DAILY", "20260105T090000Z", o);
        occur_options_free(o);
        let mut k = OccurInstance::default();
        let start = c("20260105T090000Z");
        assert_eq!(occur_parse_key(start.as_ptr(), &mut k), OCCUR_OK);
        let lo = k.key;
        assert_eq!(
            occur_set_between(set, lo, lo + 3 * 86_400, null_mut(), 0),
            3
        );
        assert_eq!(
            occur_set_between(set, lo, lo + 4 * 86_400, null_mut(), 0),
            OCCUR_ERR_LIMIT as i64
        );
        assert_eq!(last_kind(), "limit-exceeded");
        assert!(last_message().contains("more than 3"));
        assert_eq!(
            occur_set_between_instances(set, lo, lo + 4 * 86_400, null_mut(), 0),
            OCCUR_ERR_LIMIT as i64
        );
        occur_set_free(set);
        // The default limit: DEFAULT_COLLECTION_LIMIT.
        let set = layer1("FREQ=SECONDLY", "20260105T000000Z", null());
        let mut d = OccurInstance::default();
        assert_eq!(occur_set_dtstart(set, &mut d), OCCUR_OK);
        let n = occur_default_collection_limit() as i64;
        assert_eq!(occur_set_between(set, d.key, d.key + n, null_mut(), 0), n);
        assert_eq!(
            occur_set_between(set, d.key, d.key + n + 1, null_mut(), 0),
            OCCUR_ERR_LIMIT as i64
        );
        occur_set_free(set);
    }
}

/// F2: huge indexes through the C ABI.
#[test]
fn huge_nth_is_the_range_end() {
    unsafe {
        for rule in ["FREQ=WEEKLY;BYDAY=MO,WE", "FREQ=DAILY", "FREQ=SECONDLY"] {
            let set = parse(&format!("DTSTART:20260101T090000\nRRULE:{rule}"));
            for n in [(1u64 << 63) - 1, 1 << 63, u64::MAX, 5_567_833_553_318] {
                let mut inst = OccurInstance::default();
                let mut end = 0;
                assert_eq!(
                    occur_set_nth_or_end(set, n, &mut inst, &mut end),
                    OCCUR_NONE,
                    "{rule} {n}"
                );
                assert_eq!(end, OCCUR_END_RANGE, "{rule} {n}");
                assert_eq!(occur_set_nth(set, n, &mut inst), OCCUR_NONE, "{rule} {n}");
            }
            occur_set_free(set);
        }
    }
}

#[test]
fn end_reasons() {
    unsafe {
        let set = parse(DAILY5);
        let it = iter(set);
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_NOT_YET);
        let mut inst = OccurInstance::default();
        while occur_iter_next(it, &mut inst) == OCCUR_SOME {}
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_COUNT);
        assert_eq!(occur_iter_next(it, &mut inst), OCCUR_NONE);
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_COUNT);
        occur_iter_free(it);
        assert_eq!(occur_iter_end_reason(null()), OCCUR_ERR_NULL);
        let mut end = 0;
        assert_eq!(
            occur_set_nth_or_end(set, 9, &mut inst, &mut end),
            OCCUR_NONE
        );
        assert_eq!(end, OCCUR_END_COUNT);
        assert_eq!(
            occur_set_nth_or_end(set, 9, &mut inst, null_mut()),
            OCCUR_ERR_NULL
        );
        occur_set_free(set);

        let set = parse("DTSTART:20260101T090000\nRRULE:FREQ=DAILY;UNTIL=20260103T090000");
        assert_eq!(
            occur_set_nth_or_end(set, 7, &mut inst, &mut end),
            OCCUR_NONE
        );
        assert_eq!(end, OCCUR_END_UNTIL);
        occur_set_free(set);

        let set = parse("DTSTART:99991230T000000\nRRULE:FREQ=DAILY");
        assert_eq!(all(set).len(), 2);
        let it = iter(set);
        assert_eq!(strings(it).len(), 2);
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_RANGE);
        occur_iter_free(it);
        assert_eq!(
            occur_set_nth_or_end(set, 2, &mut inst, &mut end),
            OCCUR_NONE
        );
        assert_eq!(end, OCCUR_END_RANGE);
        occur_set_free(set);

        // ADR-0063: a COUNT set whose end was not computed.
        let set = parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY;COUNT=3\nRDATE:20260101T090000");
        assert_eq!(
            occur_set_nth_or_end(set, 9, &mut inst, &mut end),
            OCCUR_NONE
        );
        assert!(end == OCCUR_END_BEYOND_COUNT || end > OCCUR_END_NOT_YET);
        occur_set_free(set);
    }
}

#[test]
fn round_trip() {
    unsafe {
        let set = parse(DAILY5);
        let v = all(set);
        assert_eq!(v.len(), 5);
        assert_eq!(v[0].kind, OCCUR_ZONED);
        // 2025-03-09 02:30 shifted to 03:30 EDT (ADR-0005).
        assert_eq!(
            (v[2].hour, v[2].minute, v[2].offset_seconds),
            (3, 30, -4 * 3600)
        );
        let it = iter(set);
        let s = strings(it);
        occur_iter_free(it);
        assert_eq!(s[0], FIRST);
        let mut out = [OccurInstance::default(); 8];
        assert_eq!(
            occur_set_between(set, v[1].key, v[4].key, out.as_mut_ptr(), out.len()),
            3
        );
        assert_eq!(out[0], v[1]);
        let mut ics = null_mut();
        assert_eq!(occur_set_to_ics(set, &mut ics), OCCUR_OK);
        let lines = CStr::from_ptr(ics).to_str().unwrap().to_string();
        occur_string_free(ics);
        assert!(lines.starts_with("DTSTART;TZID=America/New_York:20250307T023000"));
        let again = parse(&lines);
        assert_eq!(all(again), v);
        occur_set_free(again);
        occur_set_free(set);
    }
}

#[test]
fn reverse_iteration() {
    unsafe {
        let set = parse(DAILY5);
        let fwd = all(set);
        let mut it = null_mut();
        assert_eq!(occur_set_iter_rev(set, &mut it), OCCUR_OK);
        occur_set_free(set); // the iterator owns what it needs
        let mut rev = drain(it);
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_EXHAUSTED);
        occur_iter_free(it);
        rev.reverse();
        assert_eq!(rev, fwd);
        let set = parse("DTSTART:20260105T090000\nRRULE:FREQ=DAILY");
        let mut it: *mut OccurIter = std::ptr::dangling_mut();
        assert_eq!(occur_set_iter_rev(set, &mut it), OCCUR_ERR_LIBRARY);
        assert!(it.is_null());
        assert_eq!(last_kind(), "unbounded");
        assert_eq!(occur_set_iter_rev(set, null_mut()), OCCUR_ERR_NULL);
        occur_set_free(set);
    }
}

#[test]
fn overrides_and_between_instances() {
    unsafe {
        let set = layer1("FREQ=DAILY;COUNT=3", "20260105T090000", null());
        let (rid, start) = (c("20260106T090000"), c("20260106T150000"));
        assert_eq!(
            occur_set_add_override(set, rid.as_ptr(), start.as_ptr(), 0),
            OCCUR_OK
        );
        let cancel = c("20260107T090000");
        assert_eq!(
            occur_set_add_override(set, cancel.as_ptr(), null(), 0),
            OCCUR_OK
        );
        let v = all(set);
        assert_eq!(v.len(), 2);
        assert_eq!((v[1].day, v[1].hour), (6, 15));
        let mut lo = OccurInstance::default();
        let d = c("20260105T000000");
        assert_eq!(occur_parse_key(d.as_ptr(), &mut lo), OCCUR_OK);
        let mut out = [OccurInstancePair::default(); 4];
        let n = occur_set_between_instances(set, lo.key, lo.key + 5 * 86_400, out.as_mut_ptr(), 4);
        assert_eq!(n, 2);
        assert_eq!(out[1].start, v[1]);
        assert_eq!(
            (out[1].recurrence_id.hour, out[0].recurrence_id),
            (9, out[0].start)
        );
        // A bad override leaves the set unchanged.
        let zoned = c("TZID=Europe/Berlin:20260106T090000");
        assert_eq!(
            occur_set_add_override(set, zoned.as_ptr(), null(), 0),
            OCCUR_ERR_LIBRARY
        );
        assert_eq!(all(set), v);
        assert_eq!(
            occur_set_add_override(set, null(), null(), 0),
            OCCUR_ERR_NULL
        );
        assert_eq!(
            occur_set_add_override(null_mut(), rid.as_ptr(), null(), 0),
            OCCUR_ERR_NULL
        );
        occur_set_free(set);
    }
}

#[test]
fn after_before_and_parse_key() {
    unsafe {
        let set = layer1("FREQ=DAILY;COUNT=5", "VALUE=DATE:20260105", null());
        let mut k = OccurInstance::default();
        let d = c("VALUE=DATE:20260107");
        assert_eq!(occur_parse_key(d.as_ptr(), &mut k), OCCUR_OK);
        assert_eq!(k.kind, OCCUR_DATE);
        let mut o = OccurInstance::default();
        assert_eq!(occur_set_after(set, k.key, 0, &mut o), OCCUR_SOME);
        assert_eq!(o.day, 8);
        assert_eq!(occur_set_after(set, k.key, 1, &mut o), OCCUR_SOME);
        assert_eq!(o.day, 7);
        assert_eq!(occur_set_before(set, k.key, 0, &mut o), OCCUR_SOME);
        assert_eq!(o.day, 6);
        assert_eq!(occur_set_before(set, k.key, 1, &mut o), OCCUR_SOME);
        assert_eq!(o.day, 7);
        let before = o;
        assert_eq!(
            occur_set_after(set, k.key + 10 * 86_400, 0, &mut o),
            OCCUR_NONE
        );
        assert_eq!(o, before);
        assert_eq!(occur_set_after(set, k.key, 0, null_mut()), OCCUR_ERR_NULL);
        let bad = c("not a date");
        assert_eq!(occur_parse_key(bad.as_ptr(), &mut k), OCCUR_ERR_LIBRARY);
        assert_eq!(occur_parse_key(null(), &mut k), OCCUR_ERR_NULL);
        occur_set_free(set);
    }
}

#[test]
fn rule_to_text_and_string_free() {
    unsafe {
        let r = c("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4");
        let mut s = null_mut();
        assert_eq!(occur_rule_to_text(r.as_ptr(), &mut s), OCCUR_OK);
        let text = CStr::from_ptr(s).to_str().unwrap().to_string();
        occur_string_free(s);
        assert_eq!(
            text,
            occur_bindings_core::rule_to_text("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4").unwrap()
        );
        let bad = c("FREQ=NOPE");
        let mut s: *mut c_char = std::ptr::dangling_mut();
        assert_eq!(occur_rule_to_text(bad.as_ptr(), &mut s), OCCUR_ERR_LIBRARY);
        assert!(s.is_null());
        assert_eq!(occur_rule_to_text(r.as_ptr(), null_mut()), OCCUR_ERR_NULL);
        occur_string_free(null_mut());
    }
}

// A NULL `out` is an error and must not consume an instance.
#[test]
fn iter_next_null_out_does_not_advance() {
    unsafe {
        let set = parse(DAILY5);
        let expected = all(set);
        let it = iter(set);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        let got = drain(it);
        assert_eq!(got, expected);
        let mut inst = OccurInstance::default();
        assert_eq!(occur_iter_next(it, &mut inst), OCCUR_NONE);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        occur_iter_free(it);
        occur_set_free(set);
    }
}

#[test]
fn iter_new_reports_null_arguments() {
    unsafe {
        let set = parse(DAILY5);
        assert_eq!(occur_iter_new(set, null_mut()), OCCUR_ERR_NULL);
        let mut it: *mut OccurIter = std::ptr::dangling_mut(); // garbage, must be reset
        assert_eq!(occur_iter_new(null(), &mut it), OCCUR_ERR_NULL);
        assert!(it.is_null());
        let mut inst = OccurInstance::default();
        assert_eq!(occur_iter_next(null_mut(), &mut inst), OCCUR_ERR_NULL);
        assert_eq!(inst, OccurInstance::default());
        occur_set_free(set);
    }
}

#[test]
fn next_string_measures_without_advancing() {
    unsafe {
        let set = parse(DAILY5);
        let it = iter(set);
        let len = occur_iter_next_string(it, null_mut(), 0);
        assert_eq!(len, FIRST.len());
        let mut buf = vec![0 as c_char; len + 1];
        assert_eq!(occur_iter_next_string(it, buf.as_mut_ptr(), buf.len()), len);
        assert_eq!(CStr::from_ptr(buf.as_ptr()).to_str().unwrap(), FIRST);
        // Truncation still advances and reports the full length.
        let mut small = [0 as c_char; 5];
        assert_eq!(
            occur_iter_next_string(it, small.as_mut_ptr(), small.len()),
            len
        );
        assert_eq!(CStr::from_ptr(small.as_ptr()).to_str().unwrap(), "2025");
        assert_eq!(strings(it).len(), 3);
        assert_eq!(occur_iter_next_string(it, null_mut(), 0), 0);
        let null_ret = occur_iter_next_string(null_mut(), buf.as_mut_ptr(), buf.len());
        assert_eq!(null_ret as isize as i32, OCCUR_ERR_NULL);
        occur_iter_free(it);
        occur_set_free(set);
    }
}

#[test]
fn nth_contains_and_between_report_null_arguments() {
    unsafe {
        let set = parse(DAILY5);
        let v = all(set);
        let mut nth = OccurInstance::default();
        assert_eq!(occur_set_nth(set, 4, &mut nth), OCCUR_SOME);
        assert_eq!(nth, v[4]);
        let before = nth;
        assert_eq!(occur_set_nth(set, 5, &mut nth), OCCUR_NONE);
        assert_eq!(nth, before, "out untouched when there is no n-th instance");
        assert_eq!(occur_set_nth(set, 0, null_mut()), OCCUR_ERR_NULL);
        assert_eq!(occur_set_nth(null(), 0, &mut nth), OCCUR_ERR_NULL);
        assert_eq!(occur_set_contains(set, v[3].key), OCCUR_SOME);
        assert_eq!(occur_set_contains(set, v[3].key + 1), OCCUR_NONE);
        assert_eq!(occur_set_contains(null(), v[3].key), OCCUR_ERR_NULL);
        assert_eq!(
            occur_set_between(set, v[0].key, v[4].key + 1, null_mut(), 0),
            5
        );
        assert_eq!(
            occur_set_between(set, v[4].key + 1, v[4].key + 2, null_mut(), 0),
            0
        );
        assert_eq!(
            occur_set_between(set, v[0].key, v[4].key, null_mut(), 4),
            OCCUR_ERR_NULL as i64
        );
        let mut out = [OccurInstance::default(); 2];
        assert_eq!(
            occur_set_between(null(), 0, 1, out.as_mut_ptr(), 2),
            OCCUR_ERR_NULL as i64
        );
        // cap smaller than the count: only cap written, full count returned.
        assert_eq!(
            occur_set_between(set, v[0].key, v[4].key + 1, out.as_mut_ptr(), 2),
            5
        );
        assert_eq!(out, [v[0], v[1]]);
        occur_set_free(set);
    }
}

#[test]
fn the_last_error_is_per_thread() {
    unsafe {
        let bad = c("RRULE:FREQ=DAILY");
        let mut set = null_mut();
        assert_eq!(
            occur_set_parse(bad.as_ptr(), null(), &mut set),
            OCCUR_ERR_LIBRARY
        );
    }
    // A Rust fn item, not the extern "C" one, so it is an FnOnce.
    fn code_on_this_thread() -> i32 {
        occur_last_error_code()
    }
    let other = std::thread::spawn(code_on_this_thread).join().unwrap();
    assert_eq!(other, OCCUR_OK);
    assert_eq!(occur_last_error_code(), OCCUR_ERR_LIBRARY);
}

#[test]
fn a_set_is_shared_between_threads() {
    struct P(*mut OccurSet);
    unsafe impl Send for P {}
    unsafe impl Sync for P {}
    let set = P(unsafe { parse(DAILY5) });
    let want = unsafe { all(set.0) };
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let p = &set;
                assert_eq!(unsafe { all(p.0) }, want);
            });
        }
    });
    unsafe { occur_set_free(set.0) };
}

#[test]
fn free_functions_accept_null() {
    unsafe {
        occur_set_free(null_mut());
        occur_iter_free(null_mut());
        occur_options_free(null_mut());
        occur_string_free(null_mut());
    }
}

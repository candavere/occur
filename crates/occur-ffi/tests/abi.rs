// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! The C ABI called through its extern "C" symbols (ADR-0041, ABI 3: ADR-0057).

use occur_ffi::{
    OCCUR_END_COUNT, OCCUR_END_NOT_YET, OCCUR_END_RANGE, OCCUR_ERR_NULL, OCCUR_NONE, OCCUR_SOME,
    OccurInstance, OccurIter, OccurSet, occur_abi_version, occur_iter_end_reason, occur_iter_free,
    occur_iter_new, occur_iter_next, occur_iter_next_string, occur_set_between, occur_set_contains,
    occur_set_free, occur_set_nth, occur_set_nth_or_end, occur_set_parse, occur_tzdb_version,
};
use std::ffi::{CStr, CString, c_char};
use std::ptr::{null, null_mut};

const DAILY5: &str = "DTSTART;TZID=America/New_York:20250307T023000\nRRULE:FREQ=DAILY;COUNT=5";

unsafe fn parse(text: &str) -> *mut OccurSet {
    let c = CString::new(text).unwrap();
    let mut err = [0 as c_char; 256];
    let set = unsafe { occur_set_parse(c.as_ptr(), 0, err.as_mut_ptr(), err.len()) };
    assert!(!set.is_null(), "{:?}", unsafe {
        CStr::from_ptr(err.as_ptr())
    });
    set
}

unsafe fn iter(set: *const OccurSet) -> *mut OccurIter {
    let mut it = null_mut();
    assert_eq!(unsafe { occur_iter_new(set, &mut it) }, OCCUR_NONE);
    assert!(!it.is_null());
    it
}

unsafe fn all(set: *const OccurSet) -> Vec<OccurInstance> {
    let it = unsafe { iter(set) };
    let mut v = Vec::new();
    let mut inst = OccurInstance::default();
    while unsafe { occur_iter_next(it, &mut inst) } == OCCUR_SOME {
        v.push(inst);
    }
    unsafe { occur_iter_free(it) };
    v
}

#[test]
fn abi_version_is_three() {
    // ADR-0057: end reasons, nth_or_end, poisoning and the tzdb version.
    assert_eq!(occur_abi_version(), 3);
}

#[test]
fn tzdb_version_matches_the_library() {
    let v = unsafe { CStr::from_ptr(occur_tzdb_version()) };
    assert_eq!(v.to_str().unwrap(), occur::tzdb_version());
}

/// F2: huge indexes through the C ABI. Before the fix the WEEKLY case
/// panicked inside the library (OCCUR_ERR_PANIC at the boundary).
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
fn end_reason_count_and_range_end() {
    unsafe {
        let set = parse(DAILY5);
        let it = iter(set);
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_NOT_YET);
        let mut inst = OccurInstance::default();
        while occur_iter_next(it, &mut inst) == OCCUR_SOME {}
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_COUNT);
        // Still the end, still COUNT.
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

        let set = parse("DTSTART:99991230T000000\nRRULE:FREQ=DAILY");
        let v = all(set);
        assert_eq!(v.len(), 2);
        let it = iter(set);
        let mut buf = [0 as c_char; 64];
        while occur_iter_next_string(it, buf.as_mut_ptr(), buf.len()) > 0 {}
        assert_eq!(occur_iter_end_reason(it), OCCUR_END_RANGE);
        occur_iter_free(it);
        assert_eq!(
            occur_set_nth_or_end(set, 2, &mut inst, &mut end),
            OCCUR_NONE
        );
        assert_eq!(end, OCCUR_END_RANGE);
        occur_set_free(set);
    }
}

#[test]
fn round_trip() {
    unsafe {
        let set = parse(DAILY5);
        let v = all(set);
        assert_eq!(v.len(), 5);
        // 2025-03-09 02:30 shifted to 03:30 EDT (ADR-0005).
        assert_eq!(
            (v[2].hour, v[2].minute, v[2].offset_seconds),
            (3, 30, -4 * 3600)
        );
        let mut buf = [0 as c_char; 64];
        let it = iter(set);
        let n = occur_iter_next_string(it, buf.as_mut_ptr(), buf.len());
        occur_iter_free(it);
        let s = CStr::from_ptr(buf.as_ptr()).to_str().unwrap();
        assert_eq!(n, s.len());
        assert_eq!(s, "2025-03-07T02:30:00-05:00[America/New_York]");
        let mut out = [OccurInstance::default(); 8];
        assert_eq!(
            occur_set_between(set, v[1].key, v[4].key, out.as_mut_ptr(), out.len()),
            3
        );
        assert_eq!(out[0], v[1]);
        occur_set_free(set);
        let bad = CString::new("RRULE:FREQ=DAILY").unwrap();
        let mut err = [0 as c_char; 256];
        assert!(occur_set_parse(bad.as_ptr(), 0, err.as_mut_ptr(), err.len()).is_null());
        let msg = CStr::from_ptr(err.as_ptr()).to_str().unwrap();
        assert!(msg.contains("DTSTART"), "{msg}");
    }
}

// Review item 2: a NULL `out` is an error and must not consume an instance.
#[test]
fn iter_next_null_out_does_not_advance() {
    unsafe {
        let set = parse(DAILY5);
        let expected = all(set);
        let it = iter(set);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        let mut got = Vec::new();
        let mut inst = OccurInstance::default();
        while occur_iter_next(it, &mut inst) == OCCUR_SOME {
            got.push(inst);
        }
        assert_eq!(got, expected);
        // The end is reported as NONE, distinct from the NULL error.
        assert_eq!(occur_iter_next(it, &mut inst), OCCUR_NONE);
        assert_eq!(occur_iter_next(it, null_mut()), OCCUR_ERR_NULL);
        occur_iter_free(it);
        occur_set_free(set);
    }
}

#[test]
fn iter_next_null_iterator() {
    let mut inst = OccurInstance::default();
    assert_eq!(
        unsafe { occur_iter_next(null_mut(), &mut inst) },
        OCCUR_ERR_NULL
    );
    assert_eq!(inst, OccurInstance::default());
}

#[test]
fn iter_new_reports_null_arguments() {
    unsafe {
        let set = parse(DAILY5);
        assert_eq!(occur_iter_new(set, null_mut()), OCCUR_ERR_NULL);
        let mut it: *mut OccurIter = std::ptr::dangling_mut(); // garbage, must be reset
        assert_eq!(occur_iter_new(null(), &mut it), OCCUR_ERR_NULL);
        assert!(it.is_null());
        occur_set_free(set);
    }
}

#[test]
fn next_string_measures_without_advancing() {
    unsafe {
        let set = parse(DAILY5);
        let it = iter(set);
        let len = occur_iter_next_string(it, null_mut(), 0);
        assert_eq!(len, "2025-03-07T02:30:00-05:00[America/New_York]".len());
        let mut buf = vec![0 as c_char; len + 1];
        assert_eq!(occur_iter_next_string(it, buf.as_mut_ptr(), buf.len()), len);
        let s = CStr::from_ptr(buf.as_ptr()).to_str().unwrap();
        assert_eq!(s, "2025-03-07T02:30:00-05:00[America/New_York]");
        // Truncation still advances and reports the full length.
        let mut small = [0 as c_char; 5];
        assert_eq!(
            occur_iter_next_string(it, small.as_mut_ptr(), small.len()),
            len
        );
        assert_eq!(CStr::from_ptr(small.as_ptr()).to_str().unwrap(), "2025");
        let mut rest = 0;
        while occur_iter_next_string(it, buf.as_mut_ptr(), buf.len()) > 0 {
            rest += 1;
        }
        assert_eq!(rest, 3);
        assert_eq!(occur_iter_next_string(it, null_mut(), 0), 0);
        // ABI v2: a NULL iterator is OCCUR_ERR_NULL as size_t, not 0 (the end).
        let null_ret = occur_iter_next_string(null_mut(), buf.as_mut_ptr(), buf.len());
        assert_eq!(null_ret as isize as i32, OCCUR_ERR_NULL);
        occur_iter_free(it);
        occur_set_free(set);
    }
}

#[test]
fn nth_distinguishes_some_none_and_null() {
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
        occur_set_free(set);
    }
}

#[test]
fn contains_distinguishes_some_none_and_null() {
    unsafe {
        let set = parse(DAILY5);
        let v = all(set);
        assert_eq!(occur_set_contains(set, v[3].key), OCCUR_SOME);
        assert_eq!(occur_set_contains(set, v[3].key + 1), OCCUR_NONE);
        assert_eq!(occur_set_contains(null(), v[3].key), OCCUR_ERR_NULL);
        occur_set_free(set);
    }
}

#[test]
fn between_counts_and_reports_null_arguments() {
    unsafe {
        let set = parse(DAILY5);
        let v = all(set);
        // Counting only: out may be NULL when cap is 0.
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
fn free_functions_accept_null() {
    unsafe {
        occur_set_free(null_mut());
        occur_iter_free(null_mut());
    }
}

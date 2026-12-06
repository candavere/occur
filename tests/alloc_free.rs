// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Steady-state iteration allocates nothing (end state, build step 3c;
//! spec section 5, "zero-alloc GlobalAlloc CI test").
//!
//! This binary installs a counting global allocator. Each count is per
//! thread (a `const` thread-local, which itself never allocates), so tests
//! running in parallel do not see each other's allocations.
//!
//! What is excluded, and only this:
//!
//! * parsing the set (`RecurrenceSet::parse`), which builds the rule, its
//!   plan and the set's reusable step counter.
//!
//! Creating the iterator is counted and may allocate exactly one buffer:
//! for a rule with BYSETPOS, the BYSETPOS rank buffer (capacity reserved
//! up front, then recycled period by period). The first [`WARM`]
//! instances (DTSTART, the first periods, the first reading of the zone's
//! offset bracket) are counted separately and must allocate nothing too;
//! every `alloc`, `alloc_zeroed` and `realloc` after that is counted and
//! must be zero.
//!
//! Not covered: a zoned SECONDLY or dense MINUTELY rule within an hour of
//! a DST transition, where more than 64 instances can wait at once and the
//! cursor's buffer moves to a map until it empties (src/cursor.rs,
//! `Pending`).

use occur::Occurrence;
use occur::sets::RecurrenceSet;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

thread_local! {
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

fn bump() {
    // `try_with`: the thread-local may be gone while a thread exits.
    let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
}

// SAFETY: forwards every call to the system allocator unchanged; the
// counter is a plain thread-local cell that never allocates.
#[allow(unsafe_code)]
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        bump();
        // SAFETY: the caller's contract is passed on unchanged.
        unsafe { System.alloc(l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        bump();
        // SAFETY: as above.
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        // SAFETY: as above.
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        bump();
        // SAFETY: as above.
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocs() -> u64 {
    ALLOCS.with(Cell::get)
}

/// Instances taken before counting starts.
const WARM: usize = 64;

/// Allocations made by `f`.
fn count<T>(f: impl FnOnce() -> T) -> (T, u64) {
    let before = allocs();
    let r = f();
    (r, allocs() - before)
}

/// The shapes the spec and the owner name, plus the period kinds the
/// bitmask covers. Each runs long enough to cross several DST transitions
/// where it is zoned.
const SHAPES: &[(&str, &str, usize)] = &[
    // (name, set, instances counted after warm-up)
    (
        "floating DAILY",
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY",
        3_000,
    ),
    (
        "UTC WEEKLY BYDAY",
        "DTSTART:20250106T090000Z\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
        3_000,
    ),
    (
        "zoned MONTHLY BYDAY=-1FR across DST",
        "DTSTART;TZID=America/New_York:20250131T090000\nRRULE:FREQ=MONTHLY;BYDAY=-1FR",
        600,
    ),
    (
        "zoned MONTHLY BYDAY=-1FR at 02:30, inside the spring gap",
        "DTSTART;TZID=America/New_York:20250131T023000\nRRULE:FREQ=MONTHLY;BYDAY=-1FR",
        600,
    ),
    (
        "floating HOURLY",
        "DTSTART:20250101T000000\nRRULE:FREQ=HOURLY",
        5_000,
    ),
    (
        "UTC MINUTELY BYSECOND",
        "DTSTART:20250101T000000Z\nRRULE:FREQ=MINUTELY;BYSECOND=0,30",
        5_000,
    ),
    (
        "zoned HOURLY across DST",
        "DTSTART;TZID=Europe/London:20250101T000000\nRRULE:FREQ=HOURLY;INTERVAL=5",
        5_000,
    ),
    (
        "zoned DAILY BYHOUR BYMINUTE across DST",
        "DTSTART;TZID=America/New_York:20250101T000000\nRRULE:FREQ=DAILY;BYHOUR=1,2,3;BYMINUTE=0,30",
        5_000,
    ),
    (
        "UTC YEARLY BYMONTH BYDAY",
        "DTSTART:20250101T090000Z\nRRULE:FREQ=YEARLY;BYMONTH=1,7;BYDAY=MO,TH",
        2_000,
    ),
    (
        "floating YEARLY BYWEEKNO",
        "DTSTART:20250101T090000\nRRULE:FREQ=YEARLY;BYWEEKNO=1,20,-1;BYDAY=MO",
        1_000,
    ),
    (
        "DATE MONTHLY BYSETPOS",
        "DTSTART;VALUE=DATE:20250101\nRRULE:FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1,1",
        1_000,
    ),
];

fn take(it: &mut impl Iterator, n: usize) -> usize {
    it.take(n).count()
}

#[test]
fn steady_state_iteration_allocates_nothing() {
    let mut report = Vec::new();
    for &(name, text, n) in SHAPES {
        let (set, parse) = count(|| RecurrenceSet::parse(text).unwrap());
        let (it, build) = count(|| set.iter().unwrap());
        let mut it = it;
        let (_, warm) = count(|| take(&mut it, WARM));
        let (got, steady) = count(|| take(&mut it, n));
        assert_eq!(got, n, "{name}: the set has {n} more instances");
        assert_eq!(steady, 0, "{name}: {steady} allocations over {n} instances");
        let reserve = u64::from(text.contains("BYSETPOS"));
        assert_eq!((build, warm), (reserve, 0), "{name}: iter() and warm-up");
        report.push(format!(
            "{name}: parse {parse}, iter() {build}, warm-up {warm}, steady {steady} over {n}"
        ));
    }
    for l in report {
        eprintln!("ALLOC {l}");
    }
}

/// The same through `iter_parts` and `iter_keys`, which build no jiff
/// value at all.
#[test]
fn steady_state_raw_iteration_allocates_nothing() {
    for &(name, text, n) in SHAPES {
        let set = RecurrenceSet::parse(text).unwrap();
        let mut parts = set.iter_parts().unwrap();
        take(&mut parts, WARM);
        let (got, steady) = count(|| take(&mut parts, n));
        assert_eq!((got, steady), (n, 0), "iter_parts: {name}");
        let mut keys = set.iter_keys().unwrap();
        take(&mut keys, WARM);
        let (got, steady) = count(|| take(&mut keys, n));
        assert_eq!((got, steady), (n, 0), "iter_keys: {name}");
    }
}

/// `iter_parts` gives exactly the keys, local times and offsets of `iter`.
#[test]
fn raw_parts_equal_the_occurrences() {
    for &(name, text, n) in SHAPES {
        let set = RecurrenceSet::parse(text).unwrap();
        let want: Vec<(i64, occur::civil::DateTime, Option<i32>)> = set
            .iter()
            .unwrap()
            .take(WARM + n)
            .map(|o: Occurrence| (o.key(), o.local(), o.offset_seconds()))
            .collect();
        let got: Vec<_> = set
            .iter_parts()
            .unwrap()
            .take(WARM + n)
            .map(|r| (r.key(), r.local(), r.offset_seconds()))
            .collect();
        assert_eq!(got, want, "{name}");
        let keys: Vec<i64> = set.iter_keys().unwrap().take(WARM + n).collect();
        let want_keys: Vec<i64> = want.iter().map(|w| w.0).collect();
        assert_eq!(keys, want_keys, "{name}");
        // between_parts and between_keys_fast over a window in the middle.
        let (lo, hi) = (want[WARM].0, want[WARM + n / 2].0);
        let b: Vec<i64> = set
            .between_keys(lo, hi)
            .unwrap()
            .iter()
            .map(|o| o.key())
            .collect();
        assert_eq!(set.between_keys_fast(lo, hi).unwrap(), b, "{name}");
        let parts: Vec<i64> = set
            .between_parts(lo, hi)
            .unwrap()
            .iter()
            .map(|r| r.key())
            .collect();
        assert_eq!(parts, b, "{name}");
    }
}

/// Closed-form `nth` on a built set allocates nothing: the plan is cached
/// when the set is built and the step counter comes from the set's pool.
/// Measured, and asserted, per call after one warm-up call.
#[test]
fn closed_form_nth_allocates_nothing() {
    for text in [
        "DTSTART:20250101T090000\nRRULE:FREQ=DAILY",
        "DTSTART:20250106T090000Z\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE,FR",
        "DTSTART;TZID=America/New_York:20250101T090000\nRRULE:FREQ=DAILY;BYDAY=MO,TU",
        "DTSTART:20250103T090000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=3,17",
    ] {
        let set = RecurrenceSet::parse(text).unwrap();
        assert!(set.nth_is_closed_form(), "{text}");
        let _ = set.nth(1).unwrap();
        let (_, a) = count(|| {
            for n in [0u64, 7, 500, 100_000] {
                assert!(set.nth(n).unwrap().is_some());
            }
        });
        assert_eq!(a, 0, "{text}");
    }
}

/// Allocations of a `Vec` grown one push at a time to `len` items (the
/// first allocation holds 4; each growth doubles).
fn growth(len: usize) -> u64 {
    let (mut cap, mut n) = (0usize, 0u64);
    while cap < len {
        cap = if cap == 0 { 4 } else { cap * 2 };
        n += 1;
    }
    n
}

/// `nth` that walks, and `between`, allocate nothing but their result (and
/// the BYSETPOS buffer of the cursor each call builds): no copy of the
/// set, no step-counter cell, no plan list, no merge.
#[test]
fn walking_nth_and_between_allocate_only_their_result() {
    for &(name, text, _) in SHAPES {
        let set = RecurrenceSet::parse(text).unwrap();
        let reserve = u64::from(text.contains("BYSETPOS"));
        let _ = set.nth(1).unwrap();
        let (o, a) = count(|| set.nth(500).unwrap());
        assert!(o.is_some(), "{name}");
        assert!(a <= reserve, "{name}: nth(500) made {a} allocations");
        let keys: Vec<i64> = set.iter().unwrap().take(200).map(|o| o.key()).collect();
        let (v, a) = count(|| set.between_keys(keys[100], keys[150]).unwrap());
        assert_eq!(v.len(), 50, "{name}");
        assert!(a <= growth(50) + reserve, "{name}: between_keys made {a}");
        let (v, a) = count(|| set.between_keys_fast(keys[100], keys[150]).unwrap());
        assert_eq!(v.len(), 50, "{name}");
        assert!(
            a <= growth(50) + reserve,
            "{name}: between_keys_fast made {a}"
        );
    }
}

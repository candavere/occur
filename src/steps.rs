// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Step counting for cost bounds in tests (ADR-0061).
//!
//! With the `step-count` feature, every period the cursor, the reverse
//! cursor and the oracle visit is one step, counted per thread. Since build
//! step 3 of the end state, a cursor period that materializes more than one
//! candidate costs one step per candidate instead (SECURITY.md). A test
//! sets a budget and the walk panics once it is exceeded, so "answers in
//! bounded time" is asserted as a number of steps, never as wall-clock
//! time. Without the feature, `tick` compiles to nothing.

#[cfg(feature = "step-count")]
mod imp {
    use std::cell::Cell;

    std::thread_local! {
        static STEPS: Cell<u64> = const { Cell::new(0) };
        static BUDGET: Cell<u64> = const { Cell::new(u64::MAX) };
    }

    /// Reset this thread's step count and set its budget.
    pub fn reset(budget: u64) {
        STEPS.with(|s| s.set(0));
        BUDGET.with(|b| b.set(budget));
    }

    /// Steps taken on this thread since the last [`reset`].
    pub fn steps() -> u64 {
        STEPS.with(Cell::get)
    }

    pub(crate) fn tick() {
        add(1);
    }

    pub(crate) fn add(k: u64) {
        let n = STEPS.with(|s| {
            let n = s.get().saturating_add(k);
            s.set(n);
            n
        });
        let budget = BUDGET.with(Cell::get);
        assert!(n <= budget, "step budget of {budget} exceeded");
    }
}

#[cfg(feature = "step-count")]
pub use imp::{reset, steps};

#[cfg(feature = "step-count")]
pub(crate) use imp::{add, tick};

/// One period visited (no-op without the `step-count` feature).
#[cfg(not(feature = "step-count"))]
#[inline(always)]
pub(crate) fn tick() {}

/// `k` more steps: candidates materialized inside a period beyond its
/// first (no-op without the `step-count` feature).
#[cfg(not(feature = "step-count"))]
#[inline(always)]
pub(crate) fn add(_k: u64) {}

/// The step budget of one public call (ADR-0063).
///
/// Every period a walk visits is one step, the same unit as [`tick`]; a
/// cursor period that materializes `n > 1` candidates costs `n` steps
/// (end state, build step 3), so a single period cannot outrun the budget. A
/// call that is not a lazy iterator (`nth`, `between`, `contains`, the end
/// reason, the collecting reverse iterators) gets a fresh meter holding
/// [`Options::step_budget`](crate::options::Options::step_budget); the walks stop
/// once it is spent, and the call returns
/// [`Error::StepBudgetExceeded`](crate::Error::StepBudgetExceeded) instead
/// of a result. Lazy iterators get an unlimited meter: each `next` is
/// bounded by the termination limits of ADR-0010, and the caller decides
/// how many to take.
///
/// End state, build step 3c: a metered call takes its counter from the
/// set's [`MeterPool`] when no other call holds it, so it does not
/// allocate; the cell returns to the pool when the call's last `Meter`
/// clone is dropped.
#[derive(Debug)]
pub(crate) struct Meter(Option<alloc::sync::Arc<MeterCell>>);

#[derive(Debug)]
pub(crate) struct MeterCell {
    used: Counter,
    budget: Counter,
    /// A call holds this cell (pooled cells only).
    busy: core::sync::atomic::AtomicBool,
    /// Live `Meter` values pointing at this cell.
    holders: core::sync::atomic::AtomicUsize,
}

impl MeterCell {
    fn new(budget: u64, busy: bool, holders: usize) -> MeterCell {
        let cell = MeterCell {
            used: Counter::new(),
            budget: Counter::new(),
            busy: core::sync::atomic::AtomicBool::new(busy),
            holders: core::sync::atomic::AtomicUsize::new(holders),
        };
        cell.budget.set(budget);
        cell
    }
}

impl Clone for Meter {
    fn clone(&self) -> Meter {
        if let Some(c) = &self.0 {
            c.holders
                .fetch_add(1, core::sync::atomic::Ordering::Relaxed);
        }
        Meter(self.0.clone())
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        use core::sync::atomic::Ordering;
        if let Some(c) = &self.0
            && c.holders.fetch_sub(1, Ordering::AcqRel) == 1
        {
            // The last holder of the call is gone: the cell is free.
            c.busy.store(false, Ordering::Release);
        }
    }
}

/// One reusable meter cell, kept by a recurrence set and shared by its
/// clones (end state, build step 3c). A call that finds it busy (another
/// call, possibly on another thread, holds it) gets a fresh cell instead.
#[derive(Clone, Debug)]
pub(crate) struct MeterPool(alloc::sync::Arc<MeterCell>);

impl MeterPool {
    pub(crate) fn new() -> MeterPool {
        MeterPool(alloc::sync::Arc::new(MeterCell::new(0, false, 0)))
    }

    /// A meter holding `budget` steps, from the pool when it is free.
    pub(crate) fn meter(&self, budget: u64) -> Meter {
        use core::sync::atomic::Ordering;
        let c = &self.0;
        if c.busy
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            c.used.set(0);
            c.budget.set(budget);
            c.holders.store(1, Ordering::Release);
            return Meter(Some(self.0.clone()));
        }
        Meter::with_budget(budget)
    }
}

/// The step counter. Targets without 64-bit atomics (thumbv7em, for the
/// no_std + alloc build) count in a pointer-sized atomic, which saturates
/// at `usize::MAX` steps; a budget above that behaves as `usize::MAX`.
#[cfg(target_has_atomic = "64")]
#[derive(Debug)]
struct Counter(core::sync::atomic::AtomicU64);
#[cfg(not(target_has_atomic = "64"))]
#[derive(Debug)]
struct Counter(core::sync::atomic::AtomicUsize);

impl Counter {
    fn new() -> Counter {
        Counter(Default::default())
    }

    /// Add `k` steps (saturating) and return the count before them.
    #[cfg(target_has_atomic = "64")]
    fn bump(&self, k: u64) -> u64 {
        // A walk adds at most a period's candidates at a time (under 2^26),
        // so the 64-bit count cannot wrap.
        self.0.fetch_add(k, core::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(not(target_has_atomic = "64"))]
    fn bump(&self, k: u64) -> u64 {
        use core::sync::atomic::Ordering::Relaxed;
        // Saturate instead of wrapping back to zero. A meter belongs to one
        // call on one thread, so the load and the store do not race.
        let before = self.0.load(Relaxed);
        let k = usize::try_from(k).unwrap_or(usize::MAX);
        self.0.store(before.saturating_add(k), Relaxed);
        u64::try_from(before).unwrap_or(u64::MAX)
    }

    #[cfg(target_has_atomic = "64")]
    fn set(&self, v: u64) {
        self.0.store(v, core::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(not(target_has_atomic = "64"))]
    fn set(&self, v: u64) {
        let v = usize::try_from(v).unwrap_or(usize::MAX);
        self.0.store(v, core::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(target_has_atomic = "64")]
    fn get(&self) -> u64 {
        self.0.load(core::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(not(target_has_atomic = "64"))]
    fn get(&self) -> u64 {
        u64::try_from(self.0.load(core::sync::atomic::Ordering::Relaxed)).unwrap_or(u64::MAX)
    }
}

impl Meter {
    /// A meter that never runs out (lazy iterators).
    pub(crate) const fn unlimited() -> Meter {
        Meter(None)
    }

    pub(crate) fn with_budget(budget: u64) -> Meter {
        Meter(Some(alloc::sync::Arc::new(MeterCell::new(budget, true, 1))))
    }

    pub(crate) fn is_limited(&self) -> bool {
        self.0.is_some()
    }

    /// Count one step. `false` once the budget is spent: the walk must stop.
    pub(crate) fn tick(&self) -> bool {
        tick();
        match &self.0 {
            None => true,
            Some(c) => {
                let used = c.used.bump(1);
                used < c.budget.get()
            }
        }
    }

    /// Count `k` more steps at once: candidates a period materializes
    /// beyond its first (end state, build step 3). `false` once the budget
    /// is spent: the walk must stop.
    pub(crate) fn charge(&self, k: u64) -> bool {
        if k == 0 {
            return true;
        }
        add(k);
        match &self.0 {
            None => true,
            Some(c) => {
                let before = c.used.bump(k);
                before.saturating_add(k) <= c.budget.get()
            }
        }
    }

    /// Whether a walk stopped because the budget was spent.
    pub(crate) fn exceeded(&self) -> bool {
        self.0
            .as_ref()
            .is_some_and(|c| c.used.get() > c.budget.get())
    }

    pub(crate) fn budget(&self) -> u64 {
        self.0.as_ref().map_or(u64::MAX, |c| c.budget.get())
    }
}

/// The default of [`Options::step_budget`](crate::options::Options::step_budget)
/// (ADR-0063): two million steps.
pub const DEFAULT_STEP_BUDGET: u64 = 2_000_000;

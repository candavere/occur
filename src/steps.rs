// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Step counting for cost bounds in tests (ADR-0061).
//!
//! With the `step-count` feature, every period the cursor, the reverse
//! cursor and the oracle visit is one step, counted per thread. A test
//! sets a budget and the walk panics once it is exceeded, so "answers in
//! bounded time" is asserted as a number of steps, never as wall-clock
//! time. Without the feature, [`tick`] compiles to nothing.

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
        let n = STEPS.with(|s| {
            let n = s.get().saturating_add(1);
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
pub(crate) use imp::tick;

/// One period visited (no-op without the `step-count` feature).
#[cfg(not(feature = "step-count"))]
#[inline(always)]
pub(crate) fn tick() {}

/// The step budget of one public call (ADR-0063).
///
/// Every period a walk visits is one step, the same unit as [`tick`]. A
/// call that is not a lazy iterator (`nth`, `between`, `contains`, the end
/// reason, the collecting reverse iterators) gets a fresh meter holding
/// [`Options::step_budget`](crate::Options::step_budget); the walks stop
/// once it is spent, and the call returns
/// [`Error::StepBudgetExceeded`](crate::Error::StepBudgetExceeded) instead
/// of a result. Lazy iterators get an unlimited meter: each `next` is
/// bounded by the termination limits of ADR-0010, and the caller decides
/// how many to take.
#[derive(Clone, Debug)]
pub(crate) struct Meter(Option<alloc::sync::Arc<MeterCell>>);

#[derive(Debug)]
pub(crate) struct MeterCell {
    used: Counter,
    budget: u64,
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

    /// Add one step and return the count before it.
    #[cfg(target_has_atomic = "64")]
    fn bump(&self) -> u64 {
        self.0.fetch_add(1, core::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(not(target_has_atomic = "64"))]
    fn bump(&self) -> u64 {
        use core::sync::atomic::Ordering::Relaxed;
        // Saturate instead of wrapping back to zero. A meter belongs to one
        // call on one thread, so the load and the add do not race.
        let before = self.0.load(Relaxed);
        if before < usize::MAX {
            self.0.fetch_add(1, Relaxed);
        }
        u64::try_from(before).unwrap_or(u64::MAX)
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
        Meter(Some(alloc::sync::Arc::new(MeterCell {
            used: Counter::new(),
            budget,
        })))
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
                let used = c.used.bump();
                used < c.budget
            }
        }
    }

    /// Whether a walk stopped because the budget was spent.
    pub(crate) fn exceeded(&self) -> bool {
        self.0.as_ref().is_some_and(|c| c.used.get() > c.budget)
    }

    pub(crate) fn budget(&self) -> u64 {
        self.0.as_ref().map_or(u64::MAX, |c| c.budget)
    }
}

/// The default of [`Options::step_budget`](crate::Options::step_budget)
/// (ADR-0063): two million periods, which a zoned SECONDLY walk visits in
/// about a second on the reference machine (docs/verification/step-budget.txt).
pub const DEFAULT_STEP_BUDGET: u64 = 2_000_000;

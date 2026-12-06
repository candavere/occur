// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Pure arithmetic for the interleaved A/B harness (`src/ab.rs`): the run
//! order, medians, and the A/A noise gate. Nothing here reads a clock; the
//! unit tests use fixed numbers.

/// The A/A noise gate: a row whose two identical Occur arms differ by this
/// much or more (in percent of their mean median) is marked noisy and is
/// left out of every claim. Owner amendment: applied only to the
/// maintainer's idle Mac run, and never loosened silently.
pub const AA_GATE_PERCENT: f64 = 2.0;

/// A small seeded generator (xorshift64*), so the run order is reproducible
/// from the seed without a dependency.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            let j = (self.next_u64() % (i as u64 + 1)) as usize;
            v.swap(i, j);
        }
    }
}

/// The order of the arms in each round: every round runs each arm once, in
/// an order drawn from the seeded generator, so no arm always runs first
/// (interleaved sampling).
pub fn schedule(arms: usize, rounds: usize, seed: u64) -> Vec<Vec<usize>> {
    let mut rng = Rng::new(seed);
    (0..rounds)
        .map(|_| {
            let mut r: Vec<usize> = (0..arms).collect();
            rng.shuffle(&mut r);
            r
        })
        .collect()
}

/// Median of the samples (the mean of the middle two for an even count).
pub fn median(samples: &[f64]) -> f64 {
    assert!(!samples.is_empty(), "no samples");
    let mut v = samples.to_vec();
    v.sort_by(f64::total_cmp);
    let m = v.len() / 2;
    if v.len() % 2 == 1 {
        v[m]
    } else {
        (v[m - 1] + v[m]) / 2.0
    }
}

/// The A/A noise of a row: how far the medians of two identical arms are
/// apart, in percent of their mean.
pub fn aa_noise_percent(a1: &[f64], a2: &[f64]) -> f64 {
    let (m1, m2) = (median(a1), median(a2));
    let mean = (m1 + m2) / 2.0;
    if mean == 0.0 {
        return 0.0;
    }
    (m1 - m2).abs() / mean * 100.0
}

/// Whether a row fails the A/A gate and is marked noisy.
pub fn is_noisy(a1: &[f64], a2: &[f64]) -> bool {
    let n = aa_noise_percent(a1, a2);
    n.is_nan() || n >= AA_GATE_PERCENT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_of_odd_and_even_counts() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), 2.5);
    }

    #[test]
    fn the_gate_is_strictly_below_two_percent() {
        // Medians 100 and 101.9: 1.88 percent of 100.95, inside the gate.
        assert!(!is_noisy(&[100.0, 99.0, 101.0], &[101.9, 101.0, 103.0]));
        // Medians 100 and 102.1: 2.08 percent, noisy.
        assert!(is_noisy(&[100.0], &[102.1]));
        // Exactly 2 percent of the mean is noisy (the gate is < 2%).
        assert!(is_noisy(&[99.0], &[101.0]));
        assert_eq!(AA_GATE_PERCENT, 2.0);
    }

    #[test]
    fn every_round_runs_every_arm_once() {
        let s = schedule(4, 50, 20261210);
        assert_eq!(s.len(), 50);
        for r in &s {
            let mut v = r.clone();
            v.sort_unstable();
            assert_eq!(v, [0, 1, 2, 3]);
        }
        // Interleaved: each arm runs first in some round.
        for arm in 0..4 {
            assert!(s.iter().any(|r| r[0] == arm), "arm {arm} never first");
        }
        // The order depends only on the seed.
        assert_eq!(s, schedule(4, 50, 20261210));
        assert_ne!(s, schedule(4, 50, 20261211));
    }
}

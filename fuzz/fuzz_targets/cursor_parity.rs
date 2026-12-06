// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Access calls (nth, between_keys, instances, iter_rev) against the
//! cursor's forward iteration. See cursor_parity_check.rs.
#![no_main]
use libfuzzer_sys::fuzz_target;

mod cursor_parity_check;

fuzz_target!(|data: &[u8]| {
    let _ = cursor_parity_check::check(data);
});

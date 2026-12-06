// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! Optional interoperability with other crates, each behind its own Cargo
//! feature: `serde`, `chrono` and `time`. Nothing here is public by path;
//! the features only add trait implementations to Occur's types.

#[cfg(feature = "chrono")]
mod chrono_impl;
#[cfg(feature = "serde")]
mod serde_impl;
#[cfg(feature = "time")]
mod time_impl;

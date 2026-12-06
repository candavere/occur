// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
//! rust-rrule (the `rrule` crate) behind the tools/diff adapter protocol:
//! one JSON request per line on stdin ({"id", "input", "limit"}), one
//! response per line on stdout. rrule reads a floating DTSTART in the
//! machine's zone, so run it with TZ=UTC (tools/diff/run.py does).

use std::io::BufRead;

fn main() {
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.expect("stdin");
        if line.trim().is_empty() {
            continue;
        }
        let req: serde_json::Value = serde_json::from_str(&line).expect("request");
        let id = req["id"].clone();
        let input = req["input"].as_str().unwrap_or_default();
        let limit = req["limit"].as_u64().unwrap_or(30) as usize;
        let resp = match input.parse::<rrule::RRuleSet>() {
            Ok(set) => {
                let out: Vec<String> = set
                    .into_iter()
                    .take(limit)
                    .map(|d| d.format("%Y%m%dT%H%M%S%z").to_string())
                    .collect();
                serde_json::json!({"id": id, "status": "ok", "instances": out})
            }
            Err(e) => serde_json::json!({"id": id, "status": "error", "error": "reject",
                                         "message": e.to_string()}),
        };
        println!("{resp}");
    }
}

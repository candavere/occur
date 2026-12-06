// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Occur's WebAssembly build behind the tools/diff (and conformance/v1)
// adapter protocol, as conformance/v1/adapters/occur_cli.py does for the
// command-line tool: one JSON request per line on stdin ({id, input, limit,
// preset}), one response per line on stdout. A step budget error is a
// "limit" error, every other OccurError a "reject".
// Usage: node occur_wasm_adapter.mjs   (loads crates/occur-wasm/js/node.mjs;
// OCCUR_WASM_GLUE may name another build of the wasm-bindgen module)
import { createInterface } from "node:readline";
import { RecurrenceSet, OccurError } from "../../../crates/occur-wasm/js/node.mjs";

const RX = /^(\d{4})-(\d{2})-(\d{2})(?:T(\d{2}):(\d{2}):(\d{2})(Z|[+-]\d{2}:\d{2}(?::\d{2})?)?(?:\[.+\])?)?$/;

function instance(o) {
  const m = RX.exec(o.iso);
  if (m === null) throw new Error(`unexpected value ${o.iso}`);
  const [, y, mo, d, h, mi, s, off] = m;
  if (h === undefined) return `${y}${mo}${d}`;
  const wall = `${y}${mo}${d}T${h}${mi}${s}`;
  if (o.kind === "utc") return `${wall}Z`;
  if (o.kind === "zoned") return wall + off.replaceAll(":", "");
  return wall;
}

function answer(req) {
  try {
    const set = new RecurrenceSet(req.input, { compat: req.preset ?? "strict" });
    const out = [];
    const limit = Math.trunc(req.limit ?? 1000);
    if (limit > 0) {
      for (const o of set) {
        out.push(instance(o));
        if (out.length >= limit) break;
      }
    }
    return { id: req.id, status: "ok", instances: out };
  } catch (e) {
    if (e instanceof OccurError) {
      const error = e.kind === "step-budget-exceeded" ? "limit" : "reject";
      return { id: req.id, status: "error", error, message: e.message.slice(0, 500) };
    }
    return { id: req.id, status: "error", error: "internal", message: String(e).slice(0, 500) };
  }
}

createInterface({ input: process.stdin }).on("line", (line) => {
  if (!line.trim()) return;
  const req = JSON.parse(line);
  process.stdout.write(JSON.stringify(answer(req)) + "\n");
});

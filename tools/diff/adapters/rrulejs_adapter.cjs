// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// rrule.js behind the tools/diff adapter protocol. With a TZID, rrule.js
// 2.8.1 returns the instant itself (checked: 09:00 America/Santiago, UTC-3,
// comes back as 12:00 UTC), and a floating or UTC DTSTART is read as UTC, so
// every instance is written as a UTC value. Against a floating Occur value
// the comparison falls back to the wall clock.
//
// Ordering: RRuleSet.all(iterator) hands the iterator every RDATE first and
// then the RRULE instances, and sorts only the list it returns at the end.
// A caller that stops the iterator after N values (the only way to take N
// values of an unbounded set) therefore gets the RDATEs out of order and can
// lose RRULE instances that come before them. The adapter takes
// N + (number of RDATE values) values from the iterator, sorts them and keeps
// the first N, which is rrule.js's own sorted answer for the first N. It
// reports `rdate_out_of_order: true` when the raw iterator order was not
// sorted, and run.py counts those cases; nothing is dropped.
// Usage: NODE_PATH=<node_modules> node rrulejs_adapter.cjs
const { rrulestr } = require("rrule");
const rl = require("readline").createInterface({ input: process.stdin });
const pad = (n, w = 2) => String(n).padStart(w, "0");
const wall = (d) =>
  `${pad(d.getUTCFullYear(), 4)}${pad(d.getUTCMonth() + 1)}${pad(d.getUTCDate())}T` +
  `${pad(d.getUTCHours())}${pad(d.getUTCMinutes())}${pad(d.getUTCSeconds())}`;
rl.on("line", (line) => {
  if (!line.trim()) return;
  const req = JSON.parse(line);
  let resp;
  try {
    const set = rrulestr(req.input, { forceset: true });
    const take = req.limit + set.rdates().length;
    const raw = [];
    set.all((d, i) => {
      if (i >= take) return false;
      raw.push(d);
      return true;
    });
    const sorted = raw.slice().sort((a, b) => a.getTime() - b.getTime());
    const outOfOrder = raw.some((d, i) => d.getTime() !== sorted[i].getTime());
    const out = sorted.slice(0, req.limit).map((d) => wall(d) + "Z");
    resp = { id: req.id, status: "ok", instances: out, rdate_out_of_order: outOfOrder };
  } catch (e) {
    resp = { id: req.id, status: "error", error: "reject", message: String(e).slice(0, 300) };
  }
  process.stdout.write(JSON.stringify(resp) + "\n");
});

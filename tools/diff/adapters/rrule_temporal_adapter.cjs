// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// rrule-temporal behind the tools/diff adapter protocol. Its occurrences are
// Temporal.ZonedDateTime values, written as wall clock plus UTC offset.
// Usage: NODE_PATH=<node_modules> node rrule_temporal_adapter.cjs
const { RRuleTemporal } = require("rrule-temporal");
const rl = require("readline").createInterface({ input: process.stdin });
const form = (z) => {
  const p = z.toPlainDateTime().toString().replace(/[-:]/g, "").slice(0, 15);
  const off = z.offset.replace(":", "").replace(":", "");
  return p + off;
};
rl.on("line", (line) => {
  if (!line.trim()) return;
  const req = JSON.parse(line);
  let resp;
  try {
    const r = new RRuleTemporal({ rruleString: req.input });
    const out = r.all((_, i) => i < req.limit).map(form);
    resp = { id: req.id, status: "ok", instances: out };
  } catch (e) {
    resp = { id: req.id, status: "error", error: "reject", message: String(e).slice(0, 300) };
  }
  process.stdout.write(JSON.stringify(resp) + "\n");
});

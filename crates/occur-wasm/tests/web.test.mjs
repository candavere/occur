// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// The browser / worker entry (js/web.mjs, wasm-bindgen `--target web`),
// run in Node: nothing works before init(), everything after it.
// node --test runs each file in its own process, so the module here is
// not the one the Node entry loads.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import * as web from "../js/web.mjs";

const RULE = ["FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"];

test("calls before init() throw a usage error", () => {
  assert.throws(() => web.parse(...RULE), (e) => e instanceof web.OccurError && e.kind === "usage" && /await init\(\)/.test(e.message));
});

test("init() with the module's bytes, then the same API", async () => {
  const bytes = await readFile(new URL("../pkg/web/occur_wasm_bg.wasm", import.meta.url));
  await web.init(bytes);
  assert.deepEqual(Array.from(web.parse(...RULE), String), [
    "2026-01-05T09:00:00+01:00[Europe/Berlin]",
    "2026-01-07T09:00:00+01:00[Europe/Berlin]",
    "2026-01-12T09:00:00+01:00[Europe/Berlin]",
    "2026-01-14T09:00:00+01:00[Europe/Berlin]",
  ]);
  assert.equal(new web.RRule({ freq: web.RRule.DAILY, dtstart: web.datetime(2026, 1, 1), count: 2 }).all().length, 2);
});

test("the web entry exports the same names as the Node entry", async () => {
  const dts = await readFile(new URL("../js/index.d.ts", import.meta.url), "utf8");
  const declared = Array.from(dts.matchAll(/^export (?:declare )?(?:function|class|enum|const) (\w+)/gm), (m) => m[1]).sort();
  assert.deepEqual(Object.keys(web).filter((k) => !k.startsWith("_")).sort(), declared);
});

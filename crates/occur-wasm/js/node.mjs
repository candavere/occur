// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Node.js entry (package.json "exports": "node" and "./sync"): loads the
// wasm-bindgen `--target nodejs` module synchronously, so no init() call is
// needed. OCCUR_WASM_GLUE, when set, names another copy of that module (the
// test script uses it). Experimental and unpublished.
import { createRequire } from "node:module";
import { _install } from "./occur.mjs";

const require = createRequire(import.meta.url);
_install(require(process.env.OCCUR_WASM_GLUE || "../pkg/node/occur_wasm.js"));

export * from "./occur.mjs";
export * from "./rrule.mjs";

/** Already loaded in Node; kept so code written for the web entry runs unchanged. */
export async function init() {}

/** Already loaded in Node; kept so code written for the web entry runs unchanged. */
export function initSync() {}

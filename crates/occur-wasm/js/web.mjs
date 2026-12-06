// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Browser, worker and default entry (package.json "exports"): the
// wasm-bindgen `--target web` module. Call `await init()` once before any
// other call; `initSync({ module })` takes compiled or raw WebAssembly
// bytes instead. Experimental and unpublished.
import load, * as module from "../pkg/web/occur_wasm.js";
import { _install } from "./occur.mjs";

export * from "./occur.mjs";
export * from "./rrule.mjs";

/** Load the WebAssembly module (fetched next to this file by default). */
export async function init(input) {
  await load(input === undefined ? undefined : { module_or_path: input });
  _install(module);
}

/** Load the WebAssembly module from bytes or a WebAssembly.Module, synchronously. */
export function initSync(bytes) {
  module.initSync({ module: bytes });
  _install(module);
}

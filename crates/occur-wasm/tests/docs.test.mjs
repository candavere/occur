// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Every JavaScript block of the documentation pages (docs/**/*.md and this
// package's README) runs (end state, build step 9: every doc example is
// tested). Each block runs as its own ES module in a child process, with
// this checkout's Node entry in place of the package name (read from
// package.json, its one setting) and temporal-polyfill resolved through
// NODE_PATH. A block that imports temporal-polyfill is skipped when it is
// not installed. The README quickstart has its own test (readme.test.mjs).
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { pathToFileURL, fileURLToPath } from "node:url";
import { join, relative } from "node:path";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const pkgName = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).name;
const entry = new URL("../js/node.mjs", import.meta.url).href;

function pages(dir) {
  const out = [];
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    if (statSync(p).isDirectory()) {
      if (name !== "book") out.push(...pages(p));
    } else if (name.endsWith(".md")) {
      out.push(p);
    }
  }
  return out;
}

function temporalUrl() {
  try {
    const req = createRequire(import.meta.url);
    const paths = (process.env.NODE_PATH || "").split(":").filter(Boolean);
    return pathToFileURL(req.resolve("temporal-polyfill", { paths })).href;
  } catch {
    return null;
  }
}

const files = [...pages(join(root, "docs")), join(root, "crates/occur-wasm/README.md")].sort();
const withBlocks = files.filter((f) => readFileSync(f, "utf8").includes("```js\n"));

test("documentation pages with JavaScript blocks are found", () => {
  const rel = withBlocks.map((f) => relative(root, f).split("\\").join("/"));
  assert.ok(rel.includes("docs/migration/rrule-js.md"));
  assert.ok(rel.includes("docs/recipes/js-temporal.md"));
});

for (const file of withBlocks) {
  const rel = relative(root, file).split("\\").join("/");
  const blocks = [...readFileSync(file, "utf8").matchAll(/```js\n([\s\S]*?)```/g)].map((m) => m[1]);
  blocks.forEach((code, i) => {
    test(`${rel}: JavaScript block ${i + 1} runs`, (t) => {
      assert.ok(code.includes(`from "${pkgName}"`), `the block imports ${pkgName}`);
      let local = code.split(`from "${pkgName}"`).join(`from ${JSON.stringify(entry)}`);
      if (local.includes('from "temporal-polyfill"')) {
        const url = temporalUrl();
        if (url === null) {
          t.skip("temporal-polyfill not installed (NODE_PATH)");
          return;
        }
        local = local.split('from "temporal-polyfill"').join(`from ${JSON.stringify(url)}`);
      }
      execFileSync(process.execPath, ["--input-type=module", "-e", local], { encoding: "utf8", env: process.env, stdio: ["ignore", "pipe", "pipe"] });
    });
  });
}

// Names starting with "_" are the internal wiring between the module files
// (not declared in index.d.ts); the table says so.
test("every export of the package is in the layer table (docs/API_LAYERS.md)", async () => {
  const layers = readFileSync(join(root, "docs/API_LAYERS.md"), "utf8");
  const js = layers.split("## JavaScript (`crates/occur-wasm` package)")[1].split("\n## ")[0];
  const mod = await import(entry);
  const missing = Object.keys(mod).filter((n) => n !== "default" && !n.startsWith("_") && !js.includes("`" + n + "`"));
  assert.deepEqual(missing, [], "exports missing from the JavaScript table");
});

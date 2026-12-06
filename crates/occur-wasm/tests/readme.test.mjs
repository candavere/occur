// SPDX-License-Identifier: Apache-2.0
// Copyright (C) 2026 Deep Mehta
// Runs the README's JavaScript quickstart (the generated block
// "js-quickstart", scripts/gen_readme_examples.py) with this checkout's
// Node entry in place of the package name, and compares its output with
// the README's. The package name is read from package.json, its one
// setting.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = new URL("../../../", import.meta.url);
const readme = readFileSync(new URL("README.md", root), "utf8");
const pkgName = JSON.parse(readFileSync(new URL("../package.json", import.meta.url), "utf8")).name;

test("README JavaScript quickstart runs and prints what the README shows", () => {
  const m = /<!-- BEGIN GENERATED: js-quickstart -->\n```js\n([\s\S]*?)```[\s\S]*?```text\n([\s\S]*?)```/.exec(readme);
  assert.ok(m, "README.md has no js-quickstart block");
  const [, code, output] = m;
  assert.ok(code.includes(`from "${pkgName}"`), `the quickstart imports ${pkgName}`);
  const entry = new URL("../js/node.mjs", import.meta.url).href;
  const local = code.replace(`from "${pkgName}"`, `from ${JSON.stringify(entry)}`);
  const out = execFileSync(process.execPath, ["--input-type=module", "-e", local], { encoding: "utf8", env: process.env });
  assert.equal(out, output);
  assert.ok(fileURLToPath(entry).endsWith("node.mjs"));
});

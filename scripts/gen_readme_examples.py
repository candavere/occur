#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""README generator (ADR-0050). Fills every block of README.md and
docs/testing.md between <!-- BEGIN GENERATED: name --> and
<!-- END GENERATED: name -->:

- command examples: runs the `occur` CLI (built from this workspace with
  `cargo build --release -p occur-cli`) and pastes the command and its real
  output. Dates are fixed and time zones come from jiff's bundled tzdb
  pinned by Cargo.lock (ADR-0002), so the output never depends on "now" or
  on the host's zoneinfo.
- `ai-tools` (README.md): the AI tools named in the AI-assisted development
  section, from the one constant AI_TOOLS below.
- `verification` (docs/testing.md): counts read from the generated reports
  (docs/CONFORMANCE.md, docs/verification/*.txt) and from docs/adr/, never
  typed by hand.

  python3 scripts/gen_readme_examples.py          # rewrite both files
  python3 scripts/gen_readme_examples.py --check  # exit 1 if either is stale
"""

import json
import os
import re
import shlex
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
README = ROOT / "README.md"
TESTING = ROOT / "docs" / "testing.md"
# The AI tools used to write this repository, named in the README's
# AI-assisted development section (D-D). Change the list here only, then
# regenerate; tests/repo_policy.rs and scripts/leak_scan.py read this line.
AI_TOOLS = "AI assistance was used in building this project"
# README.md is the package readme, so links into the repository must work on
# crates.io too: docs/ is not shipped in the package.
REPO = "https://github.com/candavere/occur/blob/main/"


def read_text(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


def write_text(p, text):
    with open(p, "w", encoding="utf-8", newline="\n") as f:
        f.write(text)


MARK = re.compile(
    r"(<!-- BEGIN GENERATED: (?P<name>[a-z0-9-]+) -->\n)(?P<body>.*?)(<!-- END GENERATED: (?P=name) -->)",
    re.S,
)

NY_GAP = [
    "--dtstart",
    "TZID=America/New_York:20260307T023000",
    "--rrule",
    "FREQ=DAILY;COUNT=4",
]
NY_FOLD = [
    "--dtstart",
    "TZID=America/New_York:20261031T013000",
    "--rrule",
    "FREQ=DAILY;COUNT=3",
]
CNY = [
    "--dtstart",
    "VALUE=DATE:20260217",
    "--rrule",
    "RSCALE=CHINESE;FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1;COUNT=5",
]
QUICK = [
    "--dtstart",
    "TZID=Europe/Berlin:20260105T090000",
    "--rrule",
    "FREQ=MONTHLY;BYDAY=1MO,-1FR;COUNT=4",
]


def offline():
    if (ROOT / "vendor").is_dir():
        return ["--config", ".cargo/config.vendored.toml", "--offline"]
    return []


def binary():
    subprocess.run(
        ["cargo", "build", "--quiet", "--release", "-p", "occur-cli", *offline()],
        cwd=ROOT,
        check=True,
    )
    meta = json.loads(
        subprocess.run(
            ["cargo", "metadata", "--format-version", "1", "--no-deps", *offline()],
            cwd=ROOT,
            check=True,
            capture_output=True,
            text=True,
        ).stdout
    )
    return Path(meta["target_directory"]) / "release" / "occur"


def run(exe, args):
    r = subprocess.run(
        [str(exe), *args],
        cwd=ROOT,
        capture_output=True,
        text=True,
        env={**os.environ, "TZ": "UTC"},
    )
    if r.returncode != 0:
        sys.exit(f"occur {shlex.join(args)} failed ({r.returncode}): {r.stderr}")
    return r.stdout.rstrip("\n").split("\n")


def console(*cmds):
    out = ["```console"]
    for args, lines in cmds:
        out.append("$ occur " + shlex.join(args))
        out.extend(lines)
    out.append("```")
    return "\n".join(out) + "\n"


def block_dst_gap(exe):
    shift = run(exe, NY_GAP)
    skip = run(exe, NY_GAP + ["--gap", "skip"])
    rows = ["| # | Default (`--gap shift`) | Opt-in `--gap skip` |", "|---|---|---|"]
    for i, (a, b) in enumerate(zip(shift, skip), 1):
        rows.append(f"| {i} | `{a}` | `{b}` |")
    return (
        console((NY_GAP, shift), (NY_GAP + ["--gap", "skip"], skip))
        + "\n"
        + "\n".join(rows)
        + "\n"
    )


def block_fold(exe):
    return console((NY_FOLD, run(exe, NY_FOLD)))


def block_rscale(exe):
    return console((CNY, run(exe, CNY)))


def block_quick_cli(exe):
    return console((QUICK, run(exe, QUICK)))


def section(text, heading):
    m = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    if not m:
        sys.exit(f"docs/CONFORMANCE.md has no section {heading!r}")
    return m.group(1)


def block_verification(_exe):
    conf = read_text(ROOT / "docs" / "CONFORMANCE.md")
    summary = section(conf, "Summary")
    steps = re.findall(r"^\| (\w+) \| (-?\d+|not run[^|]*) \|$", summary, re.M)
    ok = sum(1 for _, rc in steps if rc == "0")
    tests = section(conf, "Test suites (`cargo test --workspace --all-features`)")
    results = re.findall(
        r"test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored", tests
    )
    passed = sum(int(p) for p, _, _ in results)
    failed = sum(int(f) for _, f, _ in results)
    ignored = sum(int(i) for _, _, i in results)

    def suite(name):
        m = re.search(
            rf"Running {re.escape(name)}.*\n(?:.*\n)*?test result: \w+\. (\d+) passed",
            tests,
        )
        return int(m.group(1)) if m else 0

    py = re.search(r"(\d+) passed in", section(conf, "py_test"))
    # TAP ("# pass 12") and Node's spec reporter ("\u2139 pass 12") forms.
    node = re.search(r"^(?:#|\u2139) pass (\d+)$", section(conf, "wasm_test"), re.M)
    node_fail = re.search(
        r"^(?:#|\u2139) fail (\d+)$", section(conf, "wasm_test"), re.M
    )
    kani = read_text(ROOT / "docs/verification/kani-run.txt")
    k = re.search(
        r"Complete - (\d+) successfully verified harnesses, (\d+) failures, (\d+) total",
        kani,
    )
    fuzz = read_text(ROOT / "docs/verification/fuzz-run.txt")
    targets = re.findall(
        r"^== (\w+) \(exit (\d+)\)\n.*?Done (\d+) runs in (\d+) second",
        fuzz,
        re.S | re.M,
    )
    fuzz_head = fuzz.splitlines()[0]
    lib = read_text(ROOT / "docs/verification/libical-diff.txt")
    counts = json.loads(next(l for l in lib.splitlines() if l.startswith("{")))

    def lib_count(kind, how=None):
        pat = rf"^  {kind} -> ADR-\d{{4}} \(([^)]*)\): (\d+)$"
        return sum(
            int(n) for h, n in re.findall(pat, lib, re.M) if how is None or h == how
        )

    errors = counts["libical_error"] + counts["occur_error"]
    both = counts["cases"] - errors
    agree_known = counts["agree"] + counts["first_only"]
    differ_traced = lib_count("differ")
    cross = read_text(ROOT / "docs/verification/calendar-crosscheck.txt")
    adrs = sorted(
        p.name
        for p in (ROOT / "docs/adr").glob("[0-9][0-9][0-9][0-9]-*.md")
        if not p.name.startswith("0000")
    )
    run_line = re.search(r"^- Run \(UTC\): (.*)$", conf, re.M).group(1)
    lines = [
        f"From the last recorded runs (conformance run {run_line}):",
        "",
        f"- `scripts/conformance.sh`: {ok} of {len(steps)} steps exited 0 ([CONFORMANCE.md]({REPO}docs/CONFORMANCE.md)).",
        f"- Rust: {passed} tests passed, {failed} failed, {ignored} ignored (opt-in, run with `--ignored`) across {len(results)} test binaries and doc-test runs, "
        f"including {suite('tests/rfc_examples.rs')} RFC 5545 §3.8.5.3 example tests and {suite('tests/rfc7529_examples.rs')} RFC 7529 §4.3 example tests.",
        f"- Python bindings: {py.group(1) if py else 'not run'} pytest tests passed; WebAssembly bindings: "
        f"{node.group(1) if node else 'not run'} `node:test` tests passed, {node_fail.group(1) if node_fail else '?'} failed.",
        f"- Kani: {k.group(1)} of {k.group(3)} harnesses verified, {k.group(2)} failures, recorded on the maintainer's machine ([docs/verification/kani-run.txt]({REPO}docs/verification/kani-run.txt)).",
        f"- cargo-fuzz (robustness evidence, not correctness evidence): {len(targets)} targets, "
        + ", ".join(f"`{t}` {int(n):,} runs (exit {rc})" for t, rc, n, _ in targets)
        + f", recorded on the maintainer's machine ([docs/verification/fuzz-run.txt]({REPO}docs/verification/fuzz-run.txt)).",
        f"- libical differential ({counts['cases']} random rules): agrees with libical except for known libical behaviour "
        f"(libical drops a DTSTART that doesn't match the rule; {counts['first_only']} cases): {agree_known} of {both} rules where both produced output. "
        f"{errors} excluded as errors ({counts['libical_error']} libical, {counts['occur_error']} Occur). "
        f"{counts['differ']} real differences, {differ_traced} traced to an ADR ({lib_count('differ', 'checked')} checked on the outputs, "
        f"{lib_count('differ', 'rule shape')} by rule shape) "
        f"([docs/verification/libical-diff.txt]({REPO}docs/verification/libical-diff.txt)).",
        "- Calendars, against libraries that do not use ICU4X: "
        + "; ".join(
            l.split(": ", 1)[0] + " " + l.split(": ", 1)[1]
            for l in cross.splitlines()
            if l.startswith(
                (
                    "Chinese New Year (",
                    "Chinese leap months 1900",
                    "1 Tishrei (pyluach",
                    "1 Adar or Adar I (pyluach",
                )
            )
        )
        + f" ([docs/verification/calendar-crosscheck.txt]({REPO}docs/verification/calendar-crosscheck.txt)).",
        f"- Decisions: {len(adrs)} ADRs in [docs/adr/]({REPO}docs/adr/README.md).",
    ]
    return "\n".join(lines) + "\n"


def block_ai_tools(_exe):
    return f"{AI_TOOLS}.\n"


BLOCKS = {
    README: {
        "quick-cli": block_quick_cli,
        "dst-gap": block_dst_gap,
        "fold": block_fold,
        "rscale": block_rscale,
        "ai-tools": block_ai_tools,
    },
    TESTING: {
        "verification": block_verification,
    },
}


def render(path, text, exe):
    blocks = BLOCKS[path]
    rel = path.relative_to(ROOT).as_posix()
    seen = set()

    def sub(m):
        name = m.group("name")
        if name not in blocks:
            sys.exit(f"{rel}: unknown generated block {name!r}")
        seen.add(name)
        return m.group(1) + blocks[name](exe) + m.group(4)

    out = MARK.sub(sub, text)
    missing = set(blocks) - seen
    if missing:
        sys.exit(f"{rel} lacks generated blocks: {sorted(missing)}")
    return out


def main(argv):
    exe = binary()
    stale = False
    for path in BLOCKS:
        rel = path.relative_to(ROOT).as_posix()
        old = read_text(path)
        new = render(path, old, exe)
        if "--check" in argv:
            if new != old:
                import difflib

                sys.stdout.writelines(
                    difflib.unified_diff(
                        old.splitlines(True),
                        new.splitlines(True),
                        rel,
                        rel + " (regenerated)",
                    )
                )
                stale = True
            continue
        write_text(path, new)
        print(f"wrote {rel}")
    if "--check" in argv:
        if stale:
            print(
                "generated blocks are stale: run python3 scripts/gen_readme_examples.py",
                file=sys.stderr,
            )
            return 1
        print("README.md and docs/testing.md generated blocks are up to date")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""README generator (ADR-0050). Fills every block of README.md,
docs/common-tasks.md, docs/guide.md, docs/testing.md,
docs/recipes/c-libical.md and docs/ics-recipe.md between
<!-- BEGIN GENERATED: name --> and <!-- END GENERATED: name -->
(A-PD 2 moved the DST, fold and RSCALE blocks into the Guide and the
quick CLI block into Common tasks):

- command examples: runs the `occur` CLI (built from this workspace with
  `cargo build --release -p occur-cli`) and pastes the command and its real
  output. Dates are fixed and time zones come from jiff's bundled tzdb
  pinned by Cargo.lock (ADR-0002), so the output never depends on "now" or
  on the host's zoneinfo.
- `ai-disclosure` (README.md): the AI-assisted development section's one
  sentence, from the one constant AI_DISCLOSURE below. It names no tool.
- `verification` (docs/testing.md): counts read from the generated reports
  (docs/CONFORMANCE.md, docs/verification/*.txt) and from docs/adr/, never
  typed by hand.

  python3 scripts/gen_readme_examples.py          # rewrite the files
  python3 scripts/gen_readme_examples.py --check  # exit 1 if one is stale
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
COMMON_TASKS = ROOT / "docs" / "common-tasks.md"
GUIDE = ROOT / "docs" / "guide.md"
# README.md is the package readme, so links into the repository must work on
# crates.io too: docs/ is not shipped in the package.
REPO = "https://github.com/candavere/occur/blob/main/"
# The README's AI disclosure, exactly. Change it here only, then regenerate;
# tests/repo_policy.rs reads this line.
AI_DISCLOSURE = "AI assistance was used in building this project."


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
# A-PD 3: the common invocation, `occur next RRULE --start DTSTART`.
NEXT = [
    "next",
    "FREQ=WEEKLY;BYDAY=MO,WE",
    "--start",
    "TZID=Europe/Berlin:20260105T090000",
    "--count",
    "4",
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


def block_next_cli(exe):
    return console((NEXT, run(exe, NEXT)))


def section(text, heading, optional=False):
    m = re.search(rf"^## {re.escape(heading)}\n(.*?)(?=^## |\Z)", text, re.S | re.M)
    if not m:
        # A step whose tool is not installed has no section, only a "not
        # run" row in the summary (scripts/conformance.sh).
        if optional:
            return ""
        sys.exit(f"docs/CONFORMANCE.md has no section {heading!r}")
    return m.group(1)


# The 11 original Kani properties (ADR-0034) and the harnesses that prove
# each one over its full original domain. An empty list means the property
# has no full-domain harness; it must then be named on the record's
# "Not in this run" line. A property counts as proven only when every
# harness listed for it verified in the record. Harnesses named *_weakened
# check a smaller domain and never count as a proof.
KANI_PROPERTIES = {
    "valid_dates_have_days_in_range": ["valid_dates_have_days_in_range"],
    "month_index_round_trips": ["month_index_round_trips"],
    "skip_day_lands_in_month_or_neighbour": ["skip_day_lands_in_month_or_neighbour"],
    "time_of_day_cycle_is_bounded": ["time_of_day_cycle_is_bounded"],
    "empty_limit_spans_whole_cycles": ["empty_limit_spans_whole_cycles"],
    "time_of_day_cycle_is_minimal": ["time_of_day_cycle_is_minimal"],
    "civil_day_round_trip_and_cycle": [
        f"civil_day_round_trip_and_cycle_part{i:02}" for i in range(1, 14)
    ],
    "civil_seconds_round_trip": [
        "civil_seconds_round_trip_non_negative",
        "civil_seconds_round_trip_negative",
    ],
    "arithmetic_set_pos_is_exact": [
        "arithmetic_set_pos_is_exact_set_pos_index_part",
        "div_rem_le_61_01_08",
        "div_rem_le_61_09_16",
        "div_rem_le_61_17_20",
        "div_rem_le_61_21_24",
        "div_rem_le_61_25_28",
        "div_rem_le_61_29_32",
        "div_rem_le_61_33_36",
        "div_rem_le_61_37_40",
        "div_rem_le_61_41_44",
        "div_rem_le_61_45_48",
        "div_rem_le_61_49_52",
        "div_rem_le_61_53_55",
        "div_rem_le_61_56_58",
        "div_rem_le_61_59_61",
        "div_rem_le_61_dispatch",
        "arithmetic_set_pos_product_split_exact",
        "arithmetic_set_pos_radix_step_mono",
    ],
    "weekly_closed_form_is_exact": [],
    "daily_byday_closed_form_is_exact": [],
}


def kani_summary(kani):
    """Property and gate counts from docs/verification/kani-run.txt."""
    verdict = {}
    for name, body in re.findall(
        r"^Checking harness kernels::proofs::(\w+)\.\.\.\n((?:(?!Checking harness ).*\n?)*)",
        kani,
        re.M,
    ):
        verdict[name] = "VERIFICATION:- SUCCESSFUL" in body
    k = re.search(
        r"Complete - (\d+) successfully verified harnesses, (\d+) failures, (\d+) total",
        kani,
    )
    ks = re.search(
        r"^Summary: (\d+) of (\d+) harnesses verified, (\d+) failures, (\d+) not finished within (\d+) s$",
        kani,
        re.M,
    )
    if ks:
        ok, total, failed = int(ks.group(1)), int(ks.group(2)), int(ks.group(3))
        gate = (
            f"{ok} of {total} gate harnesses verified ({failed} failures, "
            f"{ks.group(4)} with no verdict within the {ks.group(5)} s limit per harness)"
        )
    elif k:
        ok, total, failed = int(k.group(1)), int(k.group(3)), int(k.group(2))
        gate = f"{ok} of {total} gate harnesses verified ({failed} failures)"
    else:
        raise SystemExit("kani-run.txt: no summary line")
    if len(verdict) != total or sum(verdict.values()) != ok:
        raise SystemExit(
            "kani-run.txt: per-harness verdicts do not match the summary line"
        )
    weakened = [n for n in verdict if n.endswith("_weakened")]
    weak_ok = sum(verdict[n] for n in weakened)
    m = re.search(r"^Not in this run \([^)]*\): (.*)\.$", kani, re.M)
    raw_unbounded = m.group(1).split(", ") if m else []
    unbounded = []
    proven = 0
    for prop, harnesses in KANI_PROPERTIES.items():
        if harnesses and all(verdict.get(h) for h in harnesses):
            proven += 1
        elif not harnesses:
            matched = [u for u in raw_unbounded if prop in u]
            if not matched:
                raise SystemExit(
                    f"kani-run.txt: {prop} has no full-domain harness and is not listed as unbounded"
                )
            unbounded.append(prop if " and " in matched[0] else matched[0])
    n = len(KANI_PROPERTIES)
    if proven + len(unbounded) > n:
        raise SystemExit("kani-run.txt: more properties counted than exist")
    text = f"{proven} of {n} properties proven over their full domains"
    if unbounded:
        text += (
            f"; {len(unbounded)} not bounded over their full domains and not proven: "
            + ", ".join(unbounded)
        )
    other = n - proven - len(unbounded)
    if other:
        text += (
            f"; {other} with a full-domain harness that did not verify in this record"
        )
    text += f"; {gate}"
    if weakened:
        text += (
            f", {len(weakened)} of them weakened ({weak_ok} verified; smaller domains, "
            "not proofs of the original properties)"
        )
    return text


def block_verification(_exe):
    conf = read_text(ROOT / "docs" / "CONFORMANCE.md")
    summary = section(conf, "Summary")
    steps = re.findall(r"^\| (\w+) \| (-?\d+|not run[^|]*) \|$", summary, re.M)
    ok = sum(1 for _, rc in steps if rc == "0")
    # Optional steps whose tool is missing are "not run" rows in the summary
    # (scripts/conformance.sh); they are named here, not counted as run.
    ran = [n for n, rc in steps if not rc.startswith("not run")]
    not_run = [n for n, rc in steps if rc.startswith("not run")]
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

    # pytest prints "31 passed in 2.1s" or, with warnings,
    # "31 passed, 4 warnings in 2.1s".
    py = re.search(
        r"(\d+) passed(?:, \d+ \w+)* in", section(conf, "py_test", optional=True)
    )
    # TAP ("# pass 12") and Node's spec reporter ("\u2139 pass 12") forms.
    wasm = section(conf, "wasm_test", optional=True)
    node = re.search(r"^(?:#|\u2139) pass (\d+)$", wasm, re.M)
    node_fail = re.search(r"^(?:#|\u2139) fail (\d+)$", wasm, re.M)
    c_tests = section(conf, "c_smoke", optional=True)
    c_counts = re.findall(r"^C ABI tests: (\d+) checks, (\d+) failed$", c_tests, re.M)
    c_ran = re.search(r"^C tests passed; ran: (.*); skipped: (.*)$", c_tests, re.M)
    kani = read_text(ROOT / "docs/verification/kani-run.txt")
    kani_link = (
        f"([docs/verification/kani-run.txt]({REPO}docs/verification/kani-run.txt))"
    )
    kani_line = f"- Kani: {kani_summary(kani)} {kani_link}."
    fuzz = read_text(ROOT / "docs/verification/fuzz-run.txt")
    targets = re.findall(
        r"^== (\w+) \(.*fresh exit (\d+)\)\n(?:.*\n)*?Done (\d+) runs in <time>$",
        fuzz,
        re.M,
    )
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
    lines = [
        "From the last recorded runs (see docs/CONFORMANCE.md and docs/verification/):",
        "",
        f"- `scripts/conformance.sh`: {ok} of {len(ran)} steps run exited 0"
        + (
            f"; not run, because the tool is not installed on that machine: {', '.join(not_run)}"
            if not_run
            else ""
        )
        + f" ([CONFORMANCE.md]({REPO}docs/CONFORMANCE.md)).",
        f"- Rust: {passed} tests passed, {failed} failed, {ignored} ignored (opt-in, run with `--ignored`) across {len(results)} test binaries and doc-test runs, "
        f"including {suite('tests/rfc_examples.rs')} RFC 5545 §3.8.5.3 example tests and {suite('tests/rfc7529_examples.rs')} RFC 7529 §4.3 example tests.",
        "- Python bindings: "
        + (
            f"{py.group(1)} pytest tests passed"
            if py
            else "not run in this conformance run"
        )
        + "; WebAssembly bindings: "
        + (
            f"{node.group(1)} `node:test` tests passed, {node_fail.group(1) if node_fail else '?'} failed."
            if node
            else "not run in this conformance run."
        )
        + " C ABI: "
        + (
            f"the C suite's {c_counts[-1][0]} checks, {c_counts[-1][1]} failed, in each run ({c_ran.group(1)}; skipped: {c_ran.group(2)})."
            if c_counts and c_ran
            else "not run in this conformance run."
        ),
        kani_line,
        f"- cargo-fuzz (robustness evidence, not correctness evidence): {len(targets)} targets, "
        + ", ".join(f"`{t}` {int(n):,} runs (exit {rc})" for t, rc, n in targets)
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


# End state, build step 6: the README's Python quickstart. The code is
# fixed here; its output is that of the built Python package when it can be
# imported (OCCUR_PYTHON names the interpreter, OCCUR_PYTHONPATH where
# scripts/py_test.sh put the package), otherwise the README's current
# output is kept and only the code is checked. crates/occur-py/tests/
# test_readme.py runs the block whenever the Python tests run.
PY_QUICK = """import occur

for t in occur.parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000"):
    print(t)
"""


def python_output():
    env = dict(os.environ)
    if env.get("OCCUR_PYTHONPATH"):
        env["PYTHONPATH"] = env["OCCUR_PYTHONPATH"]
    py = env.get("OCCUR_PYTHON", sys.executable)
    try:
        r = subprocess.run(
            [py, "-c", PY_QUICK], cwd=ROOT, capture_output=True, text=True, env=env
        )
    except OSError:
        return None
    return r.stdout if r.returncode == 0 else None


def block_python_quickstart(_exe):
    out = python_output()
    if out is None:
        m = re.search(
            r"<!-- BEGIN GENERATED: python-quickstart -->.*?```text\n(.*?)```",
            read_text(README),
            re.S,
        )
        if not m:
            sys.exit(
                "README.md python-quickstart: the occur Python package is not importable and the README has no output to keep"
            )
        out = m.group(1)
        print(
            "note: README Python quickstart output kept (occur Python package not importable)",
            file=sys.stderr,
        )
    return f"```python\n{PY_QUICK}```\n\nOutput:\n\n```text\n{out}```\n"


# End state, build step 7: the README's JavaScript quickstart. The code is
# fixed here except the package name, which is read from
# crates/occur-wasm/package.json (where "name" is "occur-rrule"). Its output is that of the built package when Node and the
# wasm-bindgen module in crates/occur-wasm/pkg/node are there (scripts/
# wasm_test.sh builds it), otherwise the README's current output is kept
# and only the code is checked. crates/occur-wasm/tests/readme.test.mjs
# runs the block whenever the JavaScript tests run.
WASM_DIR = ROOT / "crates" / "occur-wasm"


def js_package_name():
    return json.loads(read_text(WASM_DIR / "package.json"))["name"]


def js_quick():
    return (
        f'import {{ parse }} from "{js_package_name()}";\n'
        "\n"
        'for (const t of parse("FREQ=WEEKLY;BYDAY=MO,WE;COUNT=4", "TZID=Europe/Berlin:20260105T090000")) {\n'
        "  console.log(String(t));\n"
        "}\n"
    )


def js_output():
    if not (WASM_DIR / "pkg" / "node" / "occur_wasm.js").exists():
        return None
    entry = (WASM_DIR / "js" / "node.mjs").as_uri()
    code = js_quick().replace(
        f'from "{js_package_name()}"', f"from {json.dumps(entry)}"
    )
    try:
        r = subprocess.run(
            ["node", "--input-type=module", "-e", code],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
    except OSError:
        return None
    return r.stdout if r.returncode == 0 else None


def block_js_quickstart(_exe):
    out = js_output()
    if out is None:
        m = re.search(
            r"<!-- BEGIN GENERATED: js-quickstart -->.*?```text\n(.*?)```",
            read_text(README),
            re.S,
        )
        if not m:
            sys.exit(
                "README.md js-quickstart: the JavaScript package is not built and the README has no output to keep"
            )
        out = m.group(1)
        print(
            "note: README JavaScript quickstart output kept (crates/occur-wasm/pkg/node not built or Node missing)",
            file=sys.stderr,
        )
    return f"```js\n{js_quick()}```\n\nOutput:\n\n```text\n{out}```\n"


# End state, build step 8: the README's C quickstart. The code is
# crates/occur-ffi/tests/c/quickstart.c without its two licence lines
# (scripts/c_smoke.sh builds and runs that file against the static and the
# shared library). Its output is that of the program built against the
# static library in $CARGO_TARGET_DIR/release (c_smoke.sh builds it) when a
# C compiler is on PATH, otherwise the README's current output is kept and
# only the code is checked.
C_QUICK_FILE = ROOT / "crates" / "occur-ffi" / "tests" / "c" / "quickstart.c"


def c_quick():
    lines = read_text(C_QUICK_FILE).splitlines(True)
    assert lines[0].startswith("/* SPDX-License-Identifier") and lines[1].startswith(
        "/* Copyright"
    )
    return "".join(lines[2:])


def c_output():
    import shutil
    import tempfile

    cc = os.environ.get("CC", "cc")
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    if not target.is_absolute():
        target = ROOT / target
    lib = target / "release" / "liboccur_ffi.a"
    if shutil.which(cc) is None or not lib.exists():
        return None
    with tempfile.TemporaryDirectory() as tmp:
        exe = Path(tmp) / "quickstart"
        built = subprocess.run(
            [
                cc,
                "-std=c99",
                "-I",
                str(ROOT / "crates/occur-ffi/include"),
                str(C_QUICK_FILE),
                str(lib),
                "-lpthread",
                "-ldl",
                "-lm",
                "-o",
                str(exe),
            ],
            capture_output=True,
            text=True,
        )
        if built.returncode != 0:
            return None
        r = subprocess.run([str(exe)], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def block_c_quickstart(_exe):
    out = c_output()
    if out is None:
        m = re.search(
            r"<!-- BEGIN GENERATED: c-quickstart -->.*?```text\n(.*?)```",
            read_text(README),
            re.S,
        )
        if not m:
            sys.exit(
                "README.md c-quickstart: no C compiler or static library, and the README has no output to keep"
            )
        out = m.group(1)
        print(
            "note: README C quickstart output kept (no C compiler or liboccur_ffi.a not built)",
            file=sys.stderr,
        )
    return f"```c\n{c_quick()}```\n\nOutput:\n\n```text\n{out}```\n"


# End state, build step 9: the libical recipe page shows
# examples/c/libical_migration.c (without its two licence lines), which
# scripts/c_smoke.sh builds and runs.
C_LIBICAL = ROOT / "docs" / "recipes" / "c-libical.md"
C_LIBICAL_FILE = ROOT / "examples" / "c" / "libical_migration.c"


def block_c_libical(_exe):
    lines = read_text(C_LIBICAL_FILE).splitlines(True)
    assert lines[0].startswith("/* SPDX-License-Identifier") and lines[1].startswith(
        "/* Copyright"
    )
    return f"```c\n{''.join(lines[2:])}```\n"


# The .ics recipe page shows examples/ics_expand.rs without its header
# comments (the SPDX lines and the //! lines); cargo builds the example.
ICS_RECIPE = ROOT / "docs" / "ics-recipe.md"
ICS_EXAMPLE = ROOT / "examples" / "ics_expand.rs"


def block_ics_example(_exe):
    lines = read_text(ICS_EXAMPLE).splitlines(True)
    while lines and lines[0].startswith("//"):
        lines.pop(0)
    return f"```rust\n{''.join(lines)}```\n"


def block_ai_disclosure(_exe):
    return f"{AI_DISCLOSURE}\n"


BLOCKS = {
    README: {
        "next-cli": block_next_cli,
        "python-quickstart": block_python_quickstart,
        "js-quickstart": block_js_quickstart,
        "c-quickstart": block_c_quickstart,
        "ai-disclosure": block_ai_disclosure,
    },
    COMMON_TASKS: {
        "quick-cli": block_quick_cli,
    },
    GUIDE: {
        "dst-gap": block_dst_gap,
        "fold": block_fold,
        "rscale": block_rscale,
    },
    TESTING: {
        "verification": block_verification,
    },
    C_LIBICAL: {
        "c-libical": block_c_libical,
    },
    ICS_RECIPE: {
        "ics-example": block_ics_example,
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
        print(
            "README.md, docs/common-tasks.md, docs/guide.md, docs/testing.md, docs/recipes/c-libical.md and docs/ics-recipe.md generated blocks are up to date"
        )
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

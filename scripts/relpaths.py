#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Filter (stdin to stdout) that makes command output repo-relative before it
goes into a generated report (ADR-0050, ADR-0051). Cargo prints absolute paths
for workspace crates ("Compiling occur v0.1.0 (/abs/path/occur)") and for test
binaries under the target directory; those paths name the machine that ran the
report, so they are rewritten:

  <repo root>/x       -> ./x      (the root itself -> .)
  <target dir>/x      -> target/x
  <cargo home>/x      -> $CARGO_HOME/x
  <home>/x            -> ~/x
  <temp dir>/x        -> $TMPDIR/x

Both separators and both drive-letter cases are accepted, and each prefix is
registered in its literal and its resolved spelling (ADR-0051). URLs that
happen to contain the same characters are left alone. scripts/leak_scan.py
checks that nothing absolute is left."""

import os
import re
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def prefix_pattern(s):
    """A regex for one prefix: either separator, either drive-letter case, and
    never inside a URL (the lookbehind rejects a preceding scheme or colon)."""
    parts = []
    for ch in s:
        parts.append(r"[\\/]" if ch in "/\\" else re.escape(ch))
    return re.compile(
        r"(?<![A-Za-z0-9+.:/\\])" + "".join(parts) + r"(?=[\\/]|\b|$)", re.I
    )


def rules():
    pairs = []
    target = os.environ.get("CARGO_TARGET_DIR")
    pairs.append((Path(target) if target else ROOT / "target", "target"))
    pairs.append((ROOT, "."))
    home = Path.home()
    pairs.append((Path(os.environ.get("CARGO_HOME", home / ".cargo")), "$CARGO_HOME"))
    pairs.append(
        (Path(os.environ.get("RUSTUP_HOME", home / ".rustup")), "$RUSTUP_HOME")
    )
    pairs.append((home, "~"))
    pairs.append((Path(tempfile.gettempdir()), "$TMPDIR"))
    # Register both spellings of each prefix: on macOS a temp path resolves
    # through a symlink, and either spelling can appear in command output.
    # Longest prefix first, so the target dir wins over a root (or a temp dir)
    # that contains it.
    seen, out, spellings = set(), [], []
    for p, r in pairs:
        spellings.append((str(p), r))
        resolved = str(p.resolve())
        if resolved.lower() != str(p).lower():
            spellings.append((resolved, r))
    for s, r in sorted(spellings, key=lambda x: -len(x[0])):
        key = s.lower().replace("\\", "/")
        if not s or key in seen or key in ("/",):
            continue
        seen.add(key)
        out.append((prefix_pattern(s), r))
    return out


# Values that change from run to run are normalised to a fixed token so a
# regenerated report is byte-identical to the committed one (ADR-0043). Times
# and machine descriptors carry no evidence about the result.
VOLATILE = [
    (re.compile(r"finished in [0-9]+(\.[0-9]+)?s(ec)?\b"), "finished in <time>"),
    (
        re.compile(
            r"\bin (?:[0-9]+h )?(?:[0-9]+m )?[0-9]+(?:\.[0-9]+)?s(?:\s*\([0-9]+:[0-9]{2}:[0-9]{2}\))?"
        ),
        "in <time>",
    ),
    (re.compile(r"(instances, )[0-9]+ ms\b"), r"\1<time>"),
    (re.compile(r"\(in [0-9]+(\.[0-9]+)?m?s\)"), "(in <time>)"),
    (re.compile(r"in [0-9]+ second\(s\)"), "in <time>"),
    (re.compile(r"^.*, started [0-9]{4}-[0-9]{2}-[0-9]{2}T[^\n]*\n?", re.M), ""),
    (re.compile(r"^Run on [^\n]*\n?", re.M), ""),
    # Lychee decorates its summary with status emoji; the report records the
    # counts only (the numbers come from the run, never from this filter).
    (
        re.compile(
            r"^[^\d\n]*(\d+ Total \(in <time>\))[^\d\n]*(\d+ Unique)[^\d\n]*"
            r"(\d+ OK)[^\d\n]*(\d+ Errors)[^\d\n]*(\d+ Excluded)[^\n]*$",
            re.M,
        ),
        r"\1  \2  \3  \4  \5",
    ),
]


def rewrite(text, rs=None):
    for pat, rep in rs or rules():
        text = pat.sub(rep, text)
    for pat, rep in VOLATILE:
        text = pat.sub(rep, text)
    return text


if __name__ == "__main__":
    rs = rules()
    # A report must use LF on every OS, even when stdout is a Windows console.
    try:
        sys.stdout.reconfigure(newline="\n")
    except AttributeError:
        pass
    for line in sys.stdin:
        sys.stdout.write(rewrite(line, rs))

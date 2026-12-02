#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Leak scan (ADR-0050): every tracked text file is checked for machine paths,
identifiers, credentials and tool or model names that must not ship. Exits 1
and prints file:line: [rule] <first 4 characters>...(<length>) for each finding.

Tracked files are `git ls-files --cached --others --exclude-standard` (so
vendor/, target/ and other ignored paths are skipped), or every file under
the repo outside .gitignore'd directories when git is not available.

`--exclude PATH` skips one file; scripts/conformance.sh uses it for the
report it is about to rewrite and scans the new report at the end instead.

The allowlist is ALLOW below: (rule, path glob, line regex) entries, each
naming exactly what it permits. Add to it only in review."""

import fnmatch
import math
import re
import socket
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# AI tool, agent and model names. They may appear only in the README's
# AI-assisted development section (the generated "Tools used:" line), the
# one constant it is generated from, and this scanner and its test (see
# ALLOW). Plain text, so a reader sees exactly what is matched.
TOOL_NAMES = (
    "hark|claude|anthropic|openai|chatgpt|gpt-?[3-5o]|gemini|copilot|cursor ai|codex"
    "|opencode|antigravity|grok"
)
RULES = [
    (
        "abs-path",
        re.compile(
            r"(?<![\w.~$-])/(?:workspace|tmp|home|Users|root|private/var|var/folders|var/tmp|mnt|opt/build)/[^\s\"'`)\]]*"
        ),
    ),
    ("abs-path", re.compile(r"\b[A-Za-z]:\\\\?[A-Za-z0-9_. -]+\\")),
    (
        "abs-path",
        re.compile(
            r"\b[A-Za-z]:[\\/]{1,2}(?:Users|Windows|Program Files(?: \(x86\))?|ProgramData|Temp|tmp|var|workspace)[\\/][^\s\"'`)\]]*"
        ),
    ),
    (
        "abs-path",
        re.compile(
            r"(?<![\w.~$-])\\\\[A-Za-z0-9_.-]+\\[A-Za-z0-9_.-]+[\\/][^\s\"'`)\]]*"
        ),
    ),
    (
        "uuid",
        re.compile(
            r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b"
        ),
    ),
    ("email", re.compile(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b")),
    (
        "private-ip",
        re.compile(
            r"\b(?:10\.\d{1,3}|192\.168|172\.(?:1[6-9]|2\d|3[01]))\.\d{1,3}\.\d{1,3}\b"
        ),
    ),
    (
        "token",
        re.compile(
            r"\b(?:ghp_[A-Za-z0-9]{20,}|gh[ousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|sk-[A-Za-z0-9_-]{20,}|AKIA[0-9A-Z]{16}|xox[baprs]-[A-Za-z0-9-]{10,})"
        ),
    ),
    ("private-key", re.compile(r"-----BEGIN [A-Z ]*PRIVATE KEY-----")),
    (
        "tool-name",
        re.compile(r"\b(?:" + TOOL_NAMES + r")\b", re.I),
    ),
    ("process-wording", re.compile(r"\bsandbox\b|\bshared (?:sandbox )?VM\b", re.I)),
]
HIGH_ENTROPY = re.compile(r"[A-Za-z0-9+/_=-]{32,}")

# (rule, path glob, line regex): the complete allowlist.
ALLOW = [
    # The scanner and its unit test name the process-wording terms and the
    # tool names on purpose; they are allowed for those two rules only. The
    # README's AI disclosure names the tools that were used (ADR-0050): the
    # "Tools used:" line in README.md and its book copy, and the AI_TOOLS
    # constant in scripts/gen_readme_examples.py that the line is generated
    # from. Nothing else is allowlisted, and the placeholder repository URL
    # matches no rule. Keep it that way.
    # spec/: RFC and errata texts vendored byte for byte from rfc-editor.org
    # (ADR-0046). Their example addresses, base64 samples, archive links
    # and Windows-path examples are the RFCs' own and are not edited.
    ("*", "spec/*", r".*"),
    ("process-wording", "scripts/leak_scan.py", r".*"),
    ("process-wording", "scripts/test_leak_scan.py", r".*"),
    ("tool-name", "scripts/leak_scan.py", r".*"),
    ("tool-name", "scripts/test_leak_scan.py", r".*"),
    ("tool-name", "README.md", r"^Tools used: "),
    ("tool-name", "docs/book/src/index.md", r"^Tools used: "),
    ("tool-name", "scripts/gen_readme_examples.py", r"^AI_TOOLS = "),
    # The vendored shipmonk/rrule corpus (crates/occur-icu/tests/corpus/
    # shipmonk/): its NOTICE files keep the upstream copyright holders'
    # addresses, and each data file names its pinned source URL, whose commit
    # hash looks like a token. Both are upstream text and are not edited.
    ("email", "crates/occur-icu/tests/corpus/shipmonk/*/NOTICE", r".*"),
    ("high-entropy", "crates/occur-icu/tests/corpus/shipmonk/*.json", r'^\s*"sourceUrl": "https://'),
]


def tracked():
    try:
        out = subprocess.run(
            ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
            cwd=ROOT,
            capture_output=True,
            check=True,
        ).stdout.decode()
        return sorted(p for p in out.split("\0") if p)
    except (OSError, subprocess.CalledProcessError):
        skip = (
            "vendor/",
            "target/",
            "fuzz/corpus/",
            "fuzz/target/",
            "docs/book/book/",
            ".git/",
        )
        return sorted(
            str(p.relative_to(ROOT))
            for p in ROOT.rglob("*")
            if p.is_file() and not str(p.relative_to(ROOT)).startswith(skip)
        )


def entropy(s):
    n = len(s)
    return -sum(c / n * math.log2(c / n) for c in (s.count(ch) for ch in set(s)))


def allowed(rule, path, line):
    return any(
        r in (rule, "*") and fnmatch.fnmatch(path, g) and re.search(rx, line)
        for r, g, rx in ALLOW
    )


def redact(match):
    """Enough of a finding to locate it, never the whole value, so a real
    secret does not end up in CI logs or in docs/CONFORMANCE.md."""
    if len(match) <= 8:
        return match
    return f"{match[:4]}...({len(match)} chars)"


def local_names():
    """This machine's hostname, scanned for literally (it differs per machine)."""
    names = set()
    h = socket.gethostname()
    if len(h) >= 6 and not h.startswith("localhost"):
        names.add(h)
    return names


def scan(paths):
    found = []
    host = [re.compile(re.escape(h)) for h in local_names()]
    for rel in paths:
        p = ROOT / rel
        try:
            text = p.read_bytes().decode("utf-8")
        except (UnicodeDecodeError, OSError):
            continue  # binary (fuzz artifacts) or unreadable
        for no, line in enumerate(text.splitlines(), 1):
            hits = [(name, m.group(0)) for name, rx in RULES for m in rx.finditer(line)]
            hits += [("hostname", m.group(0)) for rx in host for m in rx.finditer(line)]
            for m in HIGH_ENTROPY.finditer(line):
                tok = m.group(0)
                mixed = (
                    re.search(r"[a-z]", tok)
                    and re.search(r"[A-Z]", tok)
                    and re.search(r"\d", tok)
                )
                if mixed and entropy(tok) > 4.5:
                    hits.append(("high-entropy", tok))
            for rule, match in hits:
                if not allowed(rule, rel, line):
                    found.append(f"{rel}:{no}: [{rule}] {redact(match)}")
    return found


def main(argv):
    args, exclude = [], set()
    it = iter(argv[1:])
    for a in it:
        if a == "--exclude":
            exclude.add(next(it))
        else:
            args.append(a)
    paths = [p for p in (args or tracked()) if p not in exclude]
    found = scan(paths)
    for f in found:
        print(f)
    print(f"leak scan: {len(paths)} files, {len(found)} findings", file=sys.stderr)
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

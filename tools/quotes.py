# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Mechanical quotation from the vendored texts in spec/ (ADR-0045).

Nothing quoted in docs/DESIGN.md or an ADR is typed by hand. A quote is named by
an anchor: the file, a phrase on its first line and a phrase on its last
line. The text between them is copied verbatim from spec/, with only the
RFC page furniture (page footers, running headers, form feeds) removed.
If an anchor is missing or ambiguous the build fails instead of guessing.
"""

import re
from pathlib import Path

SPEC = Path(__file__).resolve().parent.parent / "spec"

_PAGE_FOOTER = re.compile(r"^\S.*\[Page \d+\]\s*$")
_PAGE_HEADER = re.compile(r"^RFC \d{4}\s{2,}.*\s{2,}\w+ \d{4}\s*$")


def _lines(name):
    out = []
    for line in (SPEC / name).read_text(encoding="utf-8").splitlines():
        line = line.replace("\f", "")
        if _PAGE_FOOTER.match(line) or _PAGE_HEADER.match(line):
            continue
        out.append(line.rstrip())
    return out


def rfc(name, first, last, occurrence=1):
    """Lines of spec/<name> from the line containing `first` (the Nth such
    line) through the next line containing `last` (or, when `last` starts
    with '=', the next line that is exactly that text), verbatim."""
    lines = _lines(name)
    hits = [i for i, l in enumerate(lines) if first in l]
    if len(hits) < occurrence:
        raise SystemExit(f"quote anchor not found in {name}: {first!r}")
    start = hits[occurrence - 1]
    for j in range(start, min(start + 200, len(lines))):
        if (
            (lines[j].strip() == last[1:])
            if last.startswith("=")
            else (last in lines[j])
        ):
            block = lines[start : j + 1]
            # collapse the blank lines left where a page break was removed
            text = "\n".join(block)
            text = re.sub(r"\n{3,}", "\n\n", text)
            return text.strip("\n")
    raise SystemExit(f"quote end anchor not found in {name}: {last!r}")


def erratum(eid, name="errata-rfc5545.txt"):
    """The full entry for one erratum (status, reporter, original and
    corrected text, notes) from the saved rfc-editor.org errata page."""
    text = (SPEC / name).read_text(encoding="utf-8")
    m = re.search(rf"Errata-ID: {eid}\s", text)
    if not m:
        raise SystemExit(f"erratum {eid} not found in {name}")
    nxt = text.find("Errata-ID:", m.end())
    body = text[m.start() : nxt if nxt != -1 else len(text)]
    lines = [l.strip() for l in body.splitlines()]
    return "\n".join(l for l in lines if l)


def erratum_status(eid, name="errata-rfc5545.txt"):
    entry = erratum(eid, name).splitlines()
    i = entry.index("Status:")
    return entry[i + 1]


def blockquote(text):
    return "\n".join("> " + l if l else ">" for l in text.splitlines())


def fenced(text):
    return "```text\n" + text + "\n```"

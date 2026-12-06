#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Build the conformance/v1 case files (JSONL, one case per line) from the
vendored sources listed in sources.toml, and check every SHA-256 there.

Each vendored input file is read only after its SHA-256 matches the one in
sources.toml, so a changed input cannot slip into the suite. The generated
files under cases/ are listed in sources.toml too, with their own SHA-256.
Occur's own cases (cases/occur.jsonl) are written by hand and are checked,
not generated.

No case is rewritten beyond the mechanical conversion to the schema in
schema.json: the input text, the expected instances and the expected error
come from the source. Two conversions are documented in README.md:
- an `invalid.json` entry that gives only an RRULE value gets the DTSTART
  line tools/shipmonk-corpus/score.py adds (its kind follows UNTIL);
- the three RFC 7529 section 4.3 examples in a non-Gregorian scale use
  the instances of the RFC's own tables (kept by the vendored file in
  `notes.rfcInstances`), not the vendoring project's "unsupported calendar
  scale" error, because Tier A is the RFC text.

Usage: build.py            write cases/*.jsonl and refresh their hashes
       build.py --check    fail if any hash or generated file differs
"""
import hashlib
import json
import re
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
MANIFEST = HERE / "sources.toml"
CORPUS = "crates/occur-icu/tests/corpus/shipmonk"

# Tier of each vendored source (README.md, "Tiers").
TIER_A = {"rfc5545-examples", "rfc7529-examples"}
TIER_B = {"dateutil", "ical.net", "pycalendar", "rust-rrule", "sabre",
          "jscalendar-reference", "libical-known-bugs"}


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def parse_toml(text):
    """The subset of TOML sources.toml uses (comments, `key = "string"`,
    `key = integer`, `[[array-of-tables]]`), so the suite runs on Python
    3.8+ without tomllib (stock macOS ships 3.9)."""
    out, cur = {}, None
    for n, line in enumerate(text.splitlines(), 1):
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        m = re.fullmatch(r"\[\[([a-z]+)\]\]", line)
        if m:
            cur = {}
            out.setdefault(m.group(1), []).append(cur)
            continue
        m = re.fullmatch(r'([a-z0-9_]+) = (?:"([^"\\]*)"|(-?\d+))', line)
        if not m:
            raise SystemExit(f"sources.toml:{n}: unsupported line {line!r}")
        v = m.group(2) if m.group(2) is not None else int(m.group(3))
        (cur if cur is not None else out)[m.group(1)] = v
    return out


def load_manifest():
    return parse_toml(MANIFEST.read_text(encoding="utf-8"))


def file_path(manifest, f):
    """A [[file]] path: relative to `corpus` unless it starts with
    conformance/ or is the repository LICENSE."""
    p = f["path"]
    if p.startswith("conformance/") or p == "LICENSE":
        return ROOT / p
    return ROOT / manifest["corpus"] / p


def short_ref(url):
    """An upstream URL without the scheme and the pinned commit (which is in
    sources.toml), so a case line stays short."""
    url = re.sub(r"^https://github\.com/", "", url)
    return re.sub(r"/(blob|tree)/[0-9a-f]{40}/", " ", url)


def checked_inputs(manifest, roles=("input", "notice", "own")):
    """The input files, after their hashes are checked."""
    bad, inputs = [], {}
    for f in manifest["file"]:
        if f["role"] not in roles:
            continue
        p = file_path(manifest, f)
        got = sha256(p)
        if got != f["sha256"]:
            bad.append(f"{f['path']}: sha256 {got}, sources.toml says {f['sha256']}")
        inputs[f["path"]] = f
    return inputs, bad


def wrap_rule(rule):
    """DTSTART for an RRULE-only invalid entry, as score.py writes it."""
    m = re.search(r"UNTIL=([0-9T]+Z?)", rule)
    if m and len(m.group(1)) == 8:
        ds = "DTSTART;VALUE=DATE:19970902"
    elif m and not m.group(1).endswith("Z"):
        ds = "DTSTART:19970902T090000"
    else:
        ds = "DTSTART:19970902T090000Z"
    return ds + "\nRRULE:" + rule


def case(cid, source, licence, tier, ref, description, text, expect, notes=None):
    out = {
        "v": 1,
        "id": cid,
        "source": source,
        "license": licence,
        "tier": tier,
        "ref": ref,
        "description": description,
        "input": text,
        "expect": expect,
    }
    if notes:
        out["notes"] = notes
    return out


def instances(values, complete, start=None, before=None):
    e = {"kind": "instances", "instances": values, "complete": complete}
    if start:
        e["from"] = start
    if before:
        e["before"] = before
    return e


def from_cases_json(src, path):
    d = json.loads(path.read_text(encoding="utf-8"))
    licence, url = d["license"], short_ref(d.get("sourceUrl") or d["source"])
    tier = "A" if src in TIER_A else "B"
    out = []
    if src == "libical-known-bugs":
        # shipmonk's RFC reading of six libical bugs: the first len(rfc)
        # instances (DTSTART included) must be the listed ones.
        for c in d["cases"]:
            out.append(case(c["id"], src, licence, "B", re.sub(r" at [0-9a-f]{40}$", "", d["source"]), c["name"],
                            f"DTSTART:{c['dtstart']}\nRRULE:{c['rule']}",
                            instances(c["rfc"], False)))
        return out
    for c in d["cases"]:
        notes = c.get("notes") or None
        ref = url
        if src == "rfc5545-examples":
            ref = "RFC 5545 section 3.8.5.3"
        elif src == "rfc7529-examples":
            ref = "RFC 7529 section 4.3"
        if src == "rfc7529-examples" and c.get("expectedError") and notes and notes.get("rfcInstances"):
            exp = instances(notes["rfcInstances"].split(","),
                            notes.get("rfcInstancesTruncated") != "true")
            notes = dict(notes, converted="expected from notes.rfcInstances (the RFC table)")
        elif c.get("expectedError"):
            exp = {"kind": "error", "error": "reject"}
        else:
            exp = instances(c["expected"], not c.get("truncated", False), c.get("startAt"))
        out.append(case(c["id"], src, licence, tier, ref, c["description"], c["recurrence"], exp, notes))
    return out


def from_invalid_json(src, path):
    d = json.loads(path.read_text(encoding="utf-8"))
    licence, url = d["license"], short_ref(d.get("sourceUrl") or d["source"])
    out = []
    for c in d["cases"]:
        notes = c.get("notes") or None
        text = c.get("recurrence")
        if text is None:
            text = wrap_rule(c["rule"])
            notes = dict(notes or {}, converted="DTSTART line added (RRULE-only entry)")
        # A reject the source makes although RFC 5545 allows the rule (its
        # notes say "skip") is a convention probe, not a bounds/reject case.
        tier = "B" if (c.get("notes") or {}).get("skip") else "C"
        out.append(case(c["id"], src + "/invalid", licence, tier, url, c["description"], text,
                        {"kind": "error", "error": "reject"}, notes))
    return out


def from_reference(path):
    out = []
    for c in json.loads(path.read_text(encoding="utf-8")):
        m = re.match(r"DTSTART:(\S+) RRULE:(\S+)$", c["case"])
        ds = m.group(1).replace("-", "").replace(":", "")
        rule = re.sub(r"UNTIL=([0-9:T-]+)",
                      lambda u: "UNTIL=" + u.group(1).replace("-", "").replace(":", ""), m.group(2))
        exp = [e.replace("-", "").replace(":", "") for e in c["expected"]]
        cb = c["completeBefore"]
        # completeBefore lists every instance before it; a trailing "!"
        # marks the bound itself as included (the snapshot's own notation).
        e = instances(exp, True)
        if cb and cb.endswith("!"):
            e["through"] = cb[:-1].replace("-", "").replace(":", "")
        elif cb:
            e["before"] = cb.replace("-", "").replace(":", "")
        out.append(case(f"ref-{c['seed']}", "jscalendar-reference", "MIT", "B",
                        "shipmonk/rrule tests/Reference/data/naive-snapshot.json (RFC 8984 expander)",
                        "JSCalendar reference expander, seed %d" % c["seed"],
                        f"DTSTART:{ds}\nRRULE:{rule}", e))
    return out


def generate(manifest):
    per = {}
    for f in manifest["file"]:
        if f["role"] != "input":
            continue
        p = file_path(manifest, f)
        src = f["source"]
        if p.name == "cases.json":
            per.setdefault(src, []).extend(from_cases_json(src, p))
        elif p.name == "invalid.json":
            per.setdefault(src + "-invalid", []).extend(from_invalid_json(src, p))
        elif p.name == "naive-snapshot.json":
            per.setdefault(src, []).extend(from_reference(p))
    return {name: "".join(json.dumps(c, ensure_ascii=True, sort_keys=True) + "\n" for c in cs)
            for name, cs in sorted(per.items())}


def render_manifest(manifest, gen_hashes):
    """sources.toml with the generated files' and Occur's own cases' hashes
    replaced."""
    text = MANIFEST.read_text(encoding="utf-8")
    for f in manifest["file"]:
        if f["role"] == "own":
            pat = re.compile(r'(path = "%s"\nrole = "own"\nsha256 = ")[^"]*(")' % re.escape(f["path"]))
            own = sha256(file_path(manifest, f))
            text, n = pat.subn(lambda m: m.group(1) + own + m.group(2), text)
            if n != 1:
                raise SystemExit(f"sources.toml: no own entry for {f['path']}")
    for name, h in gen_hashes.items():
        path = f"conformance/v1/cases/{name}.jsonl"
        pat = re.compile(r'(path = "%s"\nrole = "generated"\nsha256 = ")[0-9a-f]*(")' % re.escape(path))
        text, n = pat.subn(lambda m: m.group(1) + h + m.group(2), text)
        if n != 1:
            raise SystemExit(f"sources.toml: no generated entry for {path}")
    return text


def main():
    check = "--check" in sys.argv[1:]
    manifest = load_manifest()
    # Occur's own cases are checked in --check mode; a write refreshes their
    # hash (they are edited by hand in this repository).
    _, bad = checked_inputs(manifest, ("input", "notice", "own") if check else ("input", "notice"))
    if bad:
        print("vendored input changed:\n  " + "\n  ".join(bad))
        sys.exit(1)
    files = generate(manifest)
    hashes = {n: hashlib.sha256(t.encode()).hexdigest() for n, t in files.items()}
    errors = []
    if check:
        for n, t in files.items():
            p = HERE / "cases" / f"{n}.jsonl"
            if not p.exists() or p.read_text(encoding="utf-8") != t:
                errors.append(f"{p.relative_to(ROOT)} is out of date")
        if render_manifest(manifest, hashes) != MANIFEST.read_text(encoding="utf-8"):
            errors.append("sources.toml: a generated file's sha256 is out of date")
        if errors:
            print("\n".join(errors) + "\nrun conformance/v1/build.py")
            sys.exit(1)
        print(f"conformance/v1: {len(files)} generated files and every sha256 up to date")
        return
    for n, t in files.items():
        (HERE / "cases" / f"{n}.jsonl").write_text(t, encoding="utf-8", newline="\n")
    MANIFEST.write_text(render_manifest(manifest, hashes), encoding="utf-8", newline="\n")
    total = sum(t.count("\n") for t in files.values())
    print(f"wrote {len(files)} case files ({total} cases) and sources.toml")


if __name__ == "__main__":
    main()

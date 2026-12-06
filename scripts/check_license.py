#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""ADR-0022: Occur is licensed under Apache-2.0 only.

LICENSE must be the unmodified Apache License 2.0 text from
https://www.apache.org/licenses/LICENSE-2.0.txt; LICENSE.sha256 records its
SHA-256. With --fetch, the script also downloads the canonical text and
compares bytes with the file. It also checks that every crate directory
carries a byte-identical copy.
"""

import hashlib, pathlib, sys, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
APACHE_URL = "https://www.apache.org/licenses/LICENSE-2.0.txt"


def sha(b):
    return hashlib.sha256(b).hexdigest()


apache = (ROOT / "LICENSE").read_bytes()
want = (ROOT / "LICENSE.sha256").read_text(encoding="utf-8").split()[0]
if sha(apache) != want:
    sys.exit(f"LICENSE sha256 {sha(apache)} != LICENSE.sha256 {want}")
if "--fetch" in sys.argv:
    remote = urllib.request.urlopen(APACHE_URL, timeout=60).read()
    if remote != apache:
        sys.exit(f"LICENSE differs from {APACHE_URL}")
    print(f"LICENSE is byte-identical to {APACHE_URL}")
# Each crate directory carries byte-identical copies, because a packaged crate
# (and the Python sdist, PEP 639) can only include files inside its own
# directory.
for crate in ("occur-bindings-core", "occur-cli", "occur-ffi", "occur-icu", "occur-py", "occur-wasm"):
    copy = ROOT / "crates" / crate / "LICENSE"
    if not copy.exists() or copy.read_bytes() != apache:
        sys.exit(f"crates/{crate}/LICENSE is missing or differs from LICENSE")
print(f"license check passed: LICENSE sha256 {sha(apache)}")

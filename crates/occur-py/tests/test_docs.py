# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Every Python block of the documentation pages (docs/**/*.md) runs (end
state, build step 9: every doc example is tested). The blocks of one page
run in order, in one namespace, so a page can build on its earlier
blocks. A page that imports a third-party package that is not installed
(icalendar, python-dateutil) is skipped, and the skip names the package.
The README's quickstart and this package's README have their own tests
(test_readme.py)."""
import contextlib
import importlib.util
import io
import re
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
PAGES = sorted(
    p
    for p in (ROOT / "docs").rglob("*.md")
    if "book" not in p.relative_to(ROOT / "docs").parts and "```python" in p.read_text(encoding="utf-8")
)
IMPORT = re.compile(r"^\s*(?:from|import)\s+([A-Za-z_][A-Za-z0-9_]*)", re.M)


def test_pages_found():
    names = {p.relative_to(ROOT).as_posix() for p in PAGES}
    assert "docs/migration/python-dateutil.md" in names
    assert "docs/recipes/python-icalendar.md" in names


@pytest.mark.parametrize("page", PAGES, ids=lambda p: p.relative_to(ROOT).as_posix())
def test_page_blocks_run(page):
    text = page.read_text(encoding="utf-8")
    blocks = re.findall(r"```python\n(.*?)```", text, re.S)
    assert blocks
    for mod in sorted({m for b in blocks for m in IMPORT.findall(b)}):
        if importlib.util.find_spec(mod) is None:
            pytest.skip(f"{mod} is not installed")
    ns: dict = {"__name__": "__docs__"}
    rel = page.relative_to(ROOT).as_posix()
    for i, code in enumerate(blocks, 1):
        with contextlib.redirect_stdout(io.StringIO()):
            exec(compile(code, f"{rel} (python block {i})", "exec"), ns)


def test_every_public_name_is_in_the_layer_table():
    # docs/API_LAYERS.md, section "Python": every name of occur.__all__ has
    # a row (as occur.NAME, or occur.dateutil.NAME for the drop-in).
    import occur
    import occur.dateutil

    text = (ROOT / "docs" / "API_LAYERS.md").read_text(encoding="utf-8")
    section = text.split("## Python (`occur` package)", 1)[1].split("\n## ", 1)[0]
    missing = [
        n
        for n in occur.__all__
        if f"`occur.{n}`" not in section and f"`occur.dateutil.{n}`" not in section
    ]
    assert not missing, f"not in the Python table of docs/API_LAYERS.md: {missing}"

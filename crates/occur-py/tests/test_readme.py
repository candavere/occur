# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""The README's Python quickstart (generated block `python-quickstart`,
scripts/gen_readme_examples.py) runs and prints what the README shows."""
import contextlib
import io
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


def blocks():
    text = (ROOT / "README.md").read_text(encoding="utf-8")
    m = re.search(
        r"<!-- BEGIN GENERATED: python-quickstart -->\n(.*?)<!-- END GENERATED: python-quickstart -->",
        text,
        re.S,
    )
    assert m, "README.md lacks the python-quickstart block"
    body = m.group(1)
    code = re.search(r"```python\n(.*?)```", body, re.S).group(1)
    out = re.search(r"```text\n(.*?)```", body, re.S).group(1)
    return code, out


def test_readme_python_quickstart_runs():
    code, want = blocks()
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf):
        exec(compile(code, "README.md", "exec"), {})
    assert buf.getvalue() == want


def test_package_readme_examples_run():
    # crates/occur-py/README.md: every Python block runs, in order, in one
    # namespace.
    text = (ROOT / "crates" / "occur-py" / "README.md").read_text(encoding="utf-8")
    ns: dict = {}
    for code in re.findall(r"```python\n(.*?)```", text, re.S):
        with contextlib.redirect_stdout(io.StringIO()):
            exec(compile(code, "crates/occur-py/README.md", "exec"), ns)
    assert ns["s"].nth_or_end(10) == (None, "beyond-count")

# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Unit tests for scripts/leak_scan.py and scripts/relpaths.py (ADR-0050).
The planted values are assembled at run time so this file is not itself a
finding (the tool-name and process-wording rules allowlist this file by
exact path instead)."""
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import leak_scan  # noqa: E402
import relpaths  # noqa: E402

PLANTED = {
    "abs-path": "see " + "/" + "workspace/projects/x/occur/src",
    "uuid": "id " + "-".join(["9afa9407", "eb65", "40c8", "ad3a", "d57c05de1938"]),
    "email": "mail " + "someone" + "@" + "example.org",
    "private-ip": "host " + ".".join(["192", "168", "1", "20"]),
    "token": "t " + "gh" + "p_" + "A1b2C3d4E5f6G7h8I9j0K1l2",
    "private-key": "-----BEGIN " + "RSA PRIVATE KEY-----",
    "tool-name": "made by Hark",
    "high-entropy": "k " + "".join(["Zx9Qw2", "Lm8Rt4", "Yu6Io1", "Pa3Sd5", "Fg7Hj0Kl"]),
}


class LeakScanTest(unittest.TestCase):
    def scan_text(self, text, name="x.md"):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / name
            with open(p, "w", encoding="utf-8", newline="\n") as f:
                f.write(text)
            old = leak_scan.ROOT
            leak_scan.ROOT = Path(d)
            try:
                return leak_scan.scan([name])
            finally:
                leak_scan.ROOT = old

    def test_each_rule_fires_with_file_and_line(self):
        for rule, text in PLANTED.items():
            with self.subTest(rule=rule):
                found = self.scan_text("clean line\n" + text + "\n")
                self.assertTrue(any(f.startswith("x.md:2: [" + rule + "]") for f in found), found)

    def test_clean_text_and_hex_digests_pass(self):
        text = "Occur expands RRULE values.\nsha256 " + "ab" * 32 + "\nhttps://github.com/candavere/occur\n"
        self.assertEqual(self.scan_text(text), [])

    def test_process_wording_fires_and_clean_case(self):
        bad = "built in a sandbox"
        found = self.scan_text("clean line\n" + bad + "\n")
        self.assertTrue(any(f.startswith("x.md:2: [process-wording]") for f in found), found)
        shared = "shared sandbox VM"
        found = self.scan_text(shared + "\n")
        self.assertTrue(any(f.startswith("x.md:1: [process-wording]") for f in found), found)
        clean = "Recurrence sets are deterministic and offline.\n"
        self.assertEqual(self.scan_text(clean), [])

    def test_windows_and_system_temp_paths_are_flagged(self):
        cases = [
            "see " + "C:" + "\\Users\\someone\\occur",
            "see " + "c:" + "/Windows/Temp/x",
            "see " + "\\" + "\\" + "server" + "\\" + "share" + "\\" + "x",
            "see " + "/" + "var/tmp/x",
            "see " + "/" + "private/var/tmp/x",
        ]
        for text in cases:
            with self.subTest(text=text):
                found = self.scan_text(text + "\n")
                self.assertTrue(any(f.startswith("x.md:1: [abs-path]") for f in found), found)

    def test_findings_are_redacted(self):
        uuid = PLANTED["uuid"].split()[1]
        found = self.scan_text(PLANTED["uuid"] + "\n")
        self.assertEqual(found, ["x.md:1: [uuid] " + uuid[:4] + "...(36 chars)"])

    def test_allowlist_entries_are_exact_and_narrow(self):
        self.assertEqual(
            [(r, g) for r, g, _ in leak_scan.ALLOW],
            [
                ("*", "spec/*"),
                ("process-wording", "scripts/leak_scan.py"),
                ("process-wording", "scripts/test_leak_scan.py"),
                ("tool-name", "scripts/leak_scan.py"),
                ("tool-name", "scripts/test_leak_scan.py"),
                ("tool-name", "README.md"),
                ("tool-name", "docs/book/src/index.md"),
                ("tool-name", "scripts/gen_readme_examples.py"),
                ("email", "crates/occur-icu/tests/corpus/shipmonk/*/NOTICE"),
                ("high-entropy", "crates/occur-icu/tests/corpus/shipmonk/*.json"),
            ],
        )
        self.assertEqual(self.scan_text(PLANTED["email"] + "\n", "spec.md")[0][:10], "spec.md:1:")

    def test_tool_names_only_on_the_disclosure_line(self):
        line = "Tools used: Hark and opencode.\n"
        self.assertEqual(self.scan_text(line, "README.md"), [])
        found = self.scan_text("Built with Hark.\n", "README.md")
        self.assertTrue(any(f.startswith("README.md:1: [tool-name]") for f in found), found)
        found = self.scan_text(line, "CHANGELOG.md")
        self.assertTrue(any(f.startswith("CHANGELOG.md:1: [tool-name]") for f in found), found)

    def test_relpaths_rewrites_root_and_target(self):
        root = str(relpaths.ROOT)
        os.environ["CARGO_TARGET_DIR"] = "/" + "tmp/some-target"
        try:
            rs = relpaths.rules()
            out = relpaths.rewrite(f"Compiling occur ({root})\nRunning ({os.environ['CARGO_TARGET_DIR']}/debug/t)\n{root}/crates/x\n", rs)
        finally:
            del os.environ["CARGO_TARGET_DIR"]
        self.assertEqual(out, "Compiling occur (.)\nRunning (target/debug/t)\n./crates/x\n")
        resolved = str(Path("/" + "tmp/some-target").resolve())
        self.assertEqual(
            relpaths.rewrite(f"Running ({resolved}/debug/t)\n", rs),
            "Running (target/debug/t)\n",
        )
        win = "C:" + "\\tmp\\some-target"
        os.environ["CARGO_TARGET_DIR"] = win
        try:
            wrs = relpaths.rules()
        finally:
            del os.environ["CARGO_TARGET_DIR"]
        self.assertEqual(
            relpaths.rewrite("Running (" + win + "\\debug\\t.exe)\n", wrs),
            "Running (target\\debug\\t.exe)\n",
        )
        url = "https://example.com/tmp/some-target/debug/t\n"
        self.assertEqual(relpaths.rewrite(url, rs), url)


if __name__ == "__main__":
    unittest.main()

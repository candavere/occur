#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
# Copyright (C) 2026 Deep Mehta
"""Unit tests for the SPDX expression check in third_party_licenses.py
(ADR-0022). Run: python3 -m unittest scripts/test_third_party_licenses.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from third_party_licenses import compatible, parse  # noqa: E402


class Precedence(unittest.TestCase):
    def test_and_binds_tighter_than_or(self):
        self.assertEqual(parse("MIT OR Apache-2.0 AND SSPL-1.0"),
                         ("OR", "MIT", ("AND", "Apache-2.0", "SSPL-1.0")))

    def test_with_binds_tightest(self):
        self.assertEqual(parse("Apache-2.0 WITH LLVM-exception OR MIT"),
                         ("OR", ("WITH", "Apache-2.0", "LLVM-exception"), "MIT"))

    def test_legacy_slash_is_or(self):
        self.assertEqual(parse("MIT/Apache-2.0"), ("OR", "MIT", "Apache-2.0"))


class Compatibility(unittest.TestCase):
    def test_review_case_rejected(self):
        # Review item 6: the AND term SSPL-1.0 must be satisfied too.
        self.assertFalse(compatible("(MIT OR Apache-2.0) AND SSPL-1.0"))

    def test_without_parentheses_one_or_branch_suffices(self):
        # Parsed as MIT OR (Apache-2.0 AND SSPL-1.0): MIT alone is fine.
        self.assertTrue(compatible("MIT OR Apache-2.0 AND SSPL-1.0"))

    def test_every_and_term_must_be_compatible(self):
        self.assertTrue(compatible("MIT AND Unicode-3.0"))
        self.assertFalse(compatible("MIT AND SSPL-1.0"))
        self.assertFalse(compatible("SSPL-1.0 AND MIT"))

    def test_common_dual_licenses(self):
        for e in ["MIT OR Apache-2.0", "Apache-2.0 OR MIT", "MIT/Apache-2.0",
                  "Unicode-3.0", "(MIT OR Apache-2.0) AND Unicode-3.0",
                  "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT"]:
            self.assertTrue(compatible(e), e)

    def test_ncsa_listed_explicitly(self):
        self.assertTrue(compatible("NCSA"))
        self.assertTrue(compatible("MIT OR NCSA"))

    def test_incompatible(self):
        # Reciprocal and network-use licenses, non-commercial, unknown
        # exceptions: none is in the allowlist. (The guard test in
        # tests/repo_policy.rs keeps the reciprocal license family's own ids
        # out of first-party files, so these fixtures use others.)
        for e in ["SSPL-1.0", "OSL-3.0", "EUPL-1.2", "CPAL-1.0",
                  "SSPL-1.0", "CC-BY-NC-4.0", "Apache-2.0 WITH Unknown-exception"]:
            self.assertFalse(compatible(e), e)

    def test_file_level_reciprocal_and_dual_with_permissive(self):
        self.assertTrue(compatible("MPL-2.0"))
        # Like r-efi's choice: one permissive branch suffices.
        self.assertTrue(compatible("MIT OR Apache-2.0 OR EUPL-1.2"))

    def test_malformed_is_not_compatible(self):
        for e in ["", "MIT OR", "(MIT", "MIT AND AND Apache-2.0", "MIT )"]:
            self.assertFalse(compatible(e), e)


if __name__ == "__main__":
    unittest.main()

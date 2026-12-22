#!/usr/bin/env python3
"""Tests for the materialnm table of c_tables.m4_tables: needs the C tree, skipped without it."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
try:
    import c_tables as ct  # noqa: E402  (reads the C headers as it loads)
except FileNotFoundError:
    ct = None


@unittest.skipUnless(ct and (ct.C / "src" / "decl.c").exists(), "no C tree")
class MaterialNames(unittest.TestCase):
    def test_materialnm_has_one_word_per_material(self):
        _, t = ct.m4_tables(ct.objects(), ct.monsters())
        words = [r["value"] for r in t["materialnm"]]
        self.assertEqual(len(words), 22)
        self.assertEqual((words[0], words[11], words[21]), ("mysterious", "iron", "stone"))


if __name__ == "__main__":
    unittest.main()

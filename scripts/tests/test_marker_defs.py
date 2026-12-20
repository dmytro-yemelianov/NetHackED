#!/usr/bin/env python3
"""One definition of a marker and its owner (GR12-20): each form, and both tools use it."""
import re
import sys
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "scripts" / "plan"))
import marker_defs  # noqa: E402


class Defs(unittest.TestCase):
    def test_owner_forms(self):
        o = marker_defs.marker_owner
        self.assertEqual(o("not modelled: x (M5c card S1)"), "M5c card S1")
        self.assertEqual(o("not ported (M5b card H0)"), "M5b card H0")
        self.assertEqual(o("not modelled, card C1"), "card C1")
        self.assertEqual(o("not modelled (M7)"), "M7")
        self.assertEqual(o("not modelled (M5c)"), "M5c")
        self.assertEqual(o("not ported: F183"), "F183")
        self.assertEqual(o("not ported: T3"), "T3")
        self.assertEqual(o("not ported: GR11-2"), "GR11-2")
        self.assertEqual(o("not modelled (A1)"), "A1")
        self.assertIsNone(o("not modelled (M5)", cards=["S1"]))  # a stale bare M5 names no owner
        self.assertIsNone(o("not modelled, later"))

    def test_plan_cards_only(self):
        o = marker_defs.marker_owner
        self.assertEqual(o("not modelled (S1)", cards=["S1", "S2"]), "S1")
        self.assertIsNone(o("not modelled (A1)", cards=["S1", "S2"]))
        self.assertEqual(o("not modelled (M6)", cards=[]), "M6")

    def test_marker_words(self):
        for t in ("not modelled", "Not Ported", "not modeled"):
            self.assertTrue(marker_defs.MARKER_RE.search(t))
        self.assertFalse(marker_defs.MARKER_RE.search("modelled"))

    def test_both_tools_import_it(self):
        for f in ("scripts/plan/call_tree.py", "scripts/check-markers-owned.py"):
            self.assertIn("from marker_defs import", (REPO / f).read_text(), f)
            self.assertFalse(re.search(r"^(OWNER_RE|FIXED_OWNER)\s*=", (REPO / f).read_text(), re.M), f)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""wizard_tables (X5): wizapp[] of wizard.c, needs the C tree."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
try:
    import c_tables as ct  # noqa: E402  (reads the C headers as it loads)
except FileNotFoundError:
    ct = None


@unittest.skipUnless(ct and (ct.C / "src" / "wizard.c").exists(), "no C tree")
class WizardTables(unittest.TestCase):
    def test_wizapp_length_and_ends(self):
        # wizard.c:52-56: PM_HUMAN ... PM_TRAPPER, twelve entries
        rows = ct.wizard_tables(ct.monsters())["wizapp"]
        self.assertEqual(len(rows), 12)
        self.assertEqual((rows[0]["pm"], rows[-1]["pm"]), ("HUMAN", "TRAPPER"))


if __name__ == "__main__":
    unittest.main()

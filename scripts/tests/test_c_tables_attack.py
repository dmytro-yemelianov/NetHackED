#!/usr/bin/env python3
"""Tests for c_tables.attack_tables (M5b): needs the C tree, skipped without it."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
try:
    import c_tables as ct  # noqa: E402  (reads the C headers as it loads)
except FileNotFoundError:
    ct = None


@unittest.skipUnless(ct and (ct.C / "src" / "mcastu.c").exists(), "no C tree")
class AttackTables(unittest.TestCase):
    def test_tables_have_c_sizes(self):
        t = ct.attack_tables(ct.monsters())
        self.assertEqual([len(t[k]) for k in ("mcast_data", "mon_cleric_spells", "mon_wizard_spells", "elementals",
                                              "flash_types", "destroy_strings", "explosion", "zt")],
                         [20, 10, 12, 4, 30, 7, 9, 8])
        self.assertEqual(t["mcast_data"][-1]["flags"], 6)
        self.assertEqual(t["worm"][0]["value"], 32)


if __name__ == "__main__":
    unittest.main()

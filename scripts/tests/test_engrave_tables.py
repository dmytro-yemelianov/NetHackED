#!/usr/bin/env python3
"""engrave_tables (M6b M2): rubouts[] of engrave.c, needs the C tree."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
try:
    import c_tables as ct  # noqa: E402  (reads the C headers as it loads)
except FileNotFoundError:
    ct = None


@unittest.skipUnless(ct and (ct.C / "src" / "engrave.c").exists(), "no C tree")
class EngraveTables(unittest.TestCase):
    def test_rubouts_length_ends_and_escapes(self):
        # engrave.c:66-113: 'A' ... '8', forty-eight rows
        rows = {r["from"]: r["to"] for r in ct.engrave_tables()["rubouts"]}
        self.assertEqual(len(rows), 48)
        self.assertEqual((rows["A"], rows["8"]), ("^", "3o"))
        self.assertEqual((rows["N"], rows["W"]), ("|\\", "V/\\"))


if __name__ == "__main__":
    unittest.main()

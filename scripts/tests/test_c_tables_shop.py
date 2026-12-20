#!/usr/bin/env python3
"""X0: c_array finds an array inside a function by name and line; the shop tables read from C."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
import c_tables as ct  # noqa: E402

SOUNDS = ct.C / "src" / "sounds.c"


@unittest.skipUnless(SOUNDS.exists(), "no C tree")
class ShopTables(unittest.TestCase):
    def test_static_in_a_block_by_line(self):
        body, line = ct.c_array(SOUNDS, "const char *const zoo_msg[", 120)
        self.assertEqual(line, 120)
        self.assertIn("Doctor Dolittle!", body)

    def test_wrong_line_dies(self):
        with self.assertRaises(SystemExit):
            ct.c_array(SOUNDS, "const char *const zoo_msg[", 121)

    def test_ifdef_names_dropped(self):
        t = ct.shop_tables()
        self.assertNotIn("Nivram", [r["value"] for r in t["shktools"]])
        self.assertEqual(len(t), len(ct.SHOP_SOUND_ARRAYS))


if __name__ == "__main__":
    unittest.main()

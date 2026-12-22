#!/usr/bin/env python3
"""quest_texts (X4): the cuss lines of dat/quest.lua, needs the C tree."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
try:
    import c_tables as ct  # noqa: E402  (reads the C headers as it loads)
except FileNotFoundError:
    ct = None


@unittest.skipUnless(ct and (ct.C / "dat" / "quest.lua").exists(), "no C tree")
class QuestTexts(unittest.TestCase):
    def test_counts_and_ends(self):
        t = ct.quest_texts()
        a, d = [r["value"] for r in t["angel_cuss"]], [r["value"] for r in t["demon_cuss"]]
        self.assertEqual((len(a), len(d)), (14, 27))
        self.assertEqual(a[0], '"Repent, and thou shalt be saved!"')
        self.assertEqual(a[-1], '"With %D as my witness, I shall strike thee down."')
        self.assertEqual(d[0], '"I first mistook thee for a statue, when I regarded thy head of stone."')
        self.assertEqual(d[-1], '"I should fart in thy direction, but it might improve thy smell!"')


if __name__ == "__main__":
    unittest.main()

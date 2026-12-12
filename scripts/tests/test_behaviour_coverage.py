#!/usr/bin/env python3
"""Tests for scripts/behaviour-coverage.py: what counts as engine code."""
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location(
    "behaviour_coverage", Path(__file__).resolve().parents[1] / "behaviour-coverage.py")
bc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bc)

SRC = '''use x::ItemKindId;
fn real() { let _ = ItemKindId::REAL; let s = "}"; let c = '{'; }
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn t() { assert_eq!(f("wand of digging"), 1); let b = '}'; let s = "{ no"; }
}
#[cfg(test)]
mod more_tests;
#[cfg(test)]
fn helper() { ItemKindId::HELPER; }
#[cfg(not(test))]
fn also_real() { ItemKindId::ALSO; }
fn after() { ItemKindId::AFTER; }
'''


class StripCfgTest(unittest.TestCase):
    def test_inline_test_items_do_not_count(self):
        out = bc.strip_cfg_test(SRC)
        for kept in ("ItemKindId::REAL", "ItemKindId::ALSO", "ItemKindId::AFTER", "fn after"):
            self.assertIn(kept, out)
        for gone in ("wand of digging", "mod tests", "more_tests", "ItemKindId::HELPER"):
            self.assertNotIn(gone, out)

    def test_text_without_cfg_test_is_unchanged(self):
        self.assertEqual(bc.strip_cfg_test("fn a() {}\n"), "fn a() {}\n")


if __name__ == "__main__":
    unittest.main()

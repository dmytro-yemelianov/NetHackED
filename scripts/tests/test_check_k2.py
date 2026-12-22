#!/usr/bin/env python3
"""Tests for K2's checks on scratch trees: check-markers-owned, check-hear-lines, check-oracle-fields.
Each has one passing and one failing case."""
import importlib.util
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

S = Path(__file__).resolve().parents[1]


def load(name):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), S / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class Tree(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)

    def put(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)


class Markers(Tree):
    def git(self, *a):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *a], cwd=self.root, check=True, capture_output=True)

    def setUp(self):
        super().setUp()
        self.put("docs/superpowers/plans/2026-12-19-m5b-x.md", "### Task S9: repairs\n")
        self.put("crates/a/src/lib.rs", "// not modelled: old (no owner)\nfn a() {}\n")
        self.git("init", "-q")
        self.git("add", "-A")
        self.git("commit", "-qm", "base")

    def run_check(self, baseline):
        self.put("scripts/b.txt", f"{baseline}\n")
        return load("check-markers-owned").find(self.root, base="HEAD"), load("check-markers-owned")

    def test_passing_owned_marker_and_old_unowned(self):
        self.put("crates/a/src/lib.rs", "// not modelled: old (no owner)\nfn a() {}\n// not modelled: x (S9)\n// not ported: y\n// the owner is M6\n")
        (new, total, _), _ = self.run_check(1)
        self.assertEqual((new, total), ([], 1))

    def test_failing_added_marker_without_owner(self):
        self.put("crates/a/src/lib.rs", "// not modelled: old (no owner)\nfn a() {}\n// not ported: new one\n")
        (new, total, _), _ = self.run_check(1)
        self.assertEqual(new, [("crates/a/src/lib.rs", 3)])
        self.assertEqual(total, 2)  # and the count grew past the baseline of 1

    def test_base_is_the_release_after_the_last_gate(self):
        cmo = load("check-markers-owned")
        self.assertIsNone(cmo.last_base_tag(self.root))  # no tag: rule (1) is skipped
        self.git("tag", "m5-gate-3")
        self.put("crates/a/src/lib.rs", "// not modelled: old (no owner)\nfn a() {}\n// not ported: released\n")
        self.git("commit", "-qam", "close")
        self.git("tag", "v0.9.0")
        self.git("checkout", "-qb", "side", "HEAD~1")
        self.git("commit", "-q", "--allow-empty", "-m", "side")
        self.git("tag", "m9-gate-0")  # a tag HEAD of the main line does not reach
        self.git("checkout", "-q", "-")
        self.assertEqual(cmo.last_base_tag(self.root), "v0.9.0")


class Hear(Tree):
    I18N = 'pub fn faint(l: Locale) -> &\'static str { match l { Locale::En => "You hear a faint noise.", _ => "x" } }\n'

    def test_passing(self):
        self.put("crates/nethacked-i18n/src/a.rs", self.I18N)
        self.put("crates/nethacked-sim/src/b.rs", "fn ok(&self) { if self.deaf() && !self.unaware() { return; } Messages::faint(l); }\nfn ok2(&self) { self.you_hear(); Messages::faint(l); }\n")
        self.assertEqual(load("check-hear-lines").find(self.root), [])

    def test_the_hearing_argument(self):
        self.put("crates/nethacked-i18n/src/a.rs", "pub fn faint(how: Hearing, l: Locale) -> String { let you = Messages::you_hear(how, l); format!(\"{you} a noise.\") }\n")
        self.put("crates/nethacked-sim/src/b.rs", "fn ok(&self) { if !self.deaf() { Messages::faint(self.hearing(), l); } }\nfn bad(&self) { if !self.deaf() { Messages::faint(Hearing::Plainly, l); } }\n")
        self.assertEqual(load("check-hear-lines").find(self.root), [("crates/nethacked-sim/src/b.rs", 2, "bad", "faint")])

    def test_failing(self):
        self.put("crates/nethacked-i18n/src/a.rs", self.I18N)
        self.put("crates/nethacked-sim/src/b.rs", "fn bad(&self) { Messages::faint(l); }\n")
        self.assertEqual(load("check-hear-lines").find(self.root), [("crates/nethacked-sim/src/b.rs", 1, "bad", "faint")])


    def test_failing_one_hear_arm_among_others(self):  # GR12-13
        self.put("crates/nethacked-i18n/src/a.rs", 'pub fn mixed(w: u8) -> &\'static str { match w { 0 => "You chuckle.", _ => "You hear laughter." } }\n')
        self.put("crates/nethacked-sim/src/b.rs", "fn bad(&self) { Messages::mixed(1); }\n")
        self.assertEqual(load("check-hear-lines").find(self.root), [("crates/nethacked-sim/src/b.rs", 1, "bad", "mixed")])


class Fields(Tree):
    H = '#define X\nstatic void\norc_hero_text(OSB *b)\n{\n    osb_f(b, "hero x=%d multi=%d "\n "ulevel=%d", 1, 2, 3);\n    osb_put(b, " multi_reason=");\n}\n'
    M = '\nstatic void\norc_mon_text(OSB *b)\n{\n    osb_f(b, "mon %u mnum=%d", 1, 2);\n    MF(mburied);\n}\n'

    def build(self, hero_rs, mon_rs):
        self.put("docs/superpowers/plans/2026-12-19-m5b-x.md", "### Task S9: r\n")
        self.put("scripts/oracle/oraclestate.h", self.H + self.M)
        self.put("crates/nethacked-sim/src/oracle/hero.rs", hero_rs)
        self.put("crates/nethacked-sim/src/oracle/hero_state.rs", 'const HELD: [&str; 1] = [\n    "multi_reason",\n];\n')
        self.put("crates/nethacked-sim/src/oracle/mon_fields.rs", mon_rs)
        self.put("crates/nethacked-sim/src/oracle/shop_state.rs", 'const NUMS3: [(&str, Get, Set); 0] = [\n];\nconst ROOM_LISTS: [&str; 0] = [];\n')
        return [(a, b) for a, b, _ in load("check-oracle-fields").find(self.root)]

    NUMS = 'const NUMS: [(&str, Get, Set); 2] = [\n    ("x", a, b),\n    ("multi", a, b),\n];\nconst NUMS2: [(&str, Get, Set); 1] = [\n    ("ulevel", a, b),\n];\n'
    SK = "const SKIPPED_HERO_FIELDS: [&str; 0] = [\n];\nconst SKIPPED_HERO_FLAGS: [&str; 0] = [\n];\n"

    def test_passing(self):
        found = self.build(self.NUMS + self.SK, 'const SKIPPED_MON_FIELDS: [&str; 1] = [\n    // buried monsters, M6\n    "mburied",\n];\n')
        self.assertEqual(found, [])

    def test_failing(self):
        loop = "fn f() { if [\"multi\"].contains(field) {\n continue;\n } }\n"
        found = self.build(self.NUMS + loop + self.SK, 'const SKIPPED_MON_FIELDS: [&str; 1] = [\n    // nobody reads it\n    "mburied",\n];\n')
        self.assertEqual(found, [("hero", "multi"), ("mon", "mburied")])

    def test_bare_card_id_is_no_owner(self):  # GR12-12
        sk = 'const SKIPPED_HERO_FIELDS: [&str; 1] = [\n    // clone_mon reads it (S9 `clone_mon`)\n    "multi",\n];\nconst SKIPPED_HERO_FLAGS: [&str; 0] = [\n];\n'
        nums = 'const NUMS: [(&str, Get, Set); 1] = [\n    ("x", a, b),\n];\nconst NUMS2: [(&str, Get, Set); 1] = [\n    ("ulevel", a, b),\n];\n'
        mon = 'const SKIPPED_MON_FIELDS: [&str; 1] = [\n    // buried monsters, M6\n    "mburied",\n];\n'
        self.assertEqual(self.build(nums + sk, mon), [("hero", "multi")])
        self.assertEqual(self.build(nums + sk.replace("(S9 ", "(card S9 "), mon), [])


if __name__ == "__main__":
    unittest.main()

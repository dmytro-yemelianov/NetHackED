#!/usr/bin/env python3
"""Tests of the merge attributes of .gitattributes, each on a throwaway repository in a temporary directory:
two branches that add different lines at the same place merge without a conflict (union), and a golden
file takes our side (regen). The map's loader refuses two entries of one key."""
import importlib.util
import os
import shutil
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("c_expr", REPO / "scripts" / "plan" / "c_expr.py")
c_expr = importlib.util.module_from_spec(spec)
spec.loader.exec_module(c_expr)

UNION = ["scripts/plan/c_rust_map.toml", "crates/nethacked-sim/tests/all/main.rs",
         "crates/nethacked-i18n/src/monster_lines.rs"]
GOLDEN = "crates/nethacked-agent/tests/golden_determinism.rs"


class Attributes(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)
        self.git("init", "-q", "-b", "main")
        shutil.copy(REPO / ".gitattributes", self.root / ".gitattributes")
        # the driver that scripts/setup-merge-driver.sh defines, in this repository only
        self.git("config", "merge.regen.driver", "true")
        self.git("config", "user.name", "t")
        self.git("config", "user.email", "t@t")

    def git(self, *args, check=True):
        return subprocess.run(["git", "-C", str(self.root), *args], check=check, capture_output=True, text=True)

    def commit(self, path, text, msg):
        p = self.root / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-qm", msg)

    def two_branches(self, path, base, ours, theirs):
        self.commit(path, base, "base")
        self.git("checkout", "-q", "-b", "other")
        self.commit(path, theirs, "theirs")
        self.git("checkout", "-q", "main")
        self.commit(path, ours, "ours")
        return self.git("merge", "--no-edit", "other", check=False)

    def test_the_lists_keep_both_sides_lines(self):
        for path in UNION:
            with self.subTest(path=path):
                self.setUp()
                r = self.two_branches(path, "mod a;\n\nmod z;\n", "mod a;\nmod ours;\n\nmod z;\n",
                                      "mod a;\nmod theirs;\n\nmod z;\n")
                self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
                text = (self.root / path).read_text()
                self.assertIn("mod ours;", text)
                self.assertIn("mod theirs;", text)

    def test_without_the_attribute_the_same_merge_conflicts(self):
        (self.root / ".gitattributes").write_text("")
        self.git("add", "-A")
        r = self.two_branches("a/list.rs", "mod a;\n\nmod z;\n", "mod a;\nmod ours;\n\nmod z;\n",
                              "mod a;\nmod theirs;\n\nmod z;\n")
        self.assertNotEqual(r.returncode, 0)

    def test_the_goldens_take_our_side(self):
        r = self.two_branches(GOLDEN, 'const A: u64 = 1;\n', 'const A: u64 = 2;\n', 'const A: u64 = 3;\n')
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual((self.root / GOLDEN).read_text(), 'const A: u64 = 2;\n')

    def test_the_repository_marks_each_path(self):
        out = subprocess.run(["git", "-C", str(REPO), "check-attr", "merge", "--", *UNION, GOLDEN],
                             capture_output=True, text=True).stdout
        for path in UNION:
            self.assertIn(f"{path}: merge: union", out)
        self.assertIn(f"{GOLDEN}: merge: regen", out)

    def test_the_map_refuses_two_entries_of_one_key(self):
        p = self.root / "map.toml"
        p.write_text('[global]\n"u.ux" = { rust = "a" }\n"u.ux" = { rust = "b" }\n')
        with self.assertRaises(tomllib.TOMLDecodeError):
            c_expr.CMap(p)
        self.assertGreater(len(list(c_expr.CMap().entries())), 100)  # the repository's own map loads


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests for scripts/milestones.py: the current milestone and the trunk, read from the repository."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import milestones as ms  # noqa: E402


def touch(root, folder, *names):
    d = Path(root) / folder
    d.mkdir(parents=True, exist_ok=True)
    for n in names:
        (d / n).write_text("# x\n")


class Current(unittest.TestCase):
    def setUp(self):
        self._t = tempfile.TemporaryDirectory()
        self.root = Path(self._t.name)
        self.addCleanup(self._t.cleanup)
        touch(self.root, "docs/superpowers/plans", "2026-12-11-m4-identification.md", "2026-10-04-fidelity-d1.md")
        touch(self.root, "docs/superpowers/specs", "2026-12-11-m4-identification-design.md", "2026-12-09-logic-map-design.md")

    def names(self):
        return [p.name for p in ms.current_files(self.root)]

    def test_parse(self):
        self.assertEqual(ms.parse("2026-12-13-m5a-monsters.md"), (5, "a"))
        self.assertEqual(ms.parse("2026-12-11-m4-identification-design.md"), (4, ""))
        self.assertIsNone(ms.parse("2026-10-04-fidelity-d1.md"))
        self.assertIsNone(ms.parse("2026-12-09-logic-map-single-core-design.md"))

    def test_current_is_the_m4_files_today(self):
        self.assertEqual(ms.current(self.root), 4)
        self.assertEqual(self.names(), ["2026-12-11-m4-identification.md", "2026-12-11-m4-identification-design.md"])

    def test_a_spec_without_a_plan_makes_its_milestone_current(self):
        touch(self.root, "docs/superpowers/specs", "2026-12-13-m5a-monsters-design.md")
        self.assertEqual(ms.current(self.root), 5)
        self.assertEqual(self.names(), ["2026-12-13-m5a-monsters-design.md"])

    def test_all_parts_of_the_milestone_are_current(self):
        touch(self.root, "docs/superpowers/specs", "2026-12-13-m5a-monsters-design.md", "2026-12-13-m5b-x-design.md")
        touch(self.root, "docs/superpowers/plans", "2026-12-13-m5a-monsters.md")
        self.assertEqual(self.names(), ["2026-12-13-m5a-monsters.md", "2026-12-13-m5a-monsters-design.md",
                                        "2026-12-13-m5b-x-design.md"])

    def test_milestone_10_is_newer_than_9(self):
        touch(self.root, "docs/superpowers/plans", "2027-01-01-m9-a.md", "2027-02-01-m10-b.md")
        self.assertEqual(ms.current(self.root), 10)

    def test_plans_skip_m1_and_sort(self):
        touch(self.root, "docs/superpowers/plans", "2026-12-09-m1-core.md", "2026-12-13-m5b-b.md", "2026-12-13-m5a-a.md")
        self.assertEqual([p.name for p in ms.plans(self.root)],
                         ["2026-12-11-m4-identification.md", "2026-12-13-m5a-a.md", "2026-12-13-m5b-b.md"])

    def test_no_files_no_milestone(self):
        self.assertIsNone(ms.current(self.root / "nowhere"))
        self.assertEqual(ms.current_files(self.root / "nowhere"), [])


class Trunk(unittest.TestCase):
    def test_trunk_is_the_branch_of_the_main_checkout_not_of_the_worktree(self):
        with tempfile.TemporaryDirectory() as t:
            main, wt = Path(t) / "main", Path(t) / "wt"
            g = lambda *a, cwd=main: subprocess.run(["git", "-C", str(cwd), *a], check=True, capture_output=True)
            main.mkdir()
            g("init", "-q", "-b", "feat/m9")
            g("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x")
            g("worktree", "add", "-q", "-b", "lane/x", str(wt))
            self.assertEqual(ms.trunk(wt), "feat/m9")
            self.assertEqual(ms.trunk(main), "feat/m9")

    def test_detached_main_checkout_fails_with_the_flag_to_pass(self):
        with tempfile.TemporaryDirectory() as t:
            g = lambda *a: subprocess.run(["git", "-C", t, *a], check=True, capture_output=True)
            g("init", "-q")
            g("-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "x")
            g("checkout", "-q", "--detach")
            with self.assertRaises(SystemExit) as e:
                ms.trunk(t)
            self.assertIn("--trunk", str(e.exception))


if __name__ == "__main__":
    unittest.main()

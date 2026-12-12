#!/usr/bin/env python3
"""Tests for scripts/plan/clean_targets.py in a scratch repository."""
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "plan" / "clean_targets.py"


class Clean(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp()).resolve()
        self.addCleanup(shutil.rmtree, self.root, True)
        self.git("init", "-q", "-b", "trunk")
        (self.root / ".gitignore").write_text("target/\n")
        (self.root / "f.txt").write_text("a\n")
        self.git("add", "-A")
        self.git("commit", "-qm", "base")
        self.lane("merged")  # a branch at trunk: an ancestor of it

    def git(self, *args, cwd=None):
        p = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(cwd or self.root), *args],
                           capture_output=True, text=True)
        if p.returncode:
            raise AssertionError(p.stderr)
        return p.stdout

    def lane(self, name, target=True):
        self.git("worktree", "add", "-q", "-b", f"lane/{name}", str(self.root / ".worktrees" / name))
        wt = self.root / ".worktrees" / name
        if target:
            (wt / "target/debug").mkdir(parents=True)
            (wt / "target/debug/big.bin").write_bytes(b"x" * 100_000)
        return wt

    def run_tool(self, *args, idle="0"):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root), "--into", "trunk", "--idle", idle, *args],
                              capture_output=True, text=True)

    def age(self, wt, minutes):
        """Make the worktree's git files and build dirs `minutes` old."""
        gitdir = Path(self.git("rev-parse", "--absolute-git-dir", cwd=wt).strip())
        old = time.time() - minutes * 60
        for p in (gitdir / "index", gitdir / "HEAD", gitdir / "logs/HEAD", wt / "target", wt / "target/debug"):
            if p.exists():
                os.utime(p, (old, old))

    def test_dry_run_deletes_nothing(self):
        p = self.run_tool("merged")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertIn("would delete", p.stdout)
        self.assertIn("dry run", p.stdout)
        self.assertTrue((self.root / ".worktrees/merged/target/debug/big.bin").exists())

    def test_yes_deletes_the_target_only(self):
        wt = self.root / ".worktrees/merged"
        p = self.run_tool("merged", "--yes")
        self.assertEqual(p.returncode, 0, p.stdout + p.stderr)
        self.assertFalse((wt / "target").exists())
        self.assertTrue((wt / "f.txt").exists() and (wt / ".git").exists())
        self.assertIn("lane/merged", self.git("branch", "--list", "lane/merged"))
        self.assertIn("merged", self.git("worktree", "list"))

    def test_lane_prefix_is_accepted(self):
        self.assertEqual(self.run_tool("lane/merged", "--yes").returncode, 0)
        self.assertFalse((self.root / ".worktrees/merged/target").exists())

    def test_refuses_an_unmerged_branch(self):
        wt = self.lane("work")
        (wt / "g.txt").write_text("b\n")
        self.git("add", "-A", cwd=wt)
        self.git("commit", "-qm", "work", cwd=wt)
        p = self.run_tool("work", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertIn("not merged", p.stdout)
        self.assertTrue((wt / "target").exists())

    def test_refuses_a_dirty_worktree(self):
        wt = self.lane("dirty")
        (wt / "f.txt").write_text("changed\n")
        p = self.run_tool("dirty", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertIn("not clean", p.stdout)
        self.assertTrue((wt / "target").exists())

    def test_refuses_untracked_file(self):
        wt = self.lane("untracked")
        (wt / "new.txt").write_text("n\n")
        self.assertIn("not clean", self.run_tool("untracked", "--yes").stdout)

    def test_refuses_a_busy_worktree(self):
        wt = self.lane("busy")
        proc = subprocess.Popen(["sleep", "30"], cwd=wt)
        self.addCleanup(proc.wait)
        self.addCleanup(proc.terminate)
        time.sleep(0.5)
        p = self.run_tool("busy", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertIn(f"pid {proc.pid}", p.stdout)
        self.assertTrue((wt / "target").exists())

    def test_refuses_a_process_with_the_path_in_its_command_line(self):
        wt = self.lane("cmdline")
        proc = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(30)", str(wt)], cwd=self.root)
        self.addCleanup(proc.wait)
        self.addCleanup(proc.terminate)
        time.sleep(0.5)
        p = self.run_tool("cmdline", "--yes")
        self.assertIn("command line", p.stdout)
        self.assertTrue((wt / "target").exists())

    def test_refuses_a_linked_target(self):
        wt = self.lane("linked", target=False)
        elsewhere = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, elsewhere, True)
        (elsewhere / "keep.txt").write_text("k\n")
        (wt / "target").symlink_to(elsewhere)
        p = self.run_tool("linked", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertIn("target is a link", p.stdout)
        self.assertTrue((elsewhere / "keep.txt").exists())

    def test_refuses_a_linked_worktree(self):
        real = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, real, True)
        (real / "target").mkdir()
        (real / "target/keep.txt").write_text("k\n")
        (real / ".git").write_text("gitdir: nowhere\n")
        (self.root / ".worktrees/alias").symlink_to(real)
        p = self.run_tool("alias", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertIn("link", p.stdout)
        self.assertTrue((real / "target/keep.txt").exists())

    def test_refuses_names_that_leave_the_worktrees_folder(self):
        outside = self.root / "target"
        outside.mkdir()
        for name in ("..", "../merged", ".", "a/b"):
            p = self.run_tool(name, "--yes")
            self.assertEqual(p.returncode, 1, name)
            self.assertIn("not a lane name", p.stdout)
        self.assertTrue(outside.exists())

    def test_unknown_lane_and_unknown_trunk(self):
        self.assertIn("no worktree", self.run_tool("nope").stdout)
        p = subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root), "--into", "nobranch", "merged", "--yes"],
                           capture_output=True, text=True)
        self.assertIn("no such branch", p.stdout)
        self.assertTrue((self.root / ".worktrees/merged/target").exists())

    def test_a_lane_without_target_is_not_an_error(self):
        self.lane("empty", target=False)
        p = self.run_tool("empty", "--yes")
        self.assertEqual(p.returncode, 0)
        self.assertIn("no target/", p.stdout)

    def test_one_refusal_does_not_stop_the_others(self):
        wt = self.lane("dirty")
        (wt / "f.txt").write_text("changed\n")
        p = self.run_tool("dirty", "merged", "--yes")
        self.assertEqual(p.returncode, 1)
        self.assertFalse((self.root / ".worktrees/merged/target").exists())
        self.assertTrue((wt / "target").exists())

    def test_refuses_a_lane_written_to_lately(self):
        wt = self.root / ".worktrees/merged"
        self.age(wt, 5)
        p = self.run_tool("merged", "--yes", idle="30")
        self.assertEqual(p.returncode, 1)
        self.assertIn("written 5 min ago", p.stdout)
        self.assertTrue((wt / "target").exists())
        self.age(wt, 45)
        self.assertEqual(self.run_tool("merged", "--yes", idle="30").returncode, 0)
        self.assertFalse((wt / "target").exists())

    def test_asking_does_not_make_a_lane_look_busy(self):
        wt = self.root / ".worktrees/merged"
        self.age(wt, 45)
        for _ in range(2):  # a listing, then a dry run: neither may touch the lane
            self.assertEqual(self.run_tool(idle="30").returncode, 0)
            self.assertEqual(self.run_tool("merged", idle="30").returncode, 0)

    def test_listing_without_a_lane(self):
        wt = self.lane("dirty")
        (wt / "f.txt").write_text("changed\n")
        p = self.run_tool()
        self.assertEqual(p.returncode, 0)
        self.assertRegex(p.stdout, r"merged\s+lane/merged\s+\S+ \S+\s+can be cleaned")
        self.assertRegex(p.stdout, r"dirty\s+lane/dirty .*refused: not clean")
        self.assertTrue((wt / "target").exists())


if __name__ == "__main__":
    unittest.main()

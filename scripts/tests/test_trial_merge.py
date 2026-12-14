"""Tests of scripts/plan/trial_merge.sh on a toy repository with two lanes: one clean, one in conflict."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parents[1] / "plan" / "trial_merge.sh"
FAKE_TESTS = r"""
echo "     Running unittests src/lib.rs (target/debug/deps/toy_sim-abc123)"
echo "test a_ok ... ok"
echo "test a_bad ... FAILED"
echo "     Running tests/pets.rs (target/debug/deps/pets-def456)"
echo "test pet_gets_a_name ... FAILED"
exit 101
"""


def git(cwd, *args):
    subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", *args], cwd=cwd, check=True,
                   capture_output=True, text=True)


class TrialMerge(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name) / "repo"
        self.repo.mkdir()
        git(self.repo, "init", "-q", "-b", "main")
        (self.repo / "a.txt").write_text("one\n")
        (self.repo / "b.txt").write_text("b\n")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "base")
        for lane, name, text in (("clean", "c.txt", "c\n"), ("edit", "a.txt", "two\n"), ("clash", "a.txt", "three\n")):
            git(self.repo, "checkout", "-q", "-b", f"lane/{lane}", "main")
            (self.repo / name).write_text(text)
            git(self.repo, "add", "-A")
            git(self.repo, "commit", "-q", "-m", lane)
        git(self.repo, "checkout", "-q", "main")

    def tearDown(self):
        self.tmp.cleanup()

    def run_tool(self, *args, cmd="true"):
        env = dict(os.environ, TRIAL_MERGE_TEST_CMD=cmd, TRIAL_MERGE_DIR=self.tmp.name)
        return subprocess.run(["bash", str(TOOL), *args], cwd=self.repo, capture_output=True, text=True, env=env)

    def left_over(self):
        trial = [p.name for p in Path(self.tmp.name).iterdir() if p.name.startswith("trial-merge")]
        wts = subprocess.run(["git", "worktree", "list"], cwd=self.repo, capture_output=True, text=True).stdout
        return trial, wts.strip().splitlines()

    def test_clean_lanes_merge_and_pass(self):
        r = self.run_tool("main", "clean", "edit")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("merged lane/clean", r.stdout)
        self.assertIn("merged lane/edit", r.stdout)
        self.assertIn("all tests pass", r.stdout)
        trial, wts = self.left_over()
        self.assertEqual(trial, [])
        self.assertEqual(len(wts), 1)

    def test_a_conflict_names_the_lane_and_the_file_and_stops(self):
        r = self.run_tool("main", "clean", "edit", "clash")
        self.assertEqual(r.returncode, 2)
        self.assertIn("conflict merging lane/clash", r.stderr)
        self.assertIn("a.txt", r.stderr)
        self.assertNotIn("all tests pass", r.stdout)
        trial, wts = self.left_over()
        self.assertEqual(trial, [])
        self.assertEqual(len(wts), 1)
        self.assertEqual(subprocess.run(["git", "branch", "--show-current"], cwd=self.repo, capture_output=True,
                                        text=True).stdout.strip(), "main")

    def test_failing_tests_are_listed_by_binary(self):
        r = self.run_tool("main", "clean", cmd=FAKE_TESTS)
        self.assertEqual(r.returncode, 1)
        self.assertIn("toy_sim-abc123 (unittests src/lib.rs): 1 failed", r.stdout)
        self.assertIn("    a_bad", r.stdout)
        self.assertIn("pets-def456 (tests/pets.rs): 1 failed", r.stdout)
        self.assertIn("    pet_gets_a_name", r.stdout)
        self.assertNotIn("a_ok", r.stdout)
        self.assertIn("2 failing tests in 2 binaries", r.stdout)
        self.assertEqual(self.left_over()[0], [])

    def test_usage_and_unknown_names(self):
        self.assertEqual(self.run_tool("main").returncode, 3)
        self.assertEqual(self.run_tool("main", "nope").returncode, 3)
        self.assertEqual(self.run_tool("nobase", "clean").returncode, 3)


if __name__ == "__main__":
    unittest.main()

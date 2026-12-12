#!/usr/bin/env python3
"""Tests of scripts/plan/lane_collisions.py on a throwaway git repository."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "scripts" / "plan" / "lane_collisions.py"

BASE = {"crates/a/src/lib.rs": "pub struct W;\nimpl W {\n    pub fn keep(&self) {}\n}\n"}


def git(d, *args):
    env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t",
           "GIT_COMMITTER_EMAIL": "t@t", "PATH": "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin"}
    r = subprocess.run(["git", "-C", d, *args], capture_output=True, text=True, env=env)
    assert r.returncode == 0, r.stderr
    return r.stdout


def commit(d, branch, files, start="base"):
    git(d, "checkout", "-q", "-B", branch, start)
    for path, text in files.items():
        p = Path(d) / path
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
    git(d, "add", "-A")
    git(d, "commit", "-q", "-m", branch)


def run(d, *branches):
    return subprocess.run([sys.executable, str(TOOL), "base", *branches, "--repo", d], capture_output=True, text=True)


class Collisions(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.d = self.tmp.name
        git(self.d, "init", "-q", "-b", "main")
        for path, text in BASE.items():
            p = Path(self.d) / path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
        git(self.d, "add", "-A")
        git(self.d, "commit", "-q", "-m", "base")
        git(self.d, "tag", "base")

    def tearDown(self):
        self.tmp.cleanup()

    def test_method_and_marker_twice(self):
        one = "// C: zap.c dozap\npub fn dozap() {}\nimpl crate::W {\n    pub fn damageable(&self) -> bool { true }\n}\n"
        two = "// C: zap.c dozap\npub fn other() {}\nimpl crate::W {\n    pub fn damageable(&self) -> bool { false }\n}\n"
        commit(self.d, "x", {"crates/a/src/one.rs": one})
        commit(self.d, "y", {"crates/a/src/two.rs": two})
        r = run(self.d, "x", "y")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("zap.c dozap: x crates/a/src/one.rs:1 | y crates/a/src/two.rs:1", r.stdout)
        self.assertIn("a damageable: x crates/a/src/one.rs:4 (impl:crate::W) | y crates/a/src/two.rs:4 (impl:crate::W)", r.stdout)
        self.assertIn("x + y: clean", r.stdout)

    def test_clean_when_names_differ_and_tests_ignored(self):
        commit(self.d, "x", {"crates/a/src/one.rs": "// C: a.c f\npub fn f() {}\n",
                             "crates/a/tests/t.rs": "fn same() {}\n"})
        commit(self.d, "y", {"crates/a/src/two.rs": "// C: a.c g\npub fn g() {}\n#[cfg(test)]\nmod tests {\n    fn same() {}\n}\n",
                             "crates/a/tests/t.rs": "fn same() {}\n"})
        r = run(self.d, "x", "y")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_trait_impl_and_common_names_ignored(self):
        body = "impl Default for crate::W {\n    fn default() -> Self { crate::W }\n}\nimpl std::fmt::Display for crate::W {\n    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { Ok(()) }\n    fn shared_name(&self) {}\n}\n"
        commit(self.d, "x", {"crates/a/src/one.rs": body})
        commit(self.d, "y", {"crates/a/src/two.rs": body})
        self.assertEqual(run(self.d, "x", "y").returncode, 0)

    def test_shared_commit_is_not_a_collision_and_conflict_listed(self):
        commit(self.d, "x", {"crates/a/src/shared.rs": "pub fn shared_fn() {}\n", "crates/a/src/c.rs": "one\n"})
        git(self.d, "branch", "joined", "x")
        commit(self.d, "y", {"crates/a/src/c.rs": "two\n"}, start="x")
        commit(self.d, "z", {"crates/a/src/c.rs": "three\n"}, start="x")
        r = run(self.d, "y", "z")
        self.assertEqual(r.returncode, 0, r.stdout)
        self.assertIn("crates/a/src/c.rs", r.stdout)
        self.assertIn("1 conflicting file(s)", r.stdout)

    def test_copy_twice_on_one_branch(self):
        commit(self.d, "x", {"crates/a/src/one.rs": "pub fn dup() {}\n", "crates/a/src/two.rs": "fn dup() {}\n"})
        commit(self.d, "y", {"crates/a/src/other.rs": "pub fn zzz() {}\n"})
        r = run(self.d, "x", "y")
        self.assertEqual(r.returncode, 1)
        self.assertIn("a dup: x crates/a/src/one.rs:1 | crates/a/src/two.rs:1", r.stdout)

    def test_unknown_branch(self):
        self.assertEqual(run(self.d, "nope", "x").returncode, 2)


if __name__ == "__main__":
    unittest.main()

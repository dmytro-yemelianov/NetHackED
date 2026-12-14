#!/usr/bin/env python3
"""Tests for scripts/hooks and scripts/setup-hooks.sh in a scratch repository."""
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parents[1]
LIB = "crates/c1/src/lib.rs"


def fn(name, lines):
    body = "".join(f"    let _x{i} = {i};\n" for i in range(lines - 2))
    return f"fn {name}() {{\n{body}}}\n"


class Hooks(unittest.TestCase):
    def setUp(self):
        self.repo = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.repo, True)
        self.git("init", "-q", "-b", "main")
        (self.repo / "scripts").mkdir()
        shutil.copytree(SCRIPTS / "hooks", self.repo / "scripts/hooks")
        for f in ("check-code-shape.py", "check-test-weakening.py", "setup-hooks.sh"):
            shutil.copy(SCRIPTS / f, self.repo / "scripts" / f)
        (self.repo / "scripts/code-shape-exempt.txt").write_text("")
        (self.repo / "crates/c1/src").mkdir(parents=True)
        (self.repo / LIB).write_text(fn("small", 10))
        self.git("add", "-A")
        self.git("commit", "-q", "--no-verify", "-m", "base")
        self.git("update-ref", "refs/remotes/origin/main", "HEAD")  # the base ref
        subprocess.run(["bash", "scripts/setup-hooks.sh"], cwd=self.repo, check=True, capture_output=True)

    def git(self, *args, check=True):
        p = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(self.repo), *args],
                           capture_output=True, text=True)
        if check and p.returncode:
            raise AssertionError(p.stderr)
        return p

    def commit(self, msg="c"):
        self.git("add", "-A")
        return self.git("commit", "-q", "-m", msg, check=False)

    def test_hooks_path_is_relative(self):
        self.assertEqual(self.git("config", "core.hooksPath").stdout.strip(), "scripts/hooks")

    def test_long_function_stops_the_commit(self):
        (self.repo / LIB).write_text(fn("big", 70))
        p = self.commit()
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("fn big is 70 lines", p.stderr)
        self.assertEqual(self.git("log", "--oneline").stdout.count("\n"), 1)

    def test_no_verify_skips(self):
        (self.repo / LIB).write_text(fn("big", 70))
        self.git("add", "-A")
        self.assertEqual(self.git("commit", "-q", "--no-verify", "-m", "x", check=False).returncode, 0)

    def test_documents_run_nothing(self):
        (self.repo / "scripts/check-code-shape.py").write_text("raise SystemExit(1)\n")  # would block
        (self.repo / "README.md").write_text("hello\n")
        p = self.commit()
        self.assertEqual(p.returncode, 0, p.stderr)

    def test_short_function_passes(self):
        (self.repo / LIB).write_text(fn("small", 30))
        self.assertEqual(self.commit().returncode, 0)

    def test_merge_commit_is_checked(self):
        self.git("checkout", "-q", "-b", "side")
        (self.repo / "crates/c1/src/side.rs").write_text(fn("big", 70))
        self.git("add", "-A")
        self.git("commit", "-q", "--no-verify", "-m", "side")
        self.git("checkout", "-q", "main")
        (self.repo / "README.md").write_text("x\n")
        self.commit("main work")
        p = self.git("merge", "--no-ff", "-m", "merge side", "side", check=False)
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("pre-merge-commit: code shape check failed", p.stderr)
        self.assertIn("fn big", p.stderr)

    def test_error_of_the_hook_only_warns(self):
        self.git("update-ref", "-d", "refs/remotes/origin/main")
        (self.repo / LIB).write_text(fn("big", 70))
        p = self.commit()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("origin/main not found", p.stderr)

    def test_missing_python_only_warns(self):
        (self.repo / LIB).write_text(fn("big", 70))
        self.git("add", "-A")
        bin_ = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, bin_, True)
        for tool in ("git", "bash", "grep", "dirname", "env", "cat", "head", "sh"):
            w = shutil.which(tool)
            if w:
                (bin_ / tool).symlink_to(w)
        env = dict(os.environ, PATH=str(bin_))
        p = subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(self.repo),
                            "commit", "-q", "-m", "x"], capture_output=True, text=True, env=env)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("python3 not found", p.stderr)

    def test_script_failure_only_warns(self):
        (self.repo / "scripts/check-code-shape.py").write_text("import sys\nsys.exit(2)\n")
        (self.repo / LIB).write_text(fn("big", 70))
        p = self.commit()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("warning", p.stderr)

    def test_branch_without_the_folder_commits(self):
        self.git("checkout", "-q", "-b", "old")
        self.git("rm", "-rq", "scripts/hooks")
        self.git("commit", "-q", "--no-verify", "-m", "no hooks")
        (self.repo / LIB).write_text(fn("big", 70))
        self.assertEqual(self.commit().returncode, 0)

    def test_old_hook_still_runs(self):
        old = self.repo / ".git/hooks/pre-commit"
        old.write_text("#!/bin/sh\necho old-hook-ran >&2\nexit 1\n")
        old.chmod(0o755)
        (self.repo / "README.md").write_text("x\n")
        p = self.commit()
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("old-hook-ran", p.stderr)

    def test_setup_refuses_other_hooks_path(self):
        self.git("config", "core.hooksPath", "elsewhere")
        p = subprocess.run(["bash", "scripts/setup-hooks.sh"], cwd=self.repo, capture_output=True, text=True)
        self.assertNotEqual(p.returncode, 0)
        self.assertEqual(self.git("config", "core.hooksPath").stdout.strip(), "elsewhere")

    def test_commit_msg_wants_the_trailer(self):
        t = "crates/c1/tests/t.rs"
        (self.repo / "crates/c1/tests").mkdir()
        (self.repo / t).write_text("#[test]\nfn t1() {\n    assert!(true);\n}\n")
        self.assertEqual(self.commit().returncode, 0)
        (self.repo / t).write_text("#[test]\nfn t1() {\n}\n")
        p = self.commit("weaker")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("without a trailer", p.stderr)
        self.assertIn("t1: assert! removed", p.stderr)
        self.assertEqual(self.commit("weaker\n\nTest-change: t1: it asserted nothing").returncode, 0)

    def test_commit_msg_fault_only_warns(self):
        (self.repo / "scripts/check-test-weakening.py").write_text("import sys\nsys.exit(2)\n")
        (self.repo / "crates/c1/tests").mkdir()
        (self.repo / "crates/c1/tests/t.rs").write_text("#[test]\nfn t1() {}\n")
        p = self.commit()
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertIn("commit-msg: warning", p.stderr)

    def remote(self):
        bare = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, bare, True)
        subprocess.run(["git", "init", "-q", "--bare", str(bare)], check=True)
        self.git("remote", "add", "origin", str(bare))
        return bare

    def push(self, ref, **env):
        e = dict(os.environ, **env)
        return subprocess.run(["git", "-C", str(self.repo), "push", "-q", "origin", ref],
                              capture_output=True, text=True, env=e)

    def stamp(self):
        common = Path(self.git("rev-parse", "--path-format=absolute", "--git-common-dir").stdout.strip())
        d = common / "nethacked-checked"
        d.mkdir(exist_ok=True)
        (d / self.git("rev-parse", "HEAD").stdout.strip()).write_text("now\n")

    def test_pre_push_refuses_gate_and_release_tags(self):
        bare = self.remote()
        for tag in ("m5-gate-3", "v0.9.0"):
            self.git("tag", tag)
            p = self.push(f"refs/tags/{tag}")
            self.assertNotEqual(p.returncode, 0)
            self.assertIn("NETHACKED_TAG_PUSH=1", p.stderr)
            self.assertEqual(self.push(f"refs/tags/{tag}", NETHACKED_TAG_PUSH="1").returncode, 0)
            self.assertIn(tag, subprocess.run(["git", "-C", str(bare), "tag"], capture_output=True, text=True).stdout)

    def test_pre_push_other_tags_pass(self):
        self.remote()
        self.git("tag", "scratch")
        self.assertEqual(self.push("refs/tags/scratch").returncode, 0)

    def test_pre_push_refuses_unchecked_head(self):
        self.remote()
        self.git("branch", "feat/x")
        p = self.push("feat/x")
        self.assertNotEqual(p.returncode, 0)
        self.assertIn("no stamp", p.stderr)
        self.assertIn("NETHACKED_PUSH_UNCHECKED=1", p.stderr)
        p = self.push("main")
        self.assertNotEqual(p.returncode, 0)

    def test_pre_push_accepts_a_stamped_head_or_the_variable(self):
        self.remote()
        self.git("branch", "feat/x")
        self.assertEqual(self.push("feat/x", NETHACKED_PUSH_UNCHECKED="1").returncode, 0)
        (self.repo / "README.md").write_text("x\n")
        self.commit("more")
        self.assertNotEqual(self.push("main").returncode, 0)
        self.stamp()
        self.assertEqual(self.push("main").returncode, 0)

    def test_pre_push_lane_branches_need_no_stamp(self):
        self.remote()
        self.git("branch", "lane/x")
        self.assertEqual(self.push("lane/x").returncode, 0)

    def test_setup_installs_the_new_hooks(self):
        for h in ("commit-msg", "pre-push"):
            self.assertTrue(os.access(self.repo / "scripts/hooks" / h, os.X_OK), h)


if __name__ == "__main__":
    unittest.main()

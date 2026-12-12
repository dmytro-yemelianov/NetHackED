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
        for f in ("check-code-shape.py", "setup-hooks.sh"):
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


if __name__ == "__main__":
    unittest.main()

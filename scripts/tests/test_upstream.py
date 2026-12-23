#!/usr/bin/env python3
"""Tests for scripts/upstream.py and the patched tree of scripts/nhversion.py, on a toy upstream and a toy port."""
import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import nhversion as nhv  # noqa: E402
import upstream as up  # noqa: E402

ALPHA = "int\nalpha(void)\n{\n    return 1;\n}\n"
BETA = "\nint\nbeta(void)\n{\n    return 1;\n}\n"
PATCHLEVEL = "#define VERSION_MAJOR 5\n#define VERSION_MINOR 0\n#define PATCHLEVEL 0\n"


def sh(cwd, *args):
    return subprocess.run(args, cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


class Upstream(unittest.TestCase):
    def setUp(self):
        t = tempfile.TemporaryDirectory()
        self.addCleanup(self.unlock, t)
        self.tmp = Path(t.name)
        env = {"NETHACKED_UPSTREAM": str(self.tmp / "cache"), "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_SYSTEM": os.devnull}
        for k in ("AUTHOR", "COMMITTER"):
            env |= {f"GIT_{k}_NAME": "t", f"GIT_{k}_EMAIL": "t@localhost"}
        p = mock.patch.dict(os.environ, env)
        p.start()
        self.addCleanup(p.stop)
        for k in ("NETHACK_SRC", "GIT_DIR", "GIT_INDEX_FILE", "GIT_WORK_TREE"):  # a hook's environment
            os.environ.pop(k, None)
        self.c = self.tmp / "c"
        self.c.mkdir()
        sh(self.c, "git", "init", "-q", "-b", "NetHack-5.0")
        self.base = self.commit("base", {"src/a.c": ALPHA + BETA, "include/patchlevel.h": PATCHLEVEL, "include/objects.h": "A\n", "doc/x": "1\n"})
        sh(self.c, "git", "tag", "NetHack-5.0.0_Released")
        self.port = self.tmp / "port"
        sh(self.tmp, "git", "clone", "-q", str(self.c), str(self.port / nhv.DEFAULT_TREE))
        self.write(self.port, {
            "upstream/pin.toml": f'repo = "{self.c}"\nbranch = "NetHack-5.0"\nbase = "NetHack-5.0.0_Released"\n'
                                 f'base_sha = "{self.base}"\ntriaged = "{self.base}"\n\n[skip]\n',
            "crates/sim/src/a.rs": "// C: a.c alpha\n",
            "docs/findings.md": "| F9 | a.c | sent: https://github.com/NetHack/NetHack/issues/77 |\n",
            f"data/{nhv.DEFAULT_DATA}/call-graph.json": json.dumps({"functions": [
                {"name": "alpha", "file": "a.c", "line": 2, "end": 5}, {"name": "beta", "file": "a.c", "line": 8, "end": 11}]})})
        (self.port / "upstream/patches").mkdir()

    @staticmethod
    def unlock(t):
        for p in Path(t.name).rglob("*"):
            if not p.is_symlink():
                p.chmod(p.stat().st_mode | 0o700)
        t.cleanup()

    def write(self, root, files):
        for rel, text in files.items():
            (root / rel).parent.mkdir(parents=True, exist_ok=True)
            (root / rel).write_text(text)

    def commit(self, msg, files):
        self.write(self.c, files)
        sh(self.c, "git", "add", "-A")
        sh(self.c, "git", "commit", "-q", "-m", msg)
        return sh(self.c, "git", "rev-parse", "HEAD")

    def up(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            try:
                code = up.main(["--root", str(self.port), *args])
            except SystemExit as e:
                code = e.code
                print(e.code)
        self.code = code
        return out.getvalue()

    def fixes(self):
        a = self.commit("fix alpha, see #77", {"src/a.c": ALPHA.replace("1", "2") + BETA, "doc/x": "2\n"})
        b = self.commit("beta", {"src/a.c": ALPHA.replace("1", "2") + BETA.replace("1", "2")})
        d = self.commit("a table", {"include/objects.h": "B\n"})
        o = self.commit("a comment", {"src/a.c": ALPHA.replace("1", "2") + BETA.replace("return 1", "return /* */ 2").replace("1", "2")})
        self.up("sync")
        return a, b, d, o

    def test_new_sorts_the_commits_by_what_they_touch(self):
        a, b, d, o = self.fixes()
        got = self.up("new")
        self.assertIn("1 ported, 1 data, 1 unported, 1 other", got)
        self.assertIn(f"{a[:10]} {sh(self.c, 'git', 'log', '-1', '--format=%cs', a)} fix alpha, see #77  [alpha]  <our F9>", got)
        self.assertEqual(got.count("```") % 2, 0)
        self.assertIn("a.rs", self.up("show", a))
        self.up("triaged", b)
        self.assertIn("0 ported, 1 data, 0 unported, 1 other", self.up("new"))
        self.assertIn("1 ported", self.up("new", "--all"))
        self.up("skip", d, "--why", 'not "ours"')
        self.assertIn("0 data", self.up("new"))
        self.assertIn("pin ok", self.up("check"))
        self.assertIn("is skipped", self.up("take", d, "--why", "x"))

    def test_take_gives_every_tool_the_patched_tree(self):
        a, b, _d, _o = self.fixes()
        self.assertEqual(nhv.tree(self.port), self.port / nhv.DEFAULT_TREE)
        self.up("take", b, a, "--why", "wrong number")   # given in the wrong order, applied in upstream's
        self.assertEqual([p.name for p in nhv.series(self.port)], [f"0001-{a[:10]}.patch", f"0002-{b[:10]}.patch"])
        t = nhv.tree(self.port)
        self.assertEqual((t / "src/a.c").read_text(), ALPHA.replace("1", "2") + BETA.replace("1", "2"))
        self.assertEqual((t / "doc/x").read_text(), "1\n")            # only what CI checks out
        self.assertFalse((t / "src/a.c").stat().st_mode & 0o222)
        self.assertEqual((t / ".nethacked-tree").read_text().strip(), t.name)
        self.assertEqual(nhv.tree(self.port), t)
        self.assertEqual((self.port / nhv.DEFAULT_TREE / "src/a.c").read_text(), ALPHA + BETA)
        self.assertIn("with 2 later upstream fixes", self.up("notes"))
        self.assertIn("pin ok", self.up("check"))
        self.assertIn("is taken", self.up("take", a, "--why", "again"))
        self.assertIn("in it, delete the patch", self.up("move", "NetHack-5.0"))

    def test_take_names_a_later_change_of_the_same_function(self):
        a, *_ = self.fixes()
        z = self.commit("follow-up", {"src/a.c": ALPHA.replace("1", "3") + BETA})
        self.up("sync")
        self.assertIn(f"look at {z[:10]} too, it changes alpha", self.up("take", a, "--why", "x"))

    def test_a_conflict_is_resolved_by_hand(self):
        self.fixes()
        z = self.commit("again", {"src/a.c": ALPHA.replace("1", "3") + BETA})
        self.up("sync")
        got = self.up("take", z, "--why", "x")
        self.assertIn("does not apply", got)
        self.assertEqual(nhv.series(self.port), [])
        d = got.strip().split("--resolved ")[-1]
        self.assertIn("conflict markers", self.up("take", z, "--why", "x", "--resolved", d))
        (Path(d) / "src/a.c").write_text(ALPHA.replace("1", "3") + BETA)
        self.up("take", z, "--why", "x", "--resolved", d)
        self.assertEqual((nhv.tree(self.port) / "src/a.c").read_text(), ALPHA.replace("1", "3") + BETA)
        self.assertFalse(Path(d).exists())

    def test_check_refuses_a_broken_series(self):
        a, b, *_ = self.fixes()
        self.up("take", a, b, "--why", "x")
        one, two = nhv.series(self.port)
        two.write_text(two.read_text().replace("-    return 1;", "-    return 9;"))
        self.assertIn("does not apply", self.up("check"))
        self.assertTrue(self.code)
        one.unlink()
        self.assertIn("number 0001", self.up("check"))
        self.assertEqual(self.code, 1)

    def test_a_release_is_announced(self):
        self.commit("5.0.1", {"include/patchlevel.h": PATCHLEVEL.replace("PATCHLEVEL 0", "PATCHLEVEL 1")})
        sh(self.c, "git", "tag", "NetHack-5.0.1_Released")
        self.assertIn("New release: NetHack-5.0.1_Released", self.up("sync"))
        got = self.up("move", "NetHack-5.0.1_Released")
        self.assertIn("trees/NetHack-5.0.1", got)
        self.assertNotIn("rehearsal", got)


class ThisRepository(unittest.TestCase):
    def test_the_pin_is_sound(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(up.check(ROOT), 0, out.getvalue())


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""check-page.sh skips (exit 77, with the reason) where node or wasm-pack is absent, and
check-all.sh runs it as its last step; check-lane.py runs the page tests also for the crate."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts"))
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("check_lane", ROOT / "scripts" / "check-lane.py")
cl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cl)


def run_with_tools(tools):
    """check-page.sh with a PATH that holds only the named fake tools (and bash's own: /bin/bash)."""
    with tempfile.TemporaryDirectory() as d:
        for t in tools:
            f = Path(d) / t
            f.write_text("#!/bin/sh\nexit 0\n")
            f.chmod(0o755)
        env = dict(os.environ, PATH=d)
        return subprocess.run(["/bin/bash", str(ROOT / "scripts/check-page.sh")], env=env,
                              capture_output=True, text=True, cwd=ROOT)


class Skips(unittest.TestCase):
    def test_no_node_says_so(self):
        r = run_with_tools(["wasm-pack"])
        self.assertEqual((r.returncode, "node is not installed" in r.stdout), (77, True), r.stdout + r.stderr)

    def test_no_wasm_pack_says_so(self):
        r = run_with_tools(["node"])
        self.assertEqual((r.returncode, "wasm-pack is not installed" in r.stdout), (77, True), r.stdout + r.stderr)

    def test_check_all_lists_the_page_step_last(self):
        r = subprocess.run(["bash", str(ROOT / "scripts/check-all.sh"), "--list"], capture_output=True, text=True, cwd=ROOT)
        self.assertTrue(r.stdout.rstrip().endswith("page flow tests  [slow=1]"), r.stdout[-200:])


class Lane(unittest.TestCase):
    def step(self, web, aff, tools=(True, True)):
        node, wasm = tools
        which = lambda t: "/x" if (node if t == "node" else wasm) else None
        with mock.patch.object(cl.shutil, "which", side_effect=which), \
                mock.patch.object(cl, "page_tests_runnable", wraps=cl.page_tests_runnable):
            return cl.page_step(web, aff)

    def test_neither_web_nor_the_page_crate_skips(self):
        self.assertEqual(self.step(False, {"nethacked-sim"})["action"], "skip")

    def test_the_page_crate_runs_the_tests_after_a_build(self):
        s = self.step(False, {"nethacked-wasm"})
        self.assertEqual(s["action"], "run")
        self.assertTrue(s["cmd"].startswith("bash scripts/build-web.sh\n"), s["cmd"])

    def test_web_alone_runs_without_a_build(self):
        with mock.patch.object(cl, "page_tests_runnable", return_value=(True, "")):
            s = cl.page_step(True, set())
        self.assertEqual((s["action"], s["cmd"]), ("run", cl.PAGE_TESTS))

    def test_a_missing_tool_skips_with_the_reason(self):
        s = self.step(False, {"nethacked-wasm"}, tools=(True, False))
        self.assertEqual(s["action"], "skip")
        self.assertIn("wasm-pack is not installed", s["why"])
        s = self.step(True, set(), tools=(False, True))
        self.assertIn("node is not installed", s["why"])


if __name__ == "__main__":
    unittest.main()

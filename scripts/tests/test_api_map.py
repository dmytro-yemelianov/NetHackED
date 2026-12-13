#!/usr/bin/env python3
# reads: crates/
"""Tests of scripts/plan/api_map.py: the variant listing, the Wield flow, determinism."""
import subprocess
import sys
import time
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "scripts" / "plan" / "api_map.py"


def run(*args):
    r = subprocess.run([sys.executable, str(TOOL), *args], capture_output=True, text=True, cwd=REPO)
    assert r.returncode == 0, r.stderr
    return r.stdout


class ApiMapTests(unittest.TestCase):
    def test_variant_wield(self):
        out = run("--variant", "Wield")
        self.assertIn("## Command::Wield", out)
        self.assertIn("def:    crates/nethacked-agent/src/command.rs:", out)
        self.assertIn("[agent: keymap]", out)
        self.assertIn("keys:   w ", out)
        self.assertIn("## ActionAst::Wield", out)
        self.assertIn("[sim]", out)
        self.assertIn("crates/nethacked-sim/src/actions/dispatch/worn.rs", out)

    def test_flow_wield_has_no_gap(self):
        out = run("--flow", "Wield")
        chain = [l for l in out.splitlines() if l[:2] in ("1.", "2.", "3.", "4.", "5.", "6.", "7.")]
        self.assertEqual({l[0] for l in chain}, set("1234567"))
        for l in chain:
            self.assertNotIn(" ?", l)
        self.assertIn("ActionAst sent       Wield", out)
        self.assertIn("sim handler  Wield", out)

    def test_flow_unknown_link_prints_question_mark(self):
        self.assertIn("?", run("--flow", "Throw"))

    def test_grep_and_missing(self):
        self.assertIn("## Command::Wield", run("--grep", "wield"))
        self.assertIn("? no variant named Nope", run("--variant", "Nope"))

    def test_deterministic_and_fast(self):
        a = run("--flow", "Wield,Zap")
        t = time.time()
        b = run("--flow", "Wield,Zap")
        self.assertLess(time.time() - t, 5)
        self.assertEqual(a, b)
        self.assertEqual(run(), run())


if __name__ == "__main__":
    unittest.main()

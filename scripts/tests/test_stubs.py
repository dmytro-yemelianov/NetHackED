import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().parents[1] / "plan" / "stubs.py"
PLAN = """# Plan

| Stub | Card | Body until then |
|---|---|---|
| `couldsee(c)`, `cansee(c)` | S1 | today's |
| `m_move(mon) -> MMove`; also `lost_one` | W2 | nothing |

`not_in_the_table(x)`
"""
CODE = """impl World {
    pub fn couldsee(&self, c: Coord) -> bool {
        self.entered_stub("couldsee");
        false
    }
    pub fn cansee(
        &self,
        c: Coord,
    ) -> bool {
        self.seen(c)
    }
    pub fn m_move(&mut self, mon: ActorId) -> MMove {
        self.entered_stub("m_move");
        MMove::Nothing
    }
}
"""


class StubsTests(unittest.TestCase):
    def run_tool(self, *args, code=CODE):
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp) / "crates" / "nethacked-sim" / "src"
            src.mkdir(parents=True)
            (src / "a.rs").write_text(code)
            (src / "a_tests.rs").write_text("pub fn lost_one() {}\n")
            plan = Path(tmp) / "plan.md"
            plan.write_text(PLAN)
            return subprocess.run([sys.executable, str(TOOL), "--plan", str(plan), "--root", tmp, *args],
                                  capture_output=True, text=True)

    def test_stub_done_and_missing(self):
        r = self.run_tool()
        rows = [line.split()[:3] for line in r.stdout.splitlines()[:-1]]
        self.assertEqual(rows, [["S1", "stub", "couldsee"], ["S1", "done", "cansee"], ["W2", "stub", "m_move"],
                                ["W2", "MISSING", "lost_one"]])
        self.assertIn("4 functions, 2 stubs left: S1 1, W2 1", r.stdout)
        self.assertEqual(r.returncode, 1)

    def test_a_card_that_should_be_done_fails_on_its_stub(self):
        self.assertEqual(self.run_tool("--card", "S1").returncode, 0)
        self.assertEqual(self.run_tool("--card", "S1", "--gone", "S1").returncode, 1)
        done = CODE.replace('        self.entered_stub("couldsee");\n', "")
        self.assertEqual(self.run_tool("--card", "S1", "--gone", "S1", code=done).returncode, 0)

    def test_a_stub_that_the_table_does_not_name_fails(self):
        more = CODE + 'impl World {\n    pub fn meatbox(&mut self) {\n        self.entered_stub("meatbox");\n    }\n}\n'
        r = self.run_tool("--card", "S1", code=more)
        self.assertEqual(r.returncode, 1)
        self.assertIn("UNLISTED meatbox", r.stdout)

    def test_a_plan_without_a_table_says_so(self):
        r = self.run_tool("--card", "Z9")
        self.assertEqual(r.returncode, 1)
        self.assertIn("no table", r.stderr)


if __name__ == "__main__":
    unittest.main()

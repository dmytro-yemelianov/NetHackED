#!/usr/bin/env python3
"""Tests of scripts/plan/map_lines.py on a throwaway map and two reports."""
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "scripts" / "plan" / "map_lines.py"
MAP = '''# head
[global]
"u.ux" = { rust = "self.hero_coord().x", seen = "a.rs hero_coord" }
# tail of global

[call]
foo = { rust = "self.foo({0})", seen = "b.rs foo" }

[enum.x]
a = 1
'''


class MapLines(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        self.map = self.dir / "map.toml"
        self.map.write_text(MAP)
        (self.dir / "crates").mkdir()
        for f, body in (("a.rs", "fn hero_coord() {}"), ("b.rs", "fn foo() {}"), ("c.rs", "fn bar() {}"),
                        ("d.rs", "fn baz() {}"), ("w.rs", "used_up")):
            (self.dir / f).write_text(body)
        (self.dir / "crates" / "x.rs").write_text("hero_coord x y bill used_up bar baz Coord new_unchecked usize events")

    def tearDown(self):
        self.tmp.cleanup()

    def run_tool(self, *args):
        return subprocess.run([sys.executable, str(TOOL), *args, "--map", str(self.map), "--root", str(self.dir)], capture_output=True, text=True)

    def test_two_reports(self):
        r1 = self.dir / "Q1.md"
        r1.write_text("x\n\nmap:\n- u.ux -> self.hero_coord().x (a.rs hero_coord)\n- `gb.billobjs` -> self.bill.used_up (w.rs used_up)\n"
                      "- bar -> self.bar({0}, {1}) (c.rs bar)\n\ngaps:\n- g\n")
        r2 = self.dir / "Q2.md"
        r2.write_text("map: none\n")
        r3 = self.dir / "Q3.md"
        r3.write_text("map:\n- baz -> self.baz({0}) (d.rs baz)\n- bar -> self.bar({0}, {1}) (c.rs bar)\n")
        self.assertEqual(self.run_tool(str(r1), str(r2), str(r3), "--check").returncode, 1)
        self.assertEqual(self.map.read_text(), MAP)  # --check writes nothing
        self.assertEqual(self.run_tool(str(r1), str(r2), str(r3)).returncode, 0)
        d = tomllib.loads(self.map.read_text())
        self.assertEqual(d["global"]["gb.billobjs"]["seen"], "w.rs used_up")
        self.assertEqual(d["call"]["bar"]["rust"], "self.bar({0}, {1})")
        self.assertEqual(d["call"]["baz"]["seen"], "d.rs baz")
        self.assertEqual(d["enum"]["x"]["a"], 1)
        self.assertEqual(self.run_tool(str(r1), str(r2), str(r3), "--check").returncode, 0)

    def test_a_local_or_a_bad_symbol_is_refused_under_check_too(self):
        cases = {
            "w.rs-recv": "- bar -> w.bar(c) (c.rs bar)",
            "arg": "- bar -> self.bar(c) (c.rs bar)",
            "sym": "- bar -> self.bar({0}) (c.rs SimulationWorld::nowhere)",
            "ident": "- bar -> self.bar({0}, sroom_idx) (c.rs bar)",
            "file": "- bar -> self.bar({0}) (missing.rs bar)",
        }
        for tag, line in cases.items():
            r = self.dir / "R.md"
            r.write_text("map:\n" + line + "\n")
            for extra in ([], ["--check"]):
                out = self.run_tool(str(r), *extra)
                self.assertEqual(out.returncode, 1, (tag, out.stderr))
                self.assertIn("R.md:2:", out.stderr)
            self.assertEqual(self.map.read_text(), MAP)

    def test_type_prefix_is_dropped_and_arguments_become_slots(self):
        r = self.dir / "R.md"
        r.write_text("map:\n- bar -> self.bar(Coord::new_unchecked({0} as usize, {1} as usize), events) (c.rs Type::bar)\n"
                     "- baz -> self.baz() (d.rs baz)\n")
        self.assertEqual(self.run_tool(str(r)).returncode, 0)
        d = tomllib.loads(self.map.read_text())
        self.assertEqual(d["call"]["bar"]["seen"], "c.rs bar")
        self.assertIn("baz", d["call"])

    def test_bad_line_writes_nothing(self):
        r = self.dir / "Q4.md"
        r.write_text("map:\n- nonsense\n")
        out = self.run_tool(str(r))
        self.assertEqual(out.returncode, 1)
        self.assertIn("Q4.md:2:", out.stderr)
        self.assertEqual(self.map.read_text(), MAP)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests of scripts/plan/apply_rows.py on a throwaway parity table."""
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
TOOL = REPO / "scripts" / "plan" / "apply_rows.py"

TABLE = """# Table

| Mechanic | C reference | NetHackED status | Evidence | Player impact |
|---|---|---|---|---|
| Rings (a \\| b) | do_wear.c | ✅ PRESENT | `old.rs` | old impact |
| Potions | quaff | 🟡 PARTIAL | `p.rs` | p impact |
| Scrolls | read | ❌ MISSING | none | s impact |

## Other

| Feature | Status | Where | Notes |
|---|---|---|---|
| Twin | 🟡 PARTIAL | x | n |
| Twin | 🟡 PARTIAL | y | n |
"""


class Apply(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)
        (self.dir / "hero.md").write_text(TABLE)

    def tearDown(self):
        self.tmp.cleanup()

    def report(self, name, *lines):
        p = self.dir / name
        p.write_text("text\n\nrows:\n" + "\n".join(lines) + "\n\ngaps:\n- x\n")
        return str(p)

    def run_tool(self, *args):
        return subprocess.run([sys.executable, str(TOOL), *args, "--parity", str(self.dir)], capture_output=True, text=True)

    def table(self):
        return (self.dir / "hero.md").read_text()

    def test_applies_and_prints_old_new(self):
        r1 = self.report("r1.md", '- hero.md "Potions" -> done | speed is C\'s | `sim/potion.rs` `speed_up`',
                         '- docs/parity/hero.md "Scrolls" -> 🟡 | some read | `sim/scroll.rs`')
        r = self.run_tool(r1)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("status: 🟡 PARTIAL -> ✅ PRESENT", r.stdout)
        t = self.table()
        self.assertIn("| Potions | quaff | ✅ PRESENT | `sim/potion.rs` `speed_up` | speed is C's |", t)
        self.assertIn("| Scrolls | read | 🟡 PARTIAL | `sim/scroll.rs` | some read |", t)
        self.assertEqual(self.run_tool(r1, "--check").returncode, 0)

    def test_check_writes_nothing_and_exits_1(self):
        r1 = self.report("r1.md", '- hero.md "Potions" -> done | n | e')
        before = self.table()
        r = self.run_tool(r1, "--check")
        self.assertEqual(r.returncode, 1)
        self.assertEqual(self.table(), before)

    def test_never_lowers_without_lower_and_later_report_wins(self):
        low = self.report("a.md", '- hero.md "Rings (a \\| b)" -> 🟡 | stale | stale.rs')
        r = self.run_tool(low)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("kept", r.stdout)
        self.assertIn("| Rings (a \\| b) | do_wear.c | ✅ PRESENT | `old.rs` | old impact |", self.table())
        lowered = self.report("b.md", '- hero.md "Rings (a \\| b)" -> lower: 🟡 | really lower | low.rs')
        self.assertEqual(self.run_tool(lowered).returncode, 0)
        self.assertIn("| 🟡 PARTIAL | low.rs | really lower |", self.table())
        again = self.report("c.md", '- hero.md "Potions" -> 🟡 | first | first.rs')
        later = self.report("d.md", '- hero.md "Potions" -> done | second | second.rs')
        self.assertEqual(self.run_tool(again, later, "--later-wins").returncode, 0)
        self.assertIn("| Potions | quaff | ✅ PRESENT | second.rs | second |", self.table())

    def test_two_reports_on_one_row_are_refused_unless_later_wins(self):
        a = self.report("c.md", '- hero.md "Potions" -> 🟡 | first | first.rs')
        b = self.report("d.md", '- hero.md "Potions" -> done | second | second.rs')
        before = self.table()
        r = self.run_tool(a, b)
        self.assertEqual(r.returncode, 1)
        self.assertIn("Potions: written by c.md:4 and d.md:4", r.stderr)
        self.assertEqual(self.table(), before)
        # other rows of the same two reports are no clash
        c = self.report("e.md", '- hero.md "Scrolls" -> done | s | s.rs')
        self.assertEqual(self.run_tool(a, c).returncode, 0)
        # the same report twice is no second report
        self.assertEqual(self.run_tool(c, c).returncode, 0)
        self.assertEqual(self.run_tool(a, b, "--later-wins").returncode, 0)
        self.assertIn("| Potions | quaff | ✅ PRESENT | second.rs | second |", self.table())

    def test_refuses_and_writes_nothing(self):
        before = self.table()
        for bad, why in [
            ('- hero.md "Potions" -> ✅ | n | e', "status must be"),
            ('- hero.md "Potions" -> done | only a note', "status must be"),
            ('- hero.md "Potions" -> done | n | ', "must not be empty"),
            ('- hero.md "Nope" -> done | n | e', 'no row "Nope"'),
            ('- hero.md "Twin" -> done | n | e', "2 times"),
            ('- gone.md "Potions" -> done | n | e', "no table file"),
            ('- docs/findings.md "F33" -> done | n | e', "not a parity table"),
            ('- hero.md "Potions" -> done | n | e\n  continued', "second line"),
            ("some prose", "cannot parse"),
        ]:
            report = self.report("bad.md", '- hero.md "Scrolls" -> done | fine | fine.rs', bad)
            r = self.run_tool(report)
            self.assertEqual(r.returncode, 1, bad)
            self.assertIn(why, r.stderr, bad)
            self.assertIn("bad.md:", r.stderr)
            self.assertEqual(self.table(), before, bad)

    def test_a_report_with_a_map_section_passes_check(self):
        p = self.dir / "k6.md"
        p.write_text('text\n\nrows:\n- hero.md "Potions" -> done | n | e\n\ngaps:\n- x\n\n'
                     "map:\n- Underwater -> self.hero.underwater (crates/a/src/b.rs underwater)\n\n"
                     "strings: none\nhandoff:\n- x\n")
        r = self.run_tool(str(p), "--check")
        self.assertNotIn("cannot parse", r.stdout + r.stderr)
        self.assertIn(r.returncode, (0, 1), r.stdout + r.stderr)  # 1: the change is pending
        self.assertIn("Potions", r.stdout)

    def test_row_line_number_is_the_report_line(self):
        report = self.report("n.md", '- hero.md "Nope" -> done | n | e')
        self.assertIn("n.md:4: no row", self.run_tool(report).stderr)

    def test_rows_none_and_four_column_table_without_evidence(self):
        p = self.dir / "none.md"
        p.write_text("rows: none\n")
        self.assertEqual(self.run_tool(str(p)).returncode, 0)
        r = self.run_tool(self.report("e.md", '- hero.md "Twin" -> done | n | e'))
        self.assertEqual(r.returncode, 1)

    def test_rows_none_ends_its_section_without_a_blank_line(self):
        p = self.dir / "k0.md"
        p.write_text("rows: none\nfindings: none\ngaps: none\nhandoff:\n- the guards live in scripts/hooks\n")
        r = self.run_tool(str(p), "--check")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertNotIn("cannot parse", r.stdout + r.stderr)

    def test_row_line_after_rows_none_is_refused(self):
        p = self.dir / "k1.md"
        p.write_text('rows: none\n- hero.md "Twin" -> done | n | e\nfindings: none\n')
        r = self.run_tool(str(p), "--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("k1.md:2:", r.stdout + r.stderr)

    def test_findings_line_sets_status(self):
        f = self.dir / "findings.md"
        f.write_text("| ID | Where | Problem | Kind | Status |\n|---|---|---|---|---|\n"
                     "| F1 | a | p | port | open M5c |\n| F2 | b | q | port | open |\n| F3 | c | r | port | open |\n")
        rep = self.dir / "K9.md"
        rep.write_text("commits:\n- abc1234 feat: x\n- def5678 feat: y\n\nrows: none\n\nfindings: F1, F3\n")
        r = self.run_tool(str(rep), "--findings", str(f))
        self.assertEqual(r.returncode, 0, r.stderr)
        t = f.read_text()
        self.assertIn("| F1 | a | p | port | fixed (K9, abc1234) |", t)
        self.assertIn("| F2 | b | q | port | open |", t)
        self.assertIn("| F3 | c | r | port | fixed (K9, abc1234) |", t)
        self.assertEqual(self.run_tool(str(rep), "--findings", str(f), "--check").returncode, 0)

    def test_gate_review_ids_on_findings_and_gr14_lines(self):
        f = self.dir / "findings.md"
        f.write_text("| ID | Where | Problem | Kind | Status |\n|---|---|---|---|---|\n"
                     "| F1 | a | p | port | open |\n| GR14-3 | b | q | medium | open; M5c Y1 |\n"
                     "| GR14-4 | c | r | low | open |\n")
        rep = self.dir / "Y9.md"
        rep.write_text("commits:\n- abc1234 fix: x\n\nrows: none\n\nfindings: F1, GR14-3\ngr14: GR14-4\n")
        r = self.run_tool(str(rep), "--findings", str(f))
        self.assertEqual(r.returncode, 0, r.stderr)
        t = f.read_text()
        for row in ("| F1 | a | p | port |", "| GR14-3 | b | q | medium |", "| GR14-4 | c | r | low |"):
            self.assertIn(row + " fixed (Y9, abc1234) |", t)
        rep.write_text("commits:\n- abc1234 fix: x\n\nrows: none\nfindings: GR14-x\n")
        self.assertEqual(self.run_tool(str(rep), "--findings", str(f)).returncode, 1)

    def test_findings_none_and_unknown(self):
        f = self.dir / "findings.md"
        f.write_text("| ID | Status |\n|---|---|\n| F1 | open |\n")
        rep = self.dir / "K8.md"
        rep.write_text("commits: abc1234 x\nrows: none\nfindings: none\n")
        self.assertEqual(self.run_tool(str(rep), "--findings", str(f), "--check").returncode, 0)
        rep.write_text("commits: abc1234 x\nrows: none\nfindings: F9\n")
        r = self.run_tool(str(rep), "--findings", str(f))
        self.assertEqual(r.returncode, 1)
        self.assertIn("F9", r.stderr)
        self.assertIn("open", f.read_text())


if __name__ == "__main__":
    unittest.main()

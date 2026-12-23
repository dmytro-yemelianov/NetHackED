#!/usr/bin/env python3
"""scripts/plan/exit_rows.py: the findings a gate may not close with (no C tree, no cargo)."""
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
import exit_rows as er  # noqa: E402

FINDINGS = """\
| F1 | a.c | x.rs | text | M5b | open; M5b card Q1 |
| F2 | a.c | x.rs | text | M5b | fixed (Q1, abc123) |
| F3 | a.c | x.rs | text | M5c | open; M5c (moved out of M5b card Z1, 2026-12-20) |
| F4 | a.c | x.rs | text | M5b | later M5b; M5b card H2, D2 |
| GR9-9 | a.c | x.rs | text | M5b | open; M5b card U1 |
| F5 | a.c | x.rs | text | M6 | open; M6 |
"""


class PlanFindingsTest(unittest.TestCase):
    def test_plan_findings(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "findings.md"
            p.write_text(FINDINGS)
            self.assertEqual([k for k, _ in er.plan_findings(p, "M5b")], ["F1", "F4", "GR9-9"])
            self.assertEqual(er.plan_findings(p, "M5c"), [])


class PlanRowsTest(unittest.TestCase):
    def test_plan_rows(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "monsters.md").write_text(
                "| # | Mechanic | C | Status |\n|---|---|---|---|\n"
                "| 26 | Stoning | mon.c | 🟡 PARTIAL | open: statues (monstone, M5b) |\n"
                "| 27 | Approach | monmove.c | 🟡 PARTIAL | open: the leash (M7) |\n")
            (Path(d) / "call-tree.md").write_text("| M5b | 1 |\n")
            (Path(d) / "flow.md").write_text("| Mechanic | Status |\n| Main loop | 🟡 (M5b card Z1) |\n")
            self.assertEqual(er.plan_rows(d, "M5b"), [("flow.md", "Main loop"), ("monsters.md", "Stoning")])

    def test_plan_rows_name_cards_in_the_open_part(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "monsters.md").write_text(
                "| # | Mechanic | C | Status |\n|---|---|---|---|\n"
                "| 37 | Fire | mhitu.c | 🟡 PARTIAL | as C. open: play reaches it only when H1 routes mattacku |\n"
                "| 38 | Poison | mhitu.c | 🟡 PARTIAL | fatal 10 (Q1, 244ce18a). open: the steed (M7) |\n"
                "| 75 | Throw | mthrowu.c | 🟡 PARTIAL | Not yet in play: mattacku is another card's |\n"
                "| 76 | Spit | mthrowu.c | 🟡 PARTIAL | open: GR12-1's line (M7) |\n")
            self.assertEqual(er.plan_rows(d, "M5b", {"H1", "Q1", "GR12"}),
                             [("monsters.md", "Fire"), ("monsters.md", "Throw")])


class SpecTableTest(unittest.TestCase):
    SPEC = """## Exit

| Row | Planned | Cards |
|---|---|---|
| objects-dungeon "Sinks (quaff, kick)" | 🟡 (the kick: M7) | F1 |
| hero rows 3-4, 9 (`a.c`) | ✅ | X1 |

## Done when
"""

    def test_quoted_titles_numbers_and_planned_states(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "spec.md"
            p.write_text(self.SPEC)
            self.assertEqual(er.spec_table(p), {
                ("objects-dungeon", "Sinks (quaff, kick)"): "🟡 (the kick: M7)",
                ("hero", 3): "✅", ("hero", 4): "✅", ("hero", 9): "✅"})
            p.write_text(self.SPEC.replace("| Planned ", "").replace("| 🟡 (the kick: M7) ", "").replace("| ✅ ", ""))
            self.assertEqual(set(er.spec_table(p).values()), {""})

    def test_the_report_prints_planned_beside_present(self):
        spec = ROOT / "docs" / "superpowers" / "specs" / "2026-12-22-m6a-terrain-design.md"
        for page, key in er.spec_rows(spec):
            self.assertIn(key, er.page_rows(page), f"{page} {key}")
        self.assertTrue(all(er.spec_table(spec).values()))

    def test_every_row_of_the_m6b_spec_is_in_the_parity_tables(self):
        spec = ROOT / "docs" / "superpowers" / "specs" / "2026-12-23-m6b-levels-design.md"
        exit_table = spec.read_text().split("\n## Exit\n")[1].split("\n## ")[0]
        written = [ln for ln in exit_table.splitlines() if ln.startswith("| ") and not ln.startswith("| Row")]
        rows = er.spec_rows(spec)
        self.assertEqual(len(rows), len(written))  # no line of the table is skipped
        for page, key in rows:
            self.assertIn(key, er.page_rows(page), f"{page} {key}")
        self.assertTrue(all(er.spec_table(spec).values()))


if __name__ == "__main__":
    unittest.main()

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


if __name__ == "__main__":
    unittest.main()

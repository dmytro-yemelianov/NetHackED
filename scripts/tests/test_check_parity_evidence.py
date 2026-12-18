#!/usr/bin/env python3
"""Tests for scripts/check-parity-evidence.py on a scratch git repo."""
import importlib.util
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check-parity-evidence.py"
spec = importlib.util.spec_from_file_location("cpe", SCRIPT)
cpe = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cpe)

HEAD = "# Area\n\n| Feature | C | Status | Evidence | Impact |\n|---|---|---|---|---|\n"


class EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)
        self.put("crates/nethacked-sim/src/naming.rs", "fn docall() {}\n" * 10)
        self.put("crates/nethacked-sim/tests/naming_tests.rs", "#[test]\nfn a_called_type_shows_its_name() {}\n")
        self.put("web/play/play.js", "x\n" * 5)
        self.put("docs/plans/p.md", "plan\n")
        for name in cpe.AREAS:
            self.put("docs/parity/" + name, HEAD)

    def put(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def problems(self, rows, name="flow-ui.md"):
        self.put("docs/parity/" + name, HEAD + rows)
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        subprocess.run(["git", "add", "-A"], cwd=self.root, check=True)
        return cpe.check(self.root)

    def test_a_good_row_has_no_problem(self):
        row = "| Call | docall | ✅ PRESENT | `sim/naming.rs:10` `docall`, `play.js:5`, `naming_tests` `a_called_type_shows_its_name`, `../plans/p.md` | - |\n"
        self.assertEqual(self.problems(row), [])

    def test_a_test_file_of_the_one_binary_is_named_by_its_old_path(self):
        self.put("crates/nethacked-sim/tests/all/throw_tests.rs", "x\n" * 20)
        row = "| Call | c | ✅ PRESENT | `crates/nethacked-sim/tests/throw_tests.rs:20` | - |\n"
        self.assertEqual(self.problems(row), [])
        out = self.problems("| Call | c | ✅ PRESENT | `crates/nethacked-sim/tests/throw_tests.rs:21` | - |\n")
        self.assertIn("past the end", out[0])

    def test_a_missing_file(self):
        out = self.problems("| Call | c | ✅ PRESENT | tui `menu_input.rs` | - |\n")
        self.assertEqual(len(out), 1)
        self.assertIn("menu_input.rs is no tracked file", out[0])

    def test_a_line_past_the_end(self):
        out = self.problems("| Call | c | 🟡 PARTIAL | `sim/naming.rs:11`, `play.js:6-9` | - |\n")
        self.assertEqual(len(out), 2)
        self.assertIn("past the end", out[0])

    def test_a_list_of_lines_after_one_file(self):
        out = self.problems("| Call | c | ✅ PRESENT | sim/naming.rs:3, :9, :40 | - |\n")
        self.assertEqual(len(out), 1)
        self.assertIn("naming.rs:40", out[0])

    def test_a_test_that_is_gone(self):
        out = self.problems("| Call | c | ✅ PRESENT | `a_long_pick_any_menu_pages_like_tty` and `a_called_type_shows_its_name` | - |\n")
        self.assertEqual(len(out), 1)
        self.assertIn("a_long_pick_any_menu_pages_like_tty", out[0])

    def test_missing_rows_and_c_files_are_not_looked_at(self):
        row = "| Call | do_name.c | ❌ MISSING | `nothing.rs:99` | - |\n| Call | c | ✅ PRESENT | do_name.c:636, role.c | - |\n"
        self.assertEqual(self.problems(row), [])

    def test_a_status_column_that_is_not_first_or_second(self):
        head = "| # | Behavior | C | Status | Evidence | Impact |\n|---|---|---|---|---|---|\n"
        self.put("docs/parity/hero.md", "# A\n\n" + head + "| 1 | Call | c | ✅ PRESENT | `gone.rs` | - |\n")
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        subprocess.run(["git", "add", "-A"], cwd=self.root, check=True)
        self.assertEqual(len(cpe.check(self.root)), 1)


if __name__ == "__main__":
    unittest.main()

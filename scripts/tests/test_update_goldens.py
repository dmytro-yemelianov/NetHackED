#!/usr/bin/env python3
"""Tests for scripts/update-goldens.py on a fixture test file and a fixture failure output."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "update-goldens.py"
spec = importlib.util.spec_from_file_location("update_goldens", SCRIPT)
ug = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ug)

FIXTURE = """// comment
const EXPECTED_RUNS: [u64; 2] = [
    1_000,
    13_275_202_865_654_685_706,
];
const EXPECTED_LOGS: [u64; 2] = [
    5,
    6,
];
const EXPECTED_COMBAT: [u64; 1] = [
    7_000_000,
];
"""

OUTPUT = """running 3 tests
test golden_vanilla_bestiary_combat_is_unchanged ... ok
test golden_vanilla_event_logs_are_unchanged ... FAILED
test golden_vanilla_runs_are_unchanged ... FAILED

failures:

---- golden_vanilla_event_logs_are_unchanged stdout ----

thread 'x' panicked at tests/golden_determinism.rs:219:5:
assertion `left == right` failed
  left: [5, 600]
 right: [5, 6]

---- golden_vanilla_runs_are_unchanged stdout ----

thread 'x' panicked at tests/golden_determinism.rs:131:5:
assertion `left == right` failed
  left: [1000, 13275202865654685707]
 right: [1000, 13275202865654685706]


failures:
    golden_vanilla_event_logs_are_unchanged
"""


class UpdateGoldens(unittest.TestCase):
    def test_parse_output(self):
        self.assertEqual(ug.parse_output(OUTPUT), {"EXPECTED_RUNS": [1000, 13275202865654685707],
                                                   "EXPECTED_LOGS": [5, 600]})

    def test_group(self):
        self.assertEqual(ug.group(13275202865654685707), "13_275_202_865_654_685_707")
        self.assertEqual(ug.group(600), "600")
        self.assertEqual(ug.group(1000), "1_000")

    def test_rewrite_keeps_style_and_other_arrays(self):
        new, changes = ug.rewrite(FIXTURE, ug.parse_output(OUTPUT))
        self.assertEqual(changes, [("runs", 1, 13275202865654685706, 13275202865654685707),
                                   ("logs", 1, 6, 600)])
        self.assertIn("    13_275_202_865_654_685_707,\n", new)
        self.assertIn("    600,\n", new)
        self.assertIn("    7_000_000,\n", new)
        self.assertEqual(new.replace("685_707", "685_706").replace("    600,", "    6,"), FIXTURE)

    def test_main_rewrites_and_check_only_reports(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            f = root / ug.TEST_FILE
            f.parent.mkdir(parents=True)
            f.write_text(FIXTURE)
            out = root / "out.txt"
            out.write_text(OUTPUT)
            self.assertEqual(ug.main(["--root", d, "--output", str(out), "--check"]), 1)
            self.assertEqual(f.read_text(), FIXTURE)
            self.assertEqual(ug.main(["--root", d, "--output", str(out)]), 0)
            self.assertIn("13_275_202_865_654_685_707", f.read_text())
            self.assertEqual(ug.main(["--root", d, "--output", str(out)]), 0)  # nothing left to change

    def test_nothing_changed(self):
        new, changes = ug.rewrite(FIXTURE, {})
        self.assertEqual((new, changes), (FIXTURE, []))


if __name__ == "__main__":
    unittest.main()

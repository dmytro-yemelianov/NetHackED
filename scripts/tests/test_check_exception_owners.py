#!/usr/bin/env python3
"""Tests for scripts/check-exception-owners.py on a scratch tree: F176 case and its passing forms."""
import importlib.util
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check-exception-owners.py"
spec = importlib.util.spec_from_file_location("ceo", SCRIPT)
ceo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ceo)

PLAN = """\
### Task H1: the hit

Ports mattacku, hitmu, gulpmu and missum.

### Task I1: the meet

Ports nothing else; replays the traces.
"""
TESTS = '''\
const STOPS: &[(&str, usize, &str)] = &[
    ("a", 1, "the hero's miss, missum (uhitm.c), I1's replay (M5b)"),
    ("b", 2, "the hit, mattacku and hitmu, H1's port"),
    ("c", 3, "a card that does not exist, Z9 (M5b)"),
    ("d", 4, "the blow, uhitm (M5b)"),
    ("e", 5, "traces and gas clouds (M6)"),
];
fn owner(f: &str) -> Option<&'static str> {
    match f {
        "gulpmu" => Some("gulpmu of an engulfer, card H1 (M5b)"),
        _ => None,
    }
}
'''


class Owners(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)
        for rel, text in {
            "docs/superpowers/plans/2026-12-19-m5b-attacks.md": PLAN,
            "crates/nethacked-sim/tests/all/x_tests.rs": TESTS,
            "data/nethack-5.0/logic-index.json": json.dumps({"functions": [
                {"name": n} for n in ("missum", "mattacku", "hitmu", "gulpmu")]}),
        }.items():
            p = self.root / rel
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)

    def found(self):
        return {r.split(",")[0].split(":")[0]: why for _, _, r, why in ceo.find(self.root)}

    def test_each_case(self):
        f = {r[:12]: why for _, _, r, why in ceo.find(self.root)}
        # F176: missum is not in I1's text
        self.assertEqual(f["the hero's m"], "names missum, which the text of I1 does not have")
        self.assertEqual(f["a card that "], "names Z9, which is no card of the plan")
        self.assertEqual(f["the blow, uh"], "names the milestone M5b and no card")
        self.assertEqual(len(f), 3)  # the H1 port, the card-Q1 form and the M6 reason pass

    def test_filters(self):
        (self.root / "crates/nethacked-sim/tests/all/y_tests.rs").write_text('''\
fn known_gap(d: &CallDiff) -> Option<&'static str> {
    if d.a { return Some("a gap with no owner"); }
    if d.b { return Some("the Con, GR11-5"); }
    if d.c { return Some("the gulp, H1's"); }
    None
}
fn purse(d: &CallDiff) -> bool {
    match d.kind {
        // S9: the split of the gold
        Hero => a(d),
        Mon => b(d),
        _ => false,
    }
}
fn excuse(d: &CallDiff) -> bool {
    match d.kind {
        // GR11-7
        Hero => a(d),
        _ => false,
    }
}
''')
        got = sorted(r for f, _, r, _ in ceo.find(self.root) if f.endswith("y_tests.rs"))
        self.assertEqual(got, ["a gap with no owner", "filter fn purse: an arm has no owner comment"])

    def test_arms_inside_some_match_and_table_reasons(self):  # GR12-6, GR12-7
        (self.root / "crates/nethacked-sim/tests/all/z_tests.rs").write_text('''\
const STOPS: [(&str, usize, &str); 2] = [
    ("a", 1, "look_here of a hero (a gap)"),
    ("b", 2, "look_here of a hero (F108, M5c)"),
];
fn owner(d: &TurnDiff) -> Option<&'static str> {
    Some(match d.f {
        "x" => "a drowned monster's pack (a gap)",
        "y" => "a drowned monster's pack (F194, M6)",
        _ => return None,
    })
}
fn unrelated() { assert_eq!(1, 1, "a message that is no reason"); }
''')
        got = sorted(r for f, _, r, _ in ceo.find(self.root) if f.endswith("z_tests.rs"))
        self.assertEqual(got, ["a drowned monster's pack (a gap)", "look_here of a hero (a gap)"])

    def test_the_allowlist_and_the_exit_status(self):
        run = lambda *a: subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root), "--check", *a],
                                        capture_output=True, text=True)
        self.assertEqual(run().returncode, 1)
        allow = self.root / "allow.txt"
        lines = [f"crates/nethacked-sim/tests/all/x_tests.rs | {r}  # F176" for r in (
            "the hero's miss, missum (uhitm.c), I1's replay (M5b)",
            "a card that does not exist, Z9 (M5b)", "the blow, uhitm (M5b)")]
        allow.write_text("\n".join(lines) + "\n")
        self.assertEqual(run("--allowed", str(allow)).returncode, 0)
        allow.write_text("\n".join(lines + ["x.rs | gone  # F1"]) + "\n")  # an entry that matches nothing
        self.assertEqual(run("--allowed", str(allow)).returncode, 1)
        allow.write_text("\n".join(lines[:2] + [lines[2].split("  # ")[0]]) + "\n")  # no comment
        self.assertEqual(run("--allowed", str(allow)).returncode, 1)

    def test_the_repo_passes_with_its_allowlist(self):
        r = subprocess.run([sys.executable, str(SCRIPT), "--check"], capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stdout)


if __name__ == "__main__":
    unittest.main()

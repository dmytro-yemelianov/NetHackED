#!/usr/bin/env python3
"""Tests for scripts/find-name-tests.py on a scratch tree: one case of each form, one of each exception."""
import importlib.util
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "find-name-tests.py"
spec = importlib.util.spec_from_file_location("fnt", SCRIPT)
fnt = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fnt)


class NameTests(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def found(self):
        return [(f[1].split("/")[-1], f[3], f[4].split(", ")[1]) for f in fnt.find(self.root)]

    def one(self, body, rel="crates/nethacked-sim/src/a.rs"):
        self.write(rel, body)
        return self.found()

    def test_contains(self):
        self.assertEqual(self.one('fn f(item: &I) -> bool { item.name.contains("acid") }'), [("a.rs", "f", "contains")])

    def test_starts_and_ends_with(self):
        self.assertEqual(self.one('fn f(n: &I) -> bool { n.name.starts_with("The ") || n.name.ends_with(" mail") }'),
                         [("a.rs", "f", "contains")])

    def test_eq_literal(self):
        self.assertEqual(self.one('fn f(a: &A) -> bool { a.name == "shopkeeper" }'), [("a.rs", "f", "eq")])
        self.assertEqual(self.one('fn g(a: &A) -> bool { "priest" != a.name }'), [("a.rs", "g", "eq")])

    def test_eq_ignore_ascii_case(self):
        self.assertEqual(self.one('fn f(a: &A) -> bool { a.name.eq_ignore_ascii_case("valkyrie") }'), [("a.rs", "f", "eq")])

    def test_match_on_name_and_lowercased_copy(self):
        self.assertEqual(self.one('fn f(w: &W) -> u8 { match w.name.to_lowercase().as_str() { "x" => 1, _ => 0 } }'),
                         [("a.rs", "f", "match")])
        self.assertEqual(self.one('fn f(role_name: &str) -> u8 { match role_name { "x" => 1, _ => 0 } }'),
                         [("a.rs", "f", "match")])

    def test_match_on_a_tuple_and_matches_macro(self):
        self.assertEqual(self.one('fn f(it: &I, r: R) -> u8 { match (it.name.as_str(), r) { ("lembas wafer", R::Elf) => 1, _ => 0 } }'),
                         [("a.rs", "f", "match")])
        self.assertEqual(self.one('fn f(name: &str) -> bool { matches!(name, "cram ration" | "K-ration") }'),
                         [("a.rs", "f", "match")])

    def test_a_set_of_names_asked_for_one_name(self):
        self.assertEqual(self.one('fn f(a: &A, set: &S) -> bool { set.contains(&a.name.to_lowercase()) }'),
                         [("a.rs", "f", "member")])
        self.assertEqual(self.one('fn f(a: &A, set: &S) -> bool { set.contains(&a.id) }'), [])

    def test_word_list_with_any(self):
        self.assertEqual(self.one('fn f(name: &str) -> bool { ["ant", "orc"].iter().any(|k| name.contains(k)) }'),
                         [("a.rs", "f", "contains")])

    def test_a_copy_of_the_name_counts(self):
        self.assertEqual(self.one('fn f(it: &I) -> bool {\n let lower = it.name.to_lowercase();\n lower.contains("lamp")\n}'),
                         [("a.rs", "f", "contains")])
        self.assertEqual(self.one('fn f(it: Option<&I>) -> bool {\n let n = it.map_or("", |i| i.name.as_str());\n n == "x"\n}'),
                         [("a.rs", "f", "eq")])

    def test_a_lowered_str_parameter_counts(self):
        self.assertEqual(self.one('fn f(pot_a: &str) -> bool {\n let a = pot_a.to_lowercase();\n a.contains("healing")\n}'),
                         [("a.rs", "f", "contains")])
        self.assertEqual(self.one('fn f(n: u32) -> bool {\n let a = n.to_lowercase();\n a.contains("healing")\n}'), [])

    def test_a_string_constant_on_either_side(self):
        self.assertEqual(self.one('fn f(it: &I) -> bool { it.name == BOULDER }'), [("a.rs", "f", "eq")])
        self.assertEqual(self.one('fn f(it: &I) -> bool { FAKE_AMULET != it.name }'), [("a.rs", "f", "eq")])
        self.assertEqual(self.one('fn f(it: &I) -> bool { it.name == K::BOULDER.c_name() || it.name == Kind::X }'), [])

    def test_a_closure_that_tests_its_parameter(self):
        self.assertEqual(self.one('fn f(w: &W) -> bool { w.polymorph_name().is_some_and(|n| n == "cockatrice") }'),
                         [("a.rs", "f", "eq")])
        self.assertEqual(self.one('fn f(it: &I) -> bool { it.name.as_str().eq("x") }'), [])
        self.assertEqual(self.one('fn f(w: &W) -> bool { w.item_name().map(|n| n.len() > 3).unwrap_or(false) }'), [])
        self.assertEqual(self.one('fn f(it: Option<&I>) -> bool { it.map(|i| i.name.len()).is_some_and(|n| n == 3) }'), [])

    def test_a_name_passed_to_a_function_is_not_seen(self):
        self.assertEqual(self.one('fn g(s: &str) -> bool { s.len() > 2 }\nfn f(it: &I) -> bool { g(&it.name) }'), [])

    def test_one_finding_per_function(self):
        self.assertEqual(self.one('fn f(a: &A) -> bool { a.name == "x" || a.name.contains("y") }'), [("a.rs", "f", "contains/eq")])

    def test_not_a_name_test(self):
        self.assertEqual(self.one('fn f(a: &A, b: &A) -> bool { a.kind == "x" || a.name.len() > 3 || a.name == b.name '
                                  '|| LIST.contains(&a.kind) || action_name == "go" }'), [])

    def test_exception_tests(self):
        body = '#[cfg(test)]\nmod tests {\n fn f(a: &A) -> bool { a.name == "x" }\n}\n'
        self.assertEqual(self.one(body), [])
        bad = 'fn f(a: &A) -> bool { a.name == "x" }\n'
        self.assertEqual(self.one(bad, "crates/nethacked-sim/src/tests.rs"), [])
        self.assertEqual(self.one(bad, "crates/nethacked-sim/src/x_tests.rs"), [])
        self.assertEqual(self.one(bad, "crates/nethacked-sim/tests/x.rs"), [])

    def test_exception_owner_persistence(self):
        self.assertEqual(self.one('fn f(a: &A) -> bool { a.name == "x" }', "crates/nethacked-sim/src/owner_persistence/a.rs"), [])

    def test_exception_typed_text(self):
        bad = 'fn f(a: &A) -> bool { a.name == "x" }\n'
        self.assertEqual(self.one(bad, "crates/nethacked-sim/src/wish/names.rs"), [])
        self.assertEqual(self.one(bad, "crates/nethacked-agent/src/commands.rs"), [])
        self.assertEqual(self.one("// typed: the player's search words\n" + bad.replace("fn f", "fn g")), [])

    def test_other_crates_and_comments(self):
        self.assertEqual(self.one('fn f(a: &A) -> bool { a.name == "x" }', "crates/nethacked-tui/src/a.rs"), [])
        self.assertEqual(self.one('fn f(a: &A) -> bool { // a.name == "x"\n true }'), [])

    def test_allowed_file(self):
        a = self.root / "allowed.txt"
        a.write_text("name-test crates/a/src/lib.rs f  # kept on purpose\n")
        self.assertEqual(fnt.fdc.read_allowed(a), ({("name-test", "crates/a/src/lib.rs", "f")}, []))
        a.write_text("name-test crates/a/src/lib.rs f\n")
        self.assertIn("no reason", fnt.fdc.read_allowed(a)[1][0])

    def run_cli(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root),
                               "--allowed", str(self.root / "allowed.txt"), *args], capture_output=True, text=True)

    def test_check_fails_on_unnamed_and_stale(self):
        self.write("crates/nethacked-sim/src/a.rs", 'fn f(a: &A) -> bool { a.name == "x" }\n')
        (self.root / "allowed.txt").write_text("")
        r = self.run_cli("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("a.rs:1 f", r.stdout)
        (self.root / "allowed.txt").write_text("name-test crates/nethacked-sim/src/a.rs f  # reason\n")
        self.assertEqual(self.run_cli("--check").returncode, 0)
        (self.root / "allowed.txt").write_text("name-test crates/nethacked-sim/src/a.rs f  # reason\n"
                                               "name-test crates/nethacked-sim/src/a.rs gone  # reason\n")
        r = self.run_cli("--check")
        self.assertEqual(r.returncode, 1)
        self.assertIn("matches no finding", r.stderr)


if __name__ == "__main__":
    unittest.main()

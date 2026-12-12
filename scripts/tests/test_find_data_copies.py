#!/usr/bin/env python3
"""Tests for scripts/find-data-copies.py on a scratch tree."""
import importlib.util
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "find-data-copies.py"
spec = importlib.util.spec_from_file_location("fdc", SCRIPT)
fdc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(fdc)

GEN = """
pub static DEF_ORDER: &[Class] = &[
    Class::Coin, Class::Amulet, Class::Weapon, Class::Armor, Class::Food, Class::Scroll,
];
pub const MAXVAL: u8 = 9;
impl Prop { pub const ALL: [Prop; 4] = [Prop::A, Prop::B, Prop::C, Prop::D]; }
"""
HEADER = "#define BUFSZ 256\n#define MAXULEV 30\n#define CLR_WHITE 15\n#define TWICE (MAXULEV * 2)\n"


class Copies(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root, True)
        self.write("crates/nethacked-data/src/generated/t.rs", GEN)
        self.write("NetHack-5.0.0/include/global.h", HEADER)
        (self.root / "NetHack-5.0.0/src").mkdir()

    def write(self, rel, text):
        p = self.root / rel
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)

    def run_find(self):
        return fdc.find(self.root, self.root / "NetHack-5.0.0")

    def rules(self):
        return sorted((f[0], f[3]) for f in self.run_find())

    def test_const_table_run(self):
        self.write("crates/a/src/lib.rs", "const ORDER: [Class; 4] = [\n Class::Amulet, Class::Weapon,\n Class::Armor, Class::Food];\n")
        self.assertEqual(self.rules(), [("table-copy", "ORDER")])

    def test_set_of_entries_in_other_order(self):
        self.write("crates/a/src/lib.rs", "static X: &[Class] = &[Class::Food, Class::Coin, Class::Armor, Class::Scroll];\n")
        self.assertEqual(self.rules(), [("table-copy", "X")])

    def test_let_array(self):
        self.write("crates/a/src/lib.rs", "fn f() {\n    let order = [Class::Coin, Class::Amulet, Class::Weapon, Class::Armor];\n}\n")
        self.assertEqual(self.rules(), [("table-copy", "order")])

    def test_short_or_unrelated_table_is_quiet(self):
        self.write("crates/a/src/lib.rs", "const A: [Class; 3] = [Class::Coin, Class::Amulet, Class::Weapon];\n"
                   "const B: [Class; 4] = [Class::Ring, Class::Wand, Class::Tool, Class::Gem];\n"
                   "const Z: [u8; 4] = [0, 0, 0, 0];\n")
        self.assertEqual(self.rules(), [])

    def test_variants_of_an_enum_are_not_a_copy(self):
        self.write("crates/a/src/lib.rs", "const P: [Prop; 4] = [Prop::A, Prop::B, Prop::C, Prop::D];\n")
        self.assertEqual(self.rules(), [])

    def test_match_pairs_are_a_table_but_dispatch_is_not(self):
        self.write("crates/a/src/lib.rs",
                   'fn f(c: Class) -> u8 { match c { Class::Coin => 0, Class::Amulet => 1, Class::Weapon => 2, Class::Armor => 3 } }\n'
                   'fn g(c: Class) -> bool { match c { Class::Coin | Class::Amulet | Class::Weapon | Class::Armor => true, _ => false } }\n'
                   'fn h(c: &str) -> Class { match c { "x" => Class::Coin, "y" => Class::Amulet, "z" => Class::Weapon, "w" => Class::Food, _ => Class::Ring } }\n')
        self.assertEqual(self.rules(), [("table-copy", "match@3")])

    def test_generated_and_tests_are_skipped(self):
        order = "[Class::Coin, Class::Amulet, Class::Weapon, Class::Armor]"
        self.write("crates/a/src/generated/x.rs", f"const O: [Class; 4] = {order};\n")
        self.write("crates/a/src/tests.rs", f"const O: [Class; 4] = {order};\n")
        self.write("crates/a/src/x_tests.rs", f"const O: [Class; 4] = {order};\n")
        self.write("crates/a/src/lib.rs", f"#[cfg(test)]\nmod tests {{\n    const O: [Class; 4] = {order};\n}}\n")
        self.assertEqual(self.rules(), [])

    def test_two_constants_with_one_name(self):
        self.write("crates/a/src/lib.rs", "// C BUFSZ\nconst BUFSZ: usize = 256;\n")
        self.write("crates/b/src/lib.rs", "/// C: global.h\nconst BUFSZ: usize = 256;\n")
        self.write("crates/c/src/lib.rs", "const LOCAL: u8 = 1;\n")
        self.write("crates/d/src/lib.rs", "const LOCAL: u8 = 2;\n")
        self.assertEqual(self.rules(), [("dup-const", "BUFSZ")])

    def test_same_name_as_a_generated_constant(self):
        self.write("crates/a/src/lib.rs", "const MAXVAL: u8 = 9;\n")
        self.assertEqual(self.rules(), [("dup-const", "MAXVAL")])

    def test_macro_value(self):
        self.write("crates/a/src/lib.rs", "const MAXULEV: u32 = 31;\nconst BUFSZ: usize = 0x100;\nconst TWICE: i32 = 60;\n")
        self.assertEqual(self.rules(), [("macro-value", "MAXULEV")])

    def test_macro_comment(self):
        self.write("crates/a/src/lib.rs", "fn f() { let c = 15; // CLR_WHITE\n let d = 7; // CLR_WHITE\n let e = 1; // MAXULEV\n }\n")
        self.assertEqual(self.rules(), [("macro-comment", "CLR_WHITE")])

    def test_allowed_file(self):
        self.write("crates/a/src/lib.rs", "const MAXULEV: u32 = 31;\n")
        a = self.root / "allowed.txt"
        a.write_text("macro-value crates/a/src/lib.rs MAXULEV  # kept on purpose\n")
        self.assertEqual(fdc.read_allowed(a), ({("macro-value", "crates/a/src/lib.rs", "MAXULEV")}, []))
        a.write_text("macro-value crates/a/src/lib.rs MAXULEV\n")
        self.assertIn("no reason", fdc.read_allowed(a)[1][0])

    def run_cli(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), "--root", str(self.root), *args], capture_output=True, text=True)

    def test_check_exit_codes(self):
        self.write("crates/a/src/lib.rs", "const MAXULEV: u32 = 31;\n")
        a = self.root / "allowed.txt"
        a.write_text("")
        self.assertEqual(self.run_cli("--allowed", str(a), "--check").returncode, 1)
        self.assertEqual(self.run_cli("--allowed", str(a)).returncode, 0)
        a.write_text("macro-value crates/a/src/lib.rs MAXULEV  # kept\n")
        self.assertEqual(self.run_cli("--allowed", str(a), "--check").returncode, 0)
        a.write_text("macro-value crates/a/src/lib.rs GONE  # stale\n")
        p = self.run_cli("--allowed", str(a), "--check")
        self.assertEqual(p.returncode, 1)
        self.assertIn("matches no finding", p.stderr)

    def test_each_line_names_copy_original_and_place(self):
        self.write("crates/a/src/lib.rs", "const MAXULEV: u32 = 31;\n")
        out = self.run_cli().stdout
        self.assertIn("macro-value: crates/a/src/lib.rs:1 MAXULEV: value 31; C MAXULEV is 30 at include/global.h:2", out)

    def test_lane_owner(self):
        git = lambda *a, cwd=self.root: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(cwd), *a],
                                                       check=True, capture_output=True)
        git("init", "-q", "-b", "trunk")
        self.write("crates/a/src/lib.rs", "const MAXULEV: u32 = 31;\n")
        git("add", "-A")
        git("commit", "-q", "-m", "base")
        git("worktree", "add", "-q", "-b", "lane/x", str(self.root / ".worktrees/x"))
        wt = self.root / ".worktrees/x"
        (wt / "crates/a/src/lib.rs").write_text("const MAXULEV: u32 = 32;\n")
        git("commit", "-qam", "x", cwd=wt)
        owners = fdc.lane_owners(self.root, "trunk")
        self.assertEqual(owners.get("crates/a/src/lib.rs"), ["x"])
        self.assertNotIn("crates/nethacked-data/src/generated/t.rs", owners)


if __name__ == "__main__":
    unittest.main()

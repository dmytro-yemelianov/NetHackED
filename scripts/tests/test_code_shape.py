#!/usr/bin/env python3
"""Tests for scripts/check-code-shape.py on a temporary git repo."""
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "check-code-shape.py"
LIB = "crates/c1/src/lib.rs"


def fn(name, lines, indent=""):
    body = "".join(f"{indent}    let _x{i} = {i};\n" for i in range(lines - 2))
    return f"{indent}fn {name}() {{\n{body}{indent}}}\n"


class Shape(unittest.TestCase):
    def setUp(self):
        self.repo = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.repo, True)
        self.git("init", "-q")
        self.exempt = self.repo / "exempt.txt"
        self.exempt.write_text("# test\ncrates/c1/src/generated/\n*/tests/*\n")

    def git(self, *args):
        subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@t", "-C", str(self.repo), *args],
                       check=True, capture_output=True)

    def commit(self, files):
        for path, text in files.items():
            p = self.repo / path
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(text)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", "c")

    def check(self, *extra):
        p = subprocess.run([sys.executable, str(SCRIPT), "--base", "HEAD~1", "--repo", str(self.repo),
                            "--exempt", str(self.exempt), *extra], capture_output=True, text=True)
        return p.returncode, p.stdout

    def two(self, before, after, path=LIB):
        self.commit({path: before})
        self.commit({path: after})

    def test_new_function_over_60_lines_fails(self):
        self.two("// c\n", fn("big", 61))
        code, out = self.check()
        self.assertEqual(code, 1)
        self.assertIn("fn big is 61 lines", out)

    def test_sixty_lines_passes(self):
        self.two("// c\n", fn("ok", 60))
        self.assertEqual(self.check()[0], 0)

    def test_touched_long_function_that_did_not_grow_passes(self):
        self.two(fn("big", 80), fn("big", 80) + fn("small", 5))
        self.assertEqual(self.check()[0], 0)
        self.two(fn("big", 80), fn("big", 81))
        self.assertEqual(self.check()[0], 1)

    def test_long_function_moved_to_a_new_file_passes(self):
        self.commit({LIB: fn("big", 80)})
        self.commit({LIB: "// moved\n", "crates/c1/src/other.rs": fn("big", 80)})
        self.assertEqual(self.check()[0], 0)
        self.commit({"crates/c1/src/third.rs": fn("big2", 80)})
        self.assertEqual(self.check()[0], 1)

    def test_new_function_does_not_borrow_the_length_of_a_same_named_one_elsewhere(self):
        self.commit({LIB: fn("decide_action", 193), "crates/c1/src/a.rs": fn("decide_action", 30)})
        self.commit({"crates/c1/src/policy.rs": fn("decide_action", 150)})
        code, out = self.check()
        self.assertEqual(code, 1)
        self.assertIn("fn decide_action is 150 lines", out)
        # growing a function past its own earlier version fails even if another file has a longer one
        self.commit({"crates/c1/src/a.rs": fn("decide_action", 100)})
        self.assertEqual(self.check()[0], 1)

    def test_file_over_500_that_grew_fails_and_exempt_path_passes(self):
        short = "".join(fn(f"f{i}", 5) for i in range(100))
        longer = short + fn("extra", 5)
        self.two(short, longer)
        self.assertEqual(self.check()[0], 1)
        self.two(short, longer, "crates/c1/src/generated/t.rs")
        self.assertEqual(self.check()[0], 0)
        self.two(short, longer, "crates/c1/tests/t.rs")
        self.assertEqual(self.check()[0], 0)
        self.two(longer, short, "crates/c1/src/b.rs")  # shrinking a long file is fine
        self.assertEqual(self.check()[0], 0)

    def test_trait_declarations_and_one_line_bodies_are_not_long(self):
        text = "trait T {\n" + "".join(f"    fn a{i}();\n" for i in range(70)) + "}\n"
        text += "".join(f"fn b{i}() {{}}\n" for i in range(70))
        text += "fn sig(\n    a: [u8; 4],\n) -> u8 {\n    a[0]\n}\n"
        self.two("// c\n", text)
        self.assertEqual(self.check()[0], 0)

    def test_javascript_and_comment_lines(self):
        body = "".join(f"  x{i}();\n" for i in range(70))
        self.two("// c\n", "// fn commented() {\n" + body + "// }\n", "web/a.js")
        self.assertEqual(self.check()[0], 0)
        self.two("// c\n", "export async function big() {\n" + body + "}\n", "web/a.js")
        self.assertEqual(self.check()[0], 1)

    def test_worktree_mode_sees_uncommitted_files(self):
        self.commit({"a.txt": "x"})
        (self.repo / "crates/c1/src").mkdir(parents=True)
        (self.repo / LIB).write_text(fn("big", 70))
        self.assertEqual(subprocess.run([sys.executable, str(SCRIPT), "--base", "HEAD", "--repo", str(self.repo),
                                         "--exempt", str(self.exempt), "--worktree"]).returncode, 1)


if __name__ == "__main__":
    unittest.main()

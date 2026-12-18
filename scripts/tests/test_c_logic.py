#!/usr/bin/env python3
"""Tests for scripts/extract/c_logic.py on fixture C text (no NetHack tree needed)."""
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
import c_logic  # noqa: E402

F_C = (
    "int rn2(int); void pline(const char *, ...); char yn(const char *);\n"
    'int f(void){ if (!rn2(3)) pline("Hi"); return yn("Really?"); }\n'
    "int g(void){return 1;}\n"
)
G_C = (
    "static int\nh(int x)\n{\n"
    '    switch (x) { case AD_FIRE: pline1("Hot"); }\n    return 0;\n}\n'
)
BAD_C = '#include "missing_zz.h"\n' + F_C
AD_C = (
    "int rn2(int); void pline(const char *, ...); void hit(int);\n"
    "static void\nad_fire(int x)\n{\n    if (x) pline(\"burn\");\n    else hit(rn2(2));\n}\n"
    "static void\nad_cold(int x)\n{\n    switch (x) {\n    case 1:\n        pline(\"%s\", \"brr\");\n"
    "        break;\n    default:\n        break;\n    }\n}\n"
)
MSG_C = (
    "void pline(const char *, ...); void You(const char *, ...); void pline1(const char *);\n"
    "static void\nm(int x)\n{\n    pline(\"a, %d\", x);\n    You(\"b\" \"c\");\n    pline1(foo); /* pline(\"no\") */\n}\n"
)
HAVE_CLANG = shutil.which("clang") and not os.environ.get("C_LOGIC_NO_CLANG")
CLANG = shutil.which("clang")


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def write(self, name, text):
        p = self.tmp / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(text)
        return p


class ParseTests(Base):
    @unittest.skipUnless(HAVE_CLANG, "clang not available")
    def test_counts_draws_messages_prompts(self):
        fn = c_logic.parse_file(self.write("f.c", F_C))["f"]
        self.assertEqual((fn["rng"], fn["msg"], fn["prompts"]), (1, 1, ["yesno"]))
        self.assertEqual(fn["parser"], "clang")

    def test_function_without_mechanics_is_left_out(self):
        funcs = c_logic.parse_file(self.write("f.c", F_C), use_clang=False)
        self.assertIn("f", funcs)
        self.assertNotIn("g", funcs)

    def test_regex_fallback_marks_parser(self):
        fn = c_logic.parse_file(self.write("b.c", BAD_C))["f"]
        self.assertEqual(fn["parser"], "regex")
        self.assertEqual((fn["rng"], fn["msg"], fn["prompts"]), (1, 1, ["yesno"]))

    def test_regex_reads_netHack_layout(self):
        fn = c_logic.parse_file(self.write("g.c", G_C), use_clang=False)["h"]
        self.assertEqual((fn["msg"], fn["cases"], fn["line"], fn["end"]), (1, ["AD_FIRE"], 2, 6))

    def test_unassigned_file_is_an_error(self):
        src = self.write("src/f.c", F_C).parent
        with self.assertRaises(SystemExit):
            c_logic.build(src.parent, areas={"g.c": "items"}, use_clang=False,
                          cache_dir=self.tmp / "cache")


class JoinTests(Base):
    def make_index(self):
        src = self.write("nh/src/f.c", F_C).parent
        idx = c_logic.build(src.parent, areas={"f.c": "items"}, use_clang=False,
                            cache_dir=self.tmp / "cache")
        self.assertEqual([f["name"] for f in idx["functions"]], ["f"])
        return idx

    def test_join_by_line_and_by_name(self):
        idx = self.make_index()
        self.write("crates/a/src/lib.rs", "// C: f.c f\n")
        self.write("crates/a/src/other.rs", "// f.c:2\n")
        self.write("crates/a/tests/t.rs", "// f.c:2\n")
        self.write("crates/a/src/late.rs", "#[cfg(test)]\nmod t {\n// f.c f\n}\n")
        self.write("crates/a/src/b/tests.rs", "// f.c f\n")
        self.write("crates/a/src/b_tests.rs", "// f.c f\n")
        self.write("crates/nethacked-sim/src/owner_persistence/x.rs", "// f.c f\n")
        self.write("crates/nethacked-data/src/generated/y.rs", "// f.c f\n")
        c_logic.join(idx, self.tmp / "crates")
        fn = idx["functions"][0]
        self.assertEqual(fn["rust_src"], ["a/src/lib.rs", "a/src/other.rs"])
        self.assertEqual(fn["rust_test"], ["a/src/b/tests.rs", "a/src/b_tests.rs", "a/src/late.rs", "a/tests/t.rs"])

    def test_check_fails_when_join_is_stale(self):
        idx = self.make_index()
        index, cov, crates = (self.tmp / "i.json", self.tmp / "c.md", self.tmp / "crates")
        crates.mkdir()
        c_logic.join(idx, crates)
        index.write_text(c_logic.dump_index(idx))
        cov.write_text(c_logic.render_coverage(idx))
        args = ["--index", str(index), "--coverage", str(cov), "--crates", str(crates)]
        self.assertEqual(c_logic.main(["--check", *args]), 0)
        self.write("crates/a/src/new.rs", "// C: f.c f\n")
        self.assertEqual(c_logic.main(["--check", *args]), 1)
        self.assertEqual(c_logic.main(["--join", *args]), 0)
        self.assertEqual(c_logic.main(["--check", *args]), 0)


def rec(name, calls=(), file="a.c", line=1):
    return {"name": name, "file": file, "line": line, "end": line + 1, "rng": 1, "msg": 0,
            "prompts": [], "calls": list(calls), "flags": [], "rust_src": [], "rust_test": []}


class SheetTests(Base):
    @unittest.skipUnless(CLANG, "clang not available")
    def test_sheet_puts_roll_before_its_condition(self):
        path = self.write("f.c", F_C)
        self.assertEqual(c_logic.sheet_lines("f", path=path, mech=set()),
                         ["ROLL rn2(3)", "IF !rn2(3)", '  MSG pline "Hi"', "ASK yn", 'RET yn("Really?")'])

    @unittest.skipUnless(CLANG, "clang not available")
    def test_sheet_nests_else_and_switch_and_prefixes_lines(self):
        path = self.write("nh/src/a.c", AD_C)
        idx = c_logic.build(path.parent.parent, areas={"a.c": "items"}, use_clang=False,
                            cache_dir=self.tmp / "cache")
        self.assertEqual(c_logic.sheet_lines("ad_fire", src=path.parent.parent, index=idx),
                         ["IF x", '  MSG pline "burn"', "ELSE", "  ROLL rn2(2)"])
        self.assertEqual(c_logic.numbered_sheet("ad_cold", src=path.parent.parent, index=idx),
                         [(11, "SWITCH x"), (12, "  CASE 1"), (13, '    MSG pline "%s"'), (15, "  CASE default")])

    def test_card_is_at_most_40_lines(self):
        names = [f"c{i}" for i in range(60)]
        idx = {"functions": [rec("root", names)] + [rec(n, line=i + 5) for i, n in enumerate(names)]}
        card = c_logic.card_lines("root", idx)
        self.assertEqual(len(card), 40)
        self.assertIn("... ", card[-1])
        self.assertIn("a.c:1 root", card[1])

    def test_card_reaches_two_calls_and_skips_busy_callees(self):
        busy = [rec(f"u{i}", ["util"]) for i in range(25)]
        idx = {"functions": [rec("root", ["mid", "util"]), rec("mid", ["leaf"]), rec("leaf", ["deep"]),
                             rec("deep"), rec("util")] + busy}
        card = c_logic.card_lines("root", idx)
        names = [line.split()[1] for line in card[1:] if "skipped" not in line]
        self.assertEqual(names, ["root", "mid", "leaf"])
        self.assertTrue(card[-1].startswith("skipped (25+ callers): util"))

    @unittest.skipUnless(CLANG, "clang not available")
    def test_stubs_have_one_handler_per_function_and_a_dispatch(self):
        path = self.write("nh/src/a.c", AD_C)
        idx = c_logic.build(path.parent.parent, areas={"a.c": "items"}, use_clang=False,
                            cache_dir=self.tmp / "cache")
        text = "\n".join(c_logic.family_stubs("ad_", idx, path.parent.parent))
        for name, tag in (("ad_fire", "Fire"), ("ad_cold", "Cold")):
            self.assertEqual(text.count(f"fn {name}(ctx: &mut Ctx)"), 1)
            self.assertIn(f"// C: a.c {name}", text)
            self.assertIn(f"Tag::{tag} => {name}(ctx),", text)
        self.assertIn("    //   ROLL rn2(2)", text)
        self.assertIn("match tag {", text)

    def test_messages_list_text_and_skip_comments(self):
        path = self.write("nh/src/m.c", MSG_C)
        idx = c_logic.build(path.parent.parent, areas={"m.c": "items"}, use_clang=False,
                            cache_dir=self.tmp / "cache")
        rows = c_logic.message_rows(idx, path.parent.parent)
        self.assertEqual([r[1:] for r in rows], [(5, "m", "pline", "a, %d"), (6, "m", "You", "bc"),
                                                   (7, "m", "pline1", "<foo>")])
        self.assertTrue(c_logic.render_messages(rows).startswith("file\tline\tfunction\tcall\ttext\n"))


if __name__ == "__main__":
    unittest.main()

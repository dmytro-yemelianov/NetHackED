#!/usr/bin/env python3
"""Tests for scripts/plan/sheet_skeleton.py on sheet fixtures (no NetHack tree needed)."""
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "plan"))
import sheet_skeleton as sk  # noqa: E402

# An extended sheet, as `sheet_skeleton.py F --dump-sheet` prints it.
SHEET = """\
# C t.c:10 int f(int n, boolean incr)
   11 LET int num = n
   12 IF !num
   13   ROLL rn2(4)
   13   ROLL rnd(6)
   13   SET num = (rn2(4) ? 1 : rnd(6))
   14 ELSE
   14   IF num > 3
   15     ROLL rnd(10)
   15     SET num = rnd(10)
   16 ROLL rn2(3)
   16 IF incr && !rn2(3)
   17   MSG You("feel %s.", !incr ? "odd" : "fine")
   18 SWITCH num
   19   CASE 1
   20   CASE 2
   20     CALL adjattrib(A_STR, num, -1)
   21     BREAK
   22   CASE 3
   22     DO newsym(u.ux, u.uy)
   23   CASE default
   23     RET 0
   24 LET int i
   24 LOOP for i = 0; i < 3; i++
   25   IF i == 1
   25     CONTINUE
   26   ROLL rn1(10, 6)
   26   SET num += rn1(10, 6)
   27 DEBUG debugpline1("x %d", num)
   28 ROLL rn2(5)
   29 ROLL rn2(2)
   28 RET !!rn2(5) && !!rn2(2)
"""
GOTO_SHEET = """\
# C g.c:1 void g(int x)
    2 IF x > 1
    3   GOTO out
    4 IF x > 2
    5   IF x > 3
    6     GOTO out
    7 MSG pline("middle")
    8 LABEL out
    9 MSG pline("end")
"""
# What `c_logic.py --sheet` prints: no full C text on SET/CALL/MSG.
PLAIN_SHEET = """\
  314 IF !incr
  315   MSG You_feel "more experienced."
  349 SET u.ulevel
  355 CALL adjabil
  673 ROLL rn1
"""
MESSAGES = (
    "file\tline\tfunction\tcall\ttext\n"
    "t.c\t17\tf\tYou\tfeel %s.\n"
    "g.c\t7\tg\tpline\tmiddle\n"
    "x.c\t315\tpluslvl\tYou_feel\tmore experienced.\n"
)
C_SRC = (
    "int rn2(int); int rnd(int); void pline(const char *, ...);\n"
    "int\nh(int n)\n{\n"
    "    int num = n;\n"
    "    if (!num)\n        num = (rn2(4) ? 1 : rnd(6));\n"
    "    else if (num > 3 && !rn2(3))\n        pline(\"Big %d.\", num);\n"
    "    return num;\n}\n"
)
CLANG = shutil.which("clang")


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        (self.tmp / "m.tsv").write_text(MESSAGES)
        self.msgs = sk.load_messages(self.tmp / "m.tsv")

    def skel(self, sheet, mech=("adjattrib", "adjabil")):
        meta, events = sk.read_sheet(sheet)
        return sk.skeleton(meta, events, self.msgs, mech, None)

    def code(self, sheet):
        """Skeleton lines without their trailing C comments."""
        return [re.sub(r" // .*$", "", ln).strip() for ln in self.skel(sheet) if not ln.startswith("//")]


class DrawTests(Base):
    def test_each_draw_once_in_c_order(self):
        text = "\n".join(self.code(SHEET))
        calls = re.findall(r"self\.(rn2|rnd|rn1)\(([^()]*)\)", text)
        self.assertEqual(calls, [("rn2", "4"), ("rnd", "6"), ("rnd", "10"), ("rn2", "3"),
                                 ("rn1", "10, 6"), ("rn2", "5"), ("rn2", "2")])

    def test_conditional_draws_stay_conditional(self):
        code = self.code(SHEET)
        self.assertIn("num = (if self.rn2(4) != 0 { 1 } else { self.rnd(6) });", code)
        self.assertIn("if incr && self.rn2(3) == 0 {", code)
        self.assertIn("return self.rn2(5) != 0 && self.rn2(2) != 0;", code)

    def test_macro_draw_keeps_its_arguments(self):
        self.assertIn("num += self.rn1(10, 6);", self.code(SHEET))


class FlowTests(Base):
    def test_signature_and_c_condition_as_comment(self):
        lines = self.skel(SHEET)
        self.assertIn("pub(crate) fn f(&mut self, n: _ /* int */, incr: _ /* boolean */) -> _ /* int */ {",
                      lines)
        self.assertTrue(any(ln.strip().startswith("if !num {") and ln.endswith("// C t.c:12 if (!num)")
                            for ln in lines))

    def test_else_if_chain(self):
        code = self.code(SHEET)
        self.assertIn("} else if num > 3 {", code)
        self.assertEqual(sum(ln.startswith("} else") for ln in code), 1)

    def test_switch_merges_labels_drops_last_break_and_marks_fallthrough(self):
        lines = [ln for ln in self.skel(SHEET) if not ln.startswith("//")]
        code = self.code(SHEET)
        self.assertIn("match num {", code)
        self.assertIn("1 | 2 => {", code)
        self.assertIn("_ => {", code)
        self.assertNotIn("_ => {}", code)  # C has a default
        self.assertNotIn("break;", code[code.index("1 | 2 => {"):code.index("3 => {")])
        arm = lines[code.index("3 => {"):code.index("_ => {")]
        self.assertTrue(any("falls through" in ln for ln in arm))

    def test_for_loop_runs_its_step_before_continue(self):
        code = self.code(SHEET)
        start = code.index("while i < 3 {")
        self.assertEqual(code[start - 1], "i = 0;")
        body = code[start:]
        self.assertEqual(body[1:4], ["if i == 1 {", "i += 1;", "continue;"])
        self.assertEqual(body[body.index("num += self.rn1(10, 6);") + 1], "i += 1;")

    def test_forward_goto_becomes_labeled_break(self):
        code = self.code(GOTO_SHEET)
        self.assertEqual(code[1], "'out: {")
        self.assertEqual(code.count("break 'out;"), 2)
        lines = [ln.strip() for ln in self.skel(GOTO_SHEET) if not ln.startswith("//")]
        label = next(k for k, ln in enumerate(lines) if ln.startswith("// out:"))
        self.assertEqual(code[label - 1], "}")  # the labeled block ends just before the label
        self.assertLess(code.index('msg!(pline, "middle");'), label)

    def test_calls_keep_c_names(self):
        code = self.code(SHEET)
        self.assertIn('adjattrib(todo!("A_STR"), num, -1);', code)
        self.assertIn('newsym(todo!("u.ux"), todo!("u.uy"));', code)


class MessageTests(Base):
    def test_message_text_line_and_ternary(self):
        lines = self.skel(SHEET)
        hit = [ln for ln in lines if "msg!(You" in ln]
        self.assertEqual(len(hit), 1)
        self.assertIn('msg!(You, "feel %s.", if !incr { "odd" } else { "fine" });', hit[0])
        self.assertTrue(hit[0].endswith("// C t.c:17 logic-messages.tsv"))

    def test_message_missing_from_tsv_is_flagged(self):
        hit = [ln for ln in self.skel(GOTO_SHEET) if '"end"' in ln]
        self.assertTrue(hit[0].endswith("not in logic-messages.tsv"))

    def test_debug_output_is_a_comment(self):
        hit = [ln for ln in self.skel(SHEET) if "debugpline1" in ln]
        self.assertEqual(len(hit), 1)
        self.assertTrue(hit[0].strip().startswith("// debugpline1("))


class FormatTests(Base):
    def test_plain_c_logic_sheet(self):
        meta, events = sk.read_sheet(PLAIN_SHEET, "pluslvl")
        meta["file"] = "x.c"
        code = [re.sub(r" // .*$", "", ln).strip()
                for ln in sk.skeleton(meta, events, self.msgs, {"adjabil"}, None) if ln[:2] != "//"]
        self.assertIn('msg!(You_feel, "more experienced.");', code)
        self.assertIn('todo!("set u.ulevel");', code)
        self.assertIn("adjabil(todo!());", code)
        self.assertIn("self.rn1(todo!());", code)

    def test_dump_and_read_round_trip(self):
        meta, events = sk.read_sheet(SHEET)
        again = sk.read_sheet("\n".join(sk.dump_sheet(meta, events)))
        self.assertEqual(again, (meta, events))

    def test_counts(self):
        meta, events = sk.read_sheet(SHEET)
        self.assertEqual(sk.decision_points(events),
                         {"if": 4, "else": 1, "case": 4, "loop": 1, "draw": 7, "msg": 1})

    def test_expression_tree(self):
        tree = sk.Expr("a && (b || !rn2(3)) ? x : (int) (c && d)").parse()
        self.assertEqual(tree[0], "tern")
        self.assertEqual(tree[1], ("and", [("atom", "a"), ("paren", ("or", [("atom", "b"),
                                                                              ("atom", "!rn2(3)")]))]))
        self.assertEqual(tree[3], ("paren", ("and", [("atom", "c"), ("atom", "d")])))


class ClangTests(Base):
    @unittest.skipUnless(CLANG, "clang not available")
    def test_from_c_source(self):
        src = self.tmp / "nh"
        (src / "src").mkdir(parents=True)
        (src / "include").mkdir()
        (src / "src" / "h.c").write_text(C_SRC)
        meta, events = sk.extended_sheet("h.c:h", str(src), None)
        self.assertEqual((meta["file"], meta["line"], meta["params"]), ("h.c", 3, [("n", "int")]))
        code = [re.sub(r" // .*$", "", ln).strip() for ln in sk.skeleton(meta, events, {}, (), None) if ln[:2] != "//"]
        self.assertIn("let mut num = n;", code)
        self.assertIn("num = (if self.rn2(4) != 0 { 1 } else { self.rnd(6) });", code)
        self.assertIn("} else if num > 3 && self.rn2(3) == 0 {", code)
        self.assertIn('msg!(pline, "Big %d.", num);', code)
        self.assertIn("return num;", code)

    @unittest.skipUnless(CLANG, "clang not available")
    def test_draw_in_nested_macro_argument_is_drawn_once(self):
        src = self.tmp / "nh"
        (src / "src").mkdir(parents=True)
        (src / "include").mkdir()
        (src / "include" / "m.h").write_text(
            "int rn2(int); void losehp(int);\n#define rn1(x, y) (rn2(x) + (y))\n"
            "#define HALF(d) (flag ? ((d) + 1) / 2 : (d))\nextern int flag;\n")
        (src / "src" / "k.c").write_text('#include "m.h"\nvoid\nk(void)\n{\n    losehp(HALF(rn1(5, 10)));\n}\n')
        meta, events = sk.extended_sheet("k.c:k", str(src), None)
        self.assertTrue(all(3 <= ln <= 6 for ln, _, _ in events))  # nothing located in the header
        code = [re.sub(r" // .*$", "", ln).strip() for ln in sk.skeleton(meta, events, {}, (), None) if ln[:2] != "//"]
        self.assertEqual("\n".join(code).count("self.rn1(5, 10)"), 1)


if __name__ == "__main__":
    unittest.main()

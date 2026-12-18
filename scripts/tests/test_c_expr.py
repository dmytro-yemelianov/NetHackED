#!/usr/bin/env python3
"""Tests for scripts/plan/c_expr.py and the map-driven part of sheet_skeleton.py (no NetHack tree)."""
import contextlib
import io
import re
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "plan"))
import c_expr  # noqa: E402
import sheet_skeleton as sk  # noqa: E402

CMAP = c_expr.default_map()


def tr(text, ltypes=None, boolean=False, mech=()):
    r = c_expr.translate(text, c_expr.Scope(ltypes or {}, mech, CMAP), boolean)
    return r and r[0]


class Atoms(unittest.TestCase):
    def test_globals_and_macros(self):
        self.assertEqual(tr("u.ux"), "self.hero_coord().x")
        self.assertEqual(tr("ACURR(A_CON)"), "self.hero_attr(A_CON)")
        self.assertEqual(tr("u.uhp < u.uhpmax"), "self.uhp().0 < self.uhp().1")

    def test_unknown_atom_stays_todo(self):
        self.assertIsNone(tr("u.nosuchfield"))
        self.assertIsNone(tr("u.ux + zorkmid"))
        self.assertIsNone(tr("levl[x][y].typ", {"x": "int", "y": "int"}))

    def test_one_unknown_atom_spoils_the_whole_expression(self):
        self.assertIsNone(tr("u.ux == u.usteed"))
        self.assertIsNone(tr("!Regeneration && u.no_such_field"))

    def test_locals_and_literals_pass_through(self):
        t = {"hpinc": "int", "tmpVal": "int"}
        self.assertEqual(tr("hpinc + 1", t), "hpinc + 1")
        self.assertEqual(tr("tmpVal * 2", t), "tmp_val * 2")
        self.assertEqual(tr("TRUE"), "true")

    def test_rust_keyword_local_is_raw(self):
        self.assertEqual(tr("type + 1", {"type": "int"}), "r#type + 1")

    def test_mechanics_call_kept_by_c_name_only_if_known(self):
        self.assertEqual(tr("adjabil(1, 2)", mech={"adjabil"}), "adjabil(1, 2)")
        self.assertIsNone(tr("adjabil(1, 2)"))


class Operators(unittest.TestCase):
    def test_not_of_int_is_compare_to_zero(self):
        self.assertEqual(tr("!n", {"n": "int"}), "n == 0")
        self.assertEqual(tr("!flag", {"flag": "boolean"}), "!flag")

    def test_condition_of_int(self):
        self.assertEqual(tr("n", {"n": "int"}, boolean=True), "n != 0")

    def test_precedence_parentheses(self):
        t = {"a": "int", "b": "int"}
        self.assertEqual(tr("(a + b) * 2", t), "(a + b) * 2")
        self.assertEqual(tr("a - (b - 1)", t), "a - (b - 1)")
        self.assertEqual(tr("sgn(a + b)", t), "(a + b).signum()")

    def test_ternary(self):
        t = {"a": "int", "b": "int"}
        self.assertEqual(tr("a > 1 ? a : b", t), "if a > 1 { a } else { b }")

    def test_draw_is_an_engine_call(self):
        self.assertEqual(tr("rn2(20) > 3"), "self.rn2(20) > 3")
        self.assertEqual(tr("!rn2(3)"), "self.rn2(3) == 0")

    def test_assignment_and_increment_are_not_expressions(self):
        self.assertIsNone(tr("a = 3", {"a": "int"}))
        self.assertIsNone(tr("a++", {"a": "int"}))
        self.assertIsNone(tr("sizeof(a)", {"a": "int"}))


class Types(unittest.TestCase):
    def test_unordered_enum_allows_only_equality(self):
        self.assertEqual(tr("u.uhs == HUNGRY"), "self.hunger_state() == HungerState::Hungry")
        self.assertIsNone(tr("u.uhs <= WEAK"))

    def test_ordered_enum_compares(self):
        self.assertIsNotNone(tr("near_capacity() > SLT_ENCUMBER"))

    def test_enum_against_int_is_refused(self):
        self.assertIsNone(tr("u.uhs == 3"))

    def test_nullable_handle_only_against_null_or_in_a_condition(self):
        self.assertEqual(tr("svc.context.victual.piece == NULL"), "self.moveloop.victual.piece.is_none()")
        self.assertEqual(tr("svc.context.victual.piece", boolean=True), "self.moveloop.victual.piece.is_some()")
        self.assertIsNone(tr("svc.context.victual.piece"))

    def test_field_of_a_typed_local(self):
        t = {"mtmp": "struct monst *", "otmp": "struct obj *"}
        self.assertEqual(tr("mtmp->mhp", t), "self.arena.actors[mtmp].hp")
        self.assertEqual(tr("otmp->quan > 1", t), "self.arena.items[otmp].quantity > 1")
        self.assertEqual(tr("otmp->cursed", t), "self.arena.items[otmp].buc == Buc::Cursed")

    def test_field_of_an_untyped_pointer_is_refused(self):
        self.assertIsNone(tr("mtmp->mhp", {"mtmp": "struct trap *"}))

    def test_dot_on_a_pointer_is_refused(self):
        self.assertIsNone(tr("mtmp.mhp", {"mtmp": "struct monst *"}))

    def test_call_argument_types_checked(self):
        self.assertIsNone(tr("ACURR(u.uhs)"))

    def test_place(self):
        t = {"i": "int"}
        sc = c_expr.Scope(t, (), CMAP)
        self.assertEqual(c_expr.place("AEXE(i)", sc)[0], "self.progress.attr_exercise[i]")
        self.assertIsNone(c_expr.place("u.uhs", sc))  # a computed value, not assignable
        self.assertIsNone(c_expr.place("u.nosuchfield", sc))

    def test_case_label_follows_head_type(self):
        self.assertEqual(c_expr.case_label("AD_DRST", "damagetype", CMAP), "DamageType::DrainStr")
        self.assertIsNone(c_expr.case_label("AD_DRST", "hunger", CMAP))


class MapFile(unittest.TestCase):
    def test_rules_read_names_from_the_generated_tables(self):
        self.assertIn("PM_NEWT", CMAP.consts)
        self.assertEqual(CMAP.consts["PM_NEWT"][0], "MonsterSpeciesId::NEWT")

    def test_every_template_fills_cleanly(self):
        for section, c, e in CMAP.entries():
            self.assertNotRegex(re.sub(r"\{\d+\}", "", e["rust"]), r"[{}]\d", f"{section} {c}")
            self.assertNotIn("todo!", e["rust"], f"{section} {c}")

    def test_place_entries_are_not_calls_of_computed_values(self):
        for section, c, e in CMAP.entries():
            if e.get("place"):
                self.assertFalse(e["rust"].endswith(")"), f"{section} {c} is a call, not a place")


# A sheet whose only unmapped atom is the second condition.
SHEET = """\
# C t.c:10 void f(int num, struct monst * mtmp)
   11 IF num > u.ulevel
   12   SET mtmp->mhp = 1
   13 IF u.no_such_field
   14   SET u.uexp += 2
"""


class Skeleton(unittest.TestCase):
    def lines(self, cmap="default"):
        meta, events = sk.read_sheet(SHEET)
        return [ln for ln in sk.skeleton(meta, events, {}, (), cmap) if not ln.startswith("//")]

    def test_mapped_condition_is_rust_and_keeps_its_c_comment(self):
        ln = next(x for x in self.lines() if "self.hero_level()" in x)
        self.assertTrue(ln.strip().startswith("if num > self.hero_level() {"), ln)
        self.assertTrue(ln.endswith("// C t.c:11 if (num > u.ulevel)"), ln)

    def test_unmapped_condition_stays_todo(self):
        self.assertTrue(any('todo!("u.no_such_field")' in x for x in self.lines()))

    def test_assignment_places_are_mapped(self):
        code = [re.sub(r" // .*$", "", x).strip() for x in self.lines()]
        self.assertIn("self.arena.actors[mtmp].hp = 1;", code)
        self.assertIn("self.progress.exp += 2;", code)

    def test_without_the_map_every_global_is_todo(self):
        code = "\n".join(self.lines(None))
        self.assertIn('todo!("num > u.ulevel")', code)
        self.assertNotIn("self.hero_level()", code)

    def test_every_code_line_keeps_a_c_comment(self):
        for x in self.lines():
            if x.strip() and not x.strip().startswith(("}", "pub(crate) fn")):
                self.assertIn("// C ", x, x)


class Cli(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def run_main(self, argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(sk.main(argv), 0)
        return out.getvalue()

    def test_functions_make_one_file_with_a_header_per_function(self):
        sheet = self.tmp / "s.txt"
        sheet.write_text(SHEET)
        out = self.run_main(["--functions", "t.c:f, t.c:f", "--sheet-file", str(sheet)])
        self.assertEqual(out.count("// ---- t.c:f"), 2)
        self.assertEqual(out.count("pub(crate) fn f("), 2)

    def test_single_function_has_no_header(self):
        sheet = self.tmp / "s.txt"
        sheet.write_text(SHEET)
        self.assertNotIn("// ----", self.run_main(["f", "--sheet-file", str(sheet)]))

    def test_no_map_flag(self):
        sheet = self.tmp / "s.txt"
        sheet.write_text(SHEET)
        out = self.run_main(["f", "--no-map", "--sheet-file", str(sheet)])
        self.assertIn('todo!("num > u.ulevel")', out)

    def test_cluster_functions_from_a_page(self):
        page = self.tmp / "c.md"
        page.write_text("| Cluster | Functions |\n|---|---|\n"
                        "| M9-01 | a.c: one, two; b.c: three | 5 |\n| M9-02 | c.c: four | 1 |\n")
        self.assertEqual(sk.cluster_functions("M9-01", page), ["a.c:one", "a.c:two", "b.c:three"])
        with self.assertRaises(SystemExit):
            sk.cluster_functions("M9-99", page)

    def test_cluster_functions_of_the_committed_page(self):
        # The page renumbers its clusters as functions get ported (the
        # logic join), so take its first cluster rather than a fixed id.
        rows = re.findall(r"^\| (M\d+-\d+) \|", Path(sk.CLUSTERS).read_text(), re.M)
        fns = sk.cluster_functions(rows[0])
        self.assertTrue(fns)
        self.assertTrue(all(re.fullmatch(r"\w+\.c:\w+", f) for f in fns), fns)

    def test_a_name_is_required(self):
        with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
            sk.main([])


if __name__ == "__main__":
    unittest.main()

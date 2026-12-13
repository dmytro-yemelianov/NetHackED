#!/usr/bin/env python3
"""Tests for scripts/extract/gen_mondata.py (the macros of include/mondata.h as Rust). No NetHack tree."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "extract"))
import gen_mondata as gm  # noqa: E402


def data(*macros):
    """A small data set: each macro is (name, body) of one parameter `ptr`."""
    return {
        "macro": [{"name": n, "params": ["ptr"], "body": b, "src": f"include/mondata.h:{i + 1}"}
                  for i, (n, b) in enumerate(macros)],
        "monster_class": [{"id": "eye", "symbol": "e"}, {"id": "ghost", "symbol": " "}],
        "flag": [{"group": "m1", "name": "fly", "bit": 1}, {"group": "m1", "name": "nohands", "bit": 0x2000},
                 {"group": "m2", "name": "lord", "bit": 0x400}, {"group": "m2", "name": "prince", "bit": 0x800}],
        "monster": [{"id": "JACKAL", "gen": ["geno", "uniq"]}, {"id": "HEZROU"}, {"id": "VROCK"}],
    }


def build(*macros):
    saved = dict(gm.EXCLUDED)
    gm.EXCLUDED.clear()
    try:
        return gm.build(data(*macros))
    finally:
        gm.EXCLUDED.update(saved)


def body(text, name):
    start = text.index(f"pub fn {name}(")
    return text[start:text.index("\n}\n", start) + 3]


class Translate(unittest.TestCase):
    def test_flag_test_is_a_bool(self):
        out = build(("is_flyer", "(((ptr)->mflags1 & M1_FLY) != 0L)"))
        self.assertIn("pub fn is_flyer(m: &MonsterDef) -> bool {\n    (m.flags1 & mflags::M1_FLY) != 0\n}", out)

    def test_masked_word_is_nonzero(self):
        out = build(("lordly", "(((ptr)->mflags2 & M2_LORD))"))
        self.assertIn("(m.flags2 & mflags::M2_LORD) != 0", out)
        self.assertIn("C returns the masked word", out)

    def test_class_species_and_calls(self):
        out = build(("is_flyer", "(((ptr)->mflags1 & M1_FLY) != 0L)"),
                    ("is_floater", "((ptr)->mlet == S_EYE || (ptr) == &mons[PM_HEZROU])"),
                    ("both", "(is_flyer(ptr) && !is_floater(ptr))"))
        self.assertIn("(m.glyph == 'e') || (m.id == Some(MonsterSpeciesId::HEZROU))", out)
        self.assertIn("is_flyer(m) && !is_floater(m)", out)

    def test_species_order_and_conditional(self):
        out = build(("rank", "!is_x(ptr) ? 0 : ((ptr) >= &mons[PM_HEZROU]) ? 1 : 2"),
                    ("is_x", "((ptr)->msize < MZ_SMALL)"))
        text = body(out, "rank")
        self.assertIn("-> i32", text)
        self.assertIn("if !is_x(m) {\n        0\n    } else if m.id.is_some_and(|id| id.index() >= MonsterSpeciesId::HEZROU.index())",
                      text)

    def test_branches_of_one_value_share_a_test(self):
        out = build(("light", "((ptr) == &mons[PM_HEZROU] ? 1 : (ptr) == &mons[PM_VROCK] ? 1 : 0)"))
        self.assertEqual(body(out, "light").count("{\n"), 3)  # fn, if, else: one `if` for both species

    def test_attacks(self):
        out = build(("armed", "attacktype(ptr, AT_WEAP)"),
                    ("digests", "(dmgtype_fromattack((ptr), AD_DGST, AT_ENGL) != 0)"),
                    ("twice", "((((ptr)->mattk[0].aatyp == AT_WEAP) + ((ptr)->mattk[1].aatyp == AT_WEAP)) > 1)"))
        self.assertIn("m.attacks.iter().any(|a| a.at == AttackType::Weapon)", out)
        self.assertIn("a.ad == DamageType::Digest && a.at == AttackType::Engulf", out)
        self.assertIn("m.attacks.first().is_some_and(|a| a.at == AttackType::Weapon) as i32", out)

    def test_geno_flag(self):
        out = build(("uniq", "(((ptr)->geno & G_UNIQ) != 0)"))
        self.assertIn('m.gen_flags.iter().any(|g| g == "uniq")', out)


class Refuses(unittest.TestCase):
    def refused(self, *macros):
        with self.assertRaises(gm.Unsupported) as e:
            build(*macros)
        return str(e.exception)

    def test_unknown_syntax_names_the_macro(self):
        self.assertTrue(self.refused(("odd", "((ptr)->mflags1 << 2)")).startswith("odd:"))

    def test_unknown_field_name_and_species(self):
        self.assertIn("mfoo", self.refused(("f", "((ptr)->mfoo & M1_FLY)")))
        self.assertIn("PM_NOPE", self.refused(("s", "((ptr) == &mons[PM_NOPE])")))
        self.assertIn("M1_NOPE", self.refused(("s", "(((ptr)->mflags1 & M1_NOPE) != 0L)")))

    def test_a_macro_with_two_arguments_must_be_excluded(self):
        gm.EXCLUDED.clear()
        d = data(("pair", "((ptr)->msize < typ)"))
        d["macro"][0]["params"] = ["ptr", "typ"]
        try:
            with self.assertRaises(gm.Unsupported) as e:
                gm.build(d)
        finally:
            gm.EXCLUDED.update(ORIGINAL)
        self.assertIn("pair", str(e.exception))

    def test_a_call_of_an_unknown_function(self):
        self.assertIn("num_horns", self.refused(("horns", "(num_horns(ptr) > 0)")))


ORIGINAL = dict(gm.EXCLUDED)


class RealData(unittest.TestCase):
    def test_every_macro_is_generated_or_excluded_with_a_reason(self):
        d = gm.load_all()
        names = {m["name"] for m in d["macro"]}
        self.assertLessEqual(set(gm.EXCLUDED), names)
        text = gm.build(d)
        for n in names - set(gm.EXCLUDED):
            self.assertIn(f"pub fn {n}(m: &MonsterDef)", text)
        for why in gm.EXCLUDED.values():
            self.assertTrue(why)

    def test_the_file_on_disk_is_current(self):
        self.assertEqual(gm.OUT.read_text(), gm.build(gm.load_all()))


if __name__ == "__main__":
    unittest.main()

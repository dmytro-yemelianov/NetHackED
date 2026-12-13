#!/usr/bin/env python3
# reads: crates/
"""Tests for scripts/plan/engine_map.py, on the tree it is run in and on a small fixture tree."""
import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[0] / "plan"))
import engine_map as em  # noqa: E402
import sheet_skeleton as sk  # noqa: E402


def run(*argv):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        em.main(list(argv))
    return out.getvalue()


def section(text, name):
    """The map of one function: from its `## file:name` heading to the next."""
    m = re.search(rf"^## [\w.]+:{re.escape(name)}$.*?(?=^## |\Z)", text, re.S | re.M)
    assert m, f"no section for {name}"
    return m.group(0)


class Definitions(unittest.TestCase):
    def test_find_ac_macro_with_location(self):
        sec = section(run("--functions", "find_ac"), "find_ac")
        m = re.search(r"- `ARM_BONUS` \(include/hack\.h:(\d+)\)\n((?:    .*\n?)+)", sec)
        self.assertTrue(m, sec)
        self.assertIn("#define ARM_BONUS(obj)", m.group(2))
        self.assertLessEqual(len(m.group(2).splitlines()), em.DEF_CAP)
        self.assertIn("`u.uac` (include/you.h:", sec)

    def test_definitions_sorted(self):
        sec = section(run("--functions", "find_ac"), "find_ac").split("C definitions")[1]
        names = re.findall(r"^- `(\w+)` \(include", sec, re.M)
        self.assertEqual(names, sorted(names))


class Size(unittest.TestCase):
    def test_totals_add_up(self):
        rows = [[c.strip() for c in l.strip("|").split("|")] for l in run("--size", "--card", "S4,S6").splitlines()[2:]]
        self.assertEqual([r[0] for r in rows], ["S4", "S6", "**total**"])
        for col in (1, 2, 3, 4):
            self.assertEqual(sum(int(r[col]) for r in rows[:2]), int(rows[2][col]))
        for r in rows[:2]:
            self.assertEqual(int(r[1]), int(r[3]) + int(r[4]))
            self.assertGreater(int(r[2]), 0)


class RealTree(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.text = run("--functions", "find_ac,setworn,use_skill")

    def test_counterparts(self):
        for name, path, fn in (("find_ac", "crates/nethacked-sim/src/worn/ac.rs", "find_ac"),
                               ("setworn", "crates/nethacked-sim/src/worn.rs", "setworn"),
                               ("use_skill", "crates/nethacked-sim/src/skills/mod.rs", "use_skill")):
            sec = section(self.text, name)
            self.assertRegex(sec, rf"`{re.escape(path)}:[\d,]+` fn `{fn}`", name)

    def test_callers(self):
        for name in ("find_ac", "setworn", "use_skill"):
            sec = section(self.text, name)
            self.assertRegex(sec, r"callers \(\d+", name)
            self.assertRegex(sec, r"\n    - `crates/\S+:\d+` ", name)

    def test_caller_cap(self):
        sec = section(self.text, "setworn")
        self.assertLessEqual(len(re.findall(r"^    - `crates/", sec, re.M)), em.CALLER_CAP)

    def test_deterministic(self):
        self.assertEqual(run("--functions", "find_ac,setworn,use_skill"), self.text)
        self.assertEqual(run("--functions", "setworn,use_skill,find_ac"), self.text)

    def test_globals_and_texts(self):
        sec = section(run("--functions", "dowear"), "dowear")
        self.assertIn("- `uarm` -> `self.equipment.worn(ArmorSlot::Suit)`", sec)
        self.assertIn("Don't even bother.", sec)

    def test_card_lists_the_functions(self):
        text = run("--card", "S3")
        for name in ("dowear", "dotakeoff", "doddoremarm", "canwearobj", "Armor_on"):
            self.assertRegex(text, rf"(?m)^## [\w.]+:{name}$", name)

    def test_counterparts_match_the_index_join(self):
        """Every file the index's own join finds for a function holds a citation engine_map lists."""
        c = em.CTree(em.REPO, em.REPO / "NetHack-5.0.0", em.REPO / "data/nethack-5.0/logic-index.json")
        for name in ("dowear", "canwearobj"):
            rec = c.resolve(name)[0]
            engine = em.Engine(em.REPO)
            files = {p.removeprefix("crates/") for p, _, t in engine.cites([rec]) if not t}
            self.assertEqual(files, set(rec["rust_src"]), name)

    def test_skeleton_starts_with_the_map(self):
        with tempfile.TemporaryDirectory() as d:
            sheet = Path(d) / "s.txt"
            sheet.write_text("# C do_wear.c:2432 int dowear(void)\n 2440 RET 0\n")
            args = ["dowear", "--sheet-file", str(sheet)]
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                sk.main(args)
            lines = out.getvalue().splitlines()
            self.assertTrue(lines[0].startswith("// Engine map of C do_wear.c dowear"))
            self.assertIn("// ## Engine counterparts and their callers", lines)
            self.assertTrue(all(ln.startswith("//") for ln in lines[:lines.index("")]))
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                sk.main(args + ["--no-engine-map"])
            self.assertTrue(out.getvalue().startswith("// Skeleton of C do_wear.c dowear"))


def make_tree(root, lib):
    """A tree of its own: C functions `lonely` and `cited` (which calls it), a Rust lib, a plan."""
    r = Path(root)
    (r / "data/nethack-5.0").mkdir(parents=True)
    (r / "NetHack-5.0.0/src").mkdir(parents=True)
    (r / "crates/x/src").mkdir(parents=True)
    (r / "docs").mkdir()
    (r / "NetHack-5.0.0/src/t.c").write_text(
        "void\nlonely(void)\n{\n    if (Blind)\n        You(\"see nothing.\");\n}\n\n"
        "void\ncited(void)\n{\n    lonely();\n}\n\n"
        "void\nunindexed(void)\n{\n    lonely();\n    lonely();\n}\n")
    fn = lambda n, line, end, calls: {"name": n, "file": "t.c", "line": line, "end": end, "area": "x",  # noqa: E731
                                      "parser": "regex", "rng": 0, "msg": 1, "prompts": [], "calls": calls,
                                      "cases": [], "flags": [], "rust_src": [], "rust_test": []}
    (r / "data/nethack-5.0/logic-index.json").write_text(
        '{"version":2,"files":{},"functions":' + em.c_logic.json.dumps(
            [fn("lonely", 2, 6, []), fn("cited", 9, 12, ["lonely"])]) + "}")
    (r / "data/nethack-5.0/logic-messages.tsv").write_text(
        "file\tline\tfunction\tcall\ttext\nt.c\t5\tlonely\tYou\tsee nothing.\n")
    (r / "crates/x/src/lib.rs").write_text(lib)
    (r / "docs/plan.md").write_text("### Task Z1: x\n\n- Sheet `cited`, `lonely`, `nothere`.\n\n"
                                    "### Task Z2: y\n\n`cited`\n\n"
                                    "### Task Z3: z\n\n- Sheet `cited`.\n\n"
                                    "**Ports** (card and sheet each): `unindexed`, `lonely`, `nothere`.\n")
    subprocess.run(["git", "init", "-q"], cwd=r, check=True)
    subprocess.run(["git", "add", "-A"], cwd=r, check=True)


LIB = ("pub struct W;\nimpl W {\n    /// C `cited`.\n    // C: t.c cited\n    pub fn cited_rs(&self) {\n"
       "        self.helper();\n    }\n    fn helper(&self) {\n        // C: t.c:5\n    }\n}\n"
       "fn use_it(w: &W) {\n    w.cited_rs();\n}\n")


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = self.tmp.name
        make_tree(self.root, LIB)
        # the fixture's C tree wins over an exported NETHACK_SRC
        patch = mock.patch.dict(os.environ, {"NETHACK_SRC": str(Path(self.root) / "NetHack-5.0.0")})
        patch.start()
        self.addCleanup(patch.stop)

    def test_counterparts_callers_and_texts(self):
        text = run("--root", self.root, "--functions", "lonely,cited")
        lonely, cited = section(text, "lonely"), section(text, "cited")
        self.assertIn("- `crates/x/src/lib.rs:9` fn `helper`", lonely)  # `t.c:5` is a line of lonely
        self.assertIn("- `crates/x/src/lib.rs:4` fn `cited_rs`", cited)  # the comment above the fn
        self.assertIn("    - `crates/x/src/lib.rs:13` fn `use_it`", cited)  # its caller
        self.assertIn("- `lonely` (t.c:2): `crates/x/src/lib.rs:9` fn `helper`", cited)  # a callee's counterpart
        self.assertIn('"see nothing." -> new', lonely)
        self.assertIn("- `Blind` -> ", lonely)

    def test_none(self):
        (Path(self.root) / "crates/x/src/lib.rs").write_text("fn f() {}\n")
        subprocess.run(["git", "add", "-A"], cwd=self.root, check=True)
        text = run("--root", self.root, "--functions", "lonely,cited")
        self.assertRegex(section(text, "lonely"), r"counterparts and their callers\n\n- none\n")
        self.assertIn("- `lonely` (t.c:2): none", section(text, "cited"))

    def test_enclosing_fn(self):
        engine = em.Engine(self.root)
        self.assertEqual(engine.enclosing("crates/x/src/lib.rs", 4), "cited_rs")
        self.assertEqual(engine.enclosing("crates/x/src/lib.rs", 9), "helper")

    def test_card(self):
        text = run("--root", self.root, "--card", "Z1", "--plan", "docs/plan.md")
        self.assertEqual(re.findall(r"^## (\S+)$", text, re.M), ["t.c:cited", "t.c:lonely"])
        text = run("--root", self.root, "--card", "Z2", "--plan", "docs/plan.md")
        self.assertEqual(re.findall(r"^## (\S+)$", text, re.M), ["t.c:cited"])

    def test_ports_line_is_the_list_and_reads_the_c_source(self):
        text = run("--root", self.root, "--card", "Z3", "--plan", "docs/plan.md")
        self.assertEqual(re.findall(r"^## (\S+)$", text, re.M), ["t.c:lonely", "t.c:unindexed"])  # not `cited`
        rows = run("--root", self.root, "--size", "--card", "Z3", "--plan", "docs/plan.md").splitlines()
        # unindexed is lines 15-19 of t.c (5 lines, in no index), lonely 2-6 (5)
        self.assertEqual([c.strip() for c in rows[2].strip("|").split("|")][:3], ["Z3", "2", "10"])

    def test_fixture_does_not_depend_on_nethack_src(self):
        for env in ({}, {"NETHACK_SRC": "/nonexistent"}):
            with mock.patch.dict(os.environ, env):
                if not env:
                    os.environ.pop("NETHACK_SRC", None)
                text = run("--root", self.root, "--src", str(Path(self.root) / "NetHack-5.0.0"),
                           "--card", "Z3", "--plan", "docs/plan.md")
                self.assertEqual(re.findall(r"^## (\S+)$", text, re.M), ["t.c:lonely", "t.c:unindexed"])

    def test_unknown_function(self):
        self.assertIn("not a C function", run("--root", self.root, "--functions", "nosuchfn"))


if __name__ == "__main__":
    unittest.main()

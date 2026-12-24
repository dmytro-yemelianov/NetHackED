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
                               ("setworn", "crates/nethacked-sim/src/worn/access.rs", "setworn"),
                               ("use_skill", "crates/nethacked-sim/src/skills/mod.rs", "use_skill")):
            sec = section(self.text, name)
            self.assertRegex(sec, rf"`{re.escape(path)}:[\d,]+` fn `{fn}`", name)

    def test_callers(self):
        for name in ("find_ac", "setworn", "use_skill"):
            sec = section(self.text, name)
            self.assertRegex(sec, r"callers \(\d+", name)
            self.assertRegex(sec, r"\n    - `crates/\S+:\d+` ", name)

    def test_caller_cap(self):
        # the cap is per counterpart: count the callers under each `- `crates/...` line
        sec = section(self.text, "setworn")
        counts, n = [], None
        for line in sec.splitlines():
            if line.startswith("- `crates/"):
                if n is not None:
                    counts.append(n)
                n = 0
            elif line.startswith("    - `crates/") and n is not None:
                n += 1
            elif line.startswith("### ") and n is not None:
                counts.append(n)
                n = None
        if n is not None:
            counts.append(n)
        self.assertTrue(counts)
        self.assertLessEqual(max(counts), em.CALLER_CAP)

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


def c_fn(name, *calls):
    return f"void\n{name}(void)\n{{\n" + "".join(f"    {c};\n" for c in calls) + "}\n\n"


class Callees(unittest.TestCase):
    """The callee, caller and candidate sections, on a tree whose index does not know u.c."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = self.tmp.name
        make_tree(self.root, LIB)
        r = Path(self.root)
        (r / "NetHack-5.0.0/include").mkdir()
        (r / "NetHack-5.0.0/include/z.h").write_text("#define FN_MACRO(x) ((x) + 1)\n#define PLAIN 3\n")
        (r / "NetHack-5.0.0/src/u.c").write_text(
            c_fn("bodyonly", "lonely()", "named_fn()", "FN_MACRO(1)", 'Sprintf(buf, "x")', "rn2(3)", "strcmp(a, b)",
                 "if (Underwater) lonely()")
            + c_fn("named_fn") + c_fn("many", *[f"f{i:02d}()" for i in range(45)])
            + "".join(c_fn(f"f{i:02d}") for i in range(45))
            + c_fn("target") + "".join(c_fn(f"user{i:02d}", "target()") for i in range(17)))
        with open(r / "crates/x/src/lib.rs", "a") as fh:
            fh.write("pub fn named_fn() {}\npub fn fn_macro() {}\npub enum Where {\n    Underwater,\n}\n"
                     "pub fn f01() {}\n")
        subprocess.run(["git", "add", "-A"], cwd=r, check=True)
        patch = mock.patch.dict(os.environ, {"NETHACK_SRC": str(r / "NetHack-5.0.0")})
        patch.start()
        self.addCleanup(patch.stop)

    def sec(self, name):
        return section(run("--root", self.root, "--functions", name), name)

    def test_callee_only_the_c_body_shows(self):
        sec = self.sec("bodyonly")
        self.assertIn("- `lonely` (t.c:2): `crates/x/src/lib.rs:9` fn `helper`", sec)  # not in the index's calls
        self.assertIn("- `named_fn` (u.c:", sec)

    def test_callee_by_name_and_macro(self):
        sec = self.sec("bodyonly")
        self.assertRegex(sec, r"- `named_fn` \(u\.c:\d+\): `crates/x/src/lib\.rs:\d+` fn `named_fn` \(by name\)")
        self.assertIn("- `FN_MACRO` (macro, include/z.h:1): none", sec)  # no Rust by that name, no mapping
        for left_out in ("Sprintf", "rn2", "strcmp", "PLAIN"):
            self.assertNotIn(f"`{left_out}`", sec.split("### C globals")[0])

    def test_c_callers_the_index_lacks(self):
        sec = self.sec("lonely").split("### C callees")[0]
        self.assertIn("- `cited` (t.c:11): ", sec)
        self.assertIn("- `unindexed` (t.c:17,18): ", sec)  # in no index
        self.assertIn("- `bodyonly` (u.c:", sec)
        self.assertNotIn("- `lonely` (", sec)

    def test_caps(self):
        many = self.sec("many")
        self.assertEqual(len(re.findall(r"^- `f\d\d` ", many, re.M)), em.CALLEE_CAP)
        self.assertIn("- ... 5 more callees", many)
        target = self.sec("target").split("### C callees")[0]
        self.assertEqual(len(re.findall(r"^- `user\d\d` ", target, re.M)), em.CALLER_CAP)
        self.assertIn("- ... 2 more callers", target)

    def test_candidate_for_an_unmapped_name(self):
        sec = self.sec("bodyonly")
        self.assertIn("`Underwater`", sec.split("- candidates")[0])
        self.assertIn("  - `FN_MACRO()`: `crates/x/src/lib.rs:16` fn `fn_macro` (by name)", sec)
        self.assertRegex(sec, r"places to look, not mappings\n(?:  - .*\n)*  - `Underwater`: `crates/x/src/lib\.rs:\d+` member `Underwater` \(by name\)")

    def test_places_are_ordered_same_name_first_sim_then_others_tests_last(self):
        r = Path(self.root)
        (r / "NetHack-5.0.0/src/u.c").write_text((r / "NetHack-5.0.0/src/u.c").read_text()
                                                 + c_fn("ordered_fn") + c_fn("orderer", "ordered_fn()"))
        for rel, text in (("crates/x/src/a.rs", "// C: u.c ordered_fn\nfn zz_other() {}\n"),
                          ("crates/nethacked-sim/src/b.rs", "// C: u.c ordered_fn\nfn sim_user() {}\n"),
                          ("crates/y/src/c.rs", "pub fn ordered_fn() {}\n"),
                          ("crates/x/tests/t.rs", "// C: u.c ordered_fn\nfn a_test() {}\n")):
            (r / rel).parent.mkdir(parents=True, exist_ok=True)
            (r / rel).write_text(text)
        subprocess.run(["git", "add", "-A"], cwd=r, check=True)
        line = next(l for l in self.sec("orderer").splitlines() if l.startswith("- `ordered_fn`"))
        order = re.findall(r"fn `(\w+)`", line)
        self.assertEqual(order, ["ordered_fn", "sim_user", "zz_other"])
        self.assertIn("(+1 more)", line)  # the test is the fourth


if __name__ == "__main__":
    unittest.main()

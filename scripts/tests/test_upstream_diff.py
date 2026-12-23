#!/usr/bin/env python3
# reads: crates/
"""Tests for scripts/plan/upstream_diff.py, scripts/oracle/patch_report.py and scripts/nhversion.py.

They plant one change at a time in a copy of the C tree's `src/` and `include/` (needs the tree at
$NETHACK_SRC or NetHack-5.0.0, as the other C tests do) and read the work list the diff prints.
"""
import contextlib
import io
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(ROOT / "scripts"))
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
sys.path.insert(0, str(ROOT / "scripts" / "oracle"))
import nhversion as nhv  # noqa: E402
import patch_report as pr  # noqa: E402
import upstream_diff as ud  # noqa: E402

C = nhv.tree(ROOT)
# the fix of 1787 is in upstream/patches/: the test takes it out of the old tree
FIX = ("char *otmpname = distant_name(otmp3, doname);\n\n                if (flags.verbose)\n"
       "                    pline_mon(mtmp, \"%s picks up %s.\",")


def copy_tree(dst, subs=("src", "include")):
    for sub in subs:
        shutil.copytree(C / sub, Path(dst) / sub, symlinks=False)
    if "dat" not in subs:
        (Path(dst) / "dat").mkdir()  # c_tables.py reads the text files of dat/
        for name in ("epitaph.txt", "engrave.txt", "rumors.tru", "rumors.fal"):
            shutil.copy(C / "dat" / name, Path(dst) / "dat" / name)
    (Path(dst) / "util").mkdir(exist_ok=True)  # c_tables.py reads the default epitaph of util/makedefs.c
    shutil.copy(C / "util" / "makedefs.c", Path(dst) / "util" / "makedefs.c")
    for p in Path(dst).rglob("*"):
        p.chmod(p.stat().st_mode | 0o200)
    return Path(dst)


def edit(tree, rel, old, new, count=1):
    p = Path(tree) / rel
    t = p.read_text()
    assert t.count(old) == count, (rel, old, t.count(old))
    p.write_text(t.replace(old, new))


def run(old, new, *extra):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        ud.main([str(old), str(new), *extra])
    return out.getvalue()


@unittest.skipUnless((C / "include" / "hack.h").is_file(), "no C tree (set NETHACK_SRC)")
class UpstreamDiff(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.base = copy_tree(Path(cls.tmp.name) / "base")

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def planted(self, name):
        dst = Path(self.tmp.name) / name
        if dst.exists():
            shutil.rmtree(dst)
        return copy_tree(dst)

    def test_the_fix_of_1787_in_mpickstuff(self):
        old = self.planted("unfixed")
        edit(old, "src/mon.c", FIX, FIX.replace("distant_name(otmp3, doname)", "distant_name(otmp, doname)"))
        text = run(old, self.base)
        self.assertIn("`mpickstuff` changed", text)
        self.assertIn("distant_name(otmp3, doname)", text)          # the changed line
        self.assertIn("crates/nethacked-sim/src/mgear/pickup.rs", text)  # the Rust file that cites it
        self.assertIn("mpickup_tests", text)                          # its test
        self.assertIn("items-pickup", text)                           # a trace that calls it
        self.assertRegex(text, r"changed lines \d+ reached")          # coverage.tsv: the line is reached
        self.assertIn("monsters-combat.md", text)                     # a parity row whose evidence names the file
        self.assertRegex(text, r"### m5a-monsters · Task \w+")        # grouped by the card
        self.assertNotIn("meatmetal", text)                           # nothing else changed
        self.assertIn("None: the message tables", text)
        self.assertIn("None: `c_tables.py` gives the same tables", text)

    def test_equal_trees_have_nothing_to_do(self):
        text = run(self.base, self.base)
        self.assertIn("Nothing to do", text)
        self.assertNotIn("## Work list", text)

    def test_a_function_that_moves_inside_its_file_is_no_change(self):
        new = self.planted("move")
        p = new / "src" / "mon.c"
        lines = p.read_text().split("\n")
        funcs = ud.functions_of("\n".join(lines))
        i = next(i for i, f in enumerate(funcs) if f["name"] == "mpickstuff")

        def top(fn):                            # up to the blank line above its comment and return type
            n = fn["line"] - 1
            while lines[n - 1] != "":
                n -= 1
            return n

        start, end, before = top(funcs[i]), funcs[i]["end"], top(funcs[i - 1])
        block = lines[start:end] + [""]
        rest = lines[:start] + lines[end + 1:]  # the blank line after the function goes with it
        p.write_text("\n".join(rest[:before] + block + rest[before:]))
        self.assertNotEqual(p.read_text(), (self.base / "src" / "mon.c").read_text())
        text = run(self.base, new)
        self.assertNotIn("mpickstuff", text)
        self.assertIn("Nothing to do", text)

    def test_a_changed_message_text(self):
        new = self.planted("text")
        edit(new, "src/mon.c", '"%s picks up %s."', '"%s grabs %s."')
        text = run(self.base, new)
        self.assertIn("## Changed texts", text)
        self.assertIn("'%s picks up %s.'", text)
        self.assertIn("'%s grabs %s.'", text)

    def test_a_changed_macro_names_its_users(self):
        new = self.planted("macro")
        edit(new, "include/obj.h", "#define is_mines_prize(o) ((o)->o_id == svc.context.achieveo.mines_prize_oid)",
             "#define is_mines_prize(o) ((o)->o_id == svc.context.achieveo.mines_prize_oid && 1)")
        text = run(self.base, new)
        self.assertRegex(text, r"`is_mines_prize` value changed.*`mpickstuff`")

    def test_changed_data_is_compared_table_by_table(self):
        new = self.planted("data")
        edit(new, "include/monsters.h", "LVL(0, 6, 8, 0, 0), (G_GENO | 5),\n        A(ATTK(AT_BITE, AD_PHYS, 1, 2),",
             "LVL(0, 7, 8, 0, 0), (G_GENO | 5),\n        A(ATTK(AT_BITE, AD_PHYS, 1, 2),")
        text = run(self.base, new)
        self.assertIn("monsters.toml", text)
        self.assertRegex(text, r"NEWT: speed: 6 -> 7")

    def test_a_renamed_function_is_one_removed_and_one_added(self):
        new = self.planted("rename")
        edit(new, "src/mon.c", "\nmpickstuff(struct monst *mtmp)\n", "\nmpickstuff2(struct monst *mtmp)\n")
        text = run(self.base, new, "--no-data")
        self.assertIn("`mpickstuff` removed", text)
        self.assertIn("`mpickstuff2` added", text)
        self.assertIn("Skipped (`--no-data`)", text)

    def test_the_repository_is_not_edited(self):
        new = self.planted("clean")
        edit(new, "src/mon.c", '"%s picks up %s."', '"%s grabs %s."')
        before = subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True).stdout
        run(self.base, new)
        after = subprocess.run(["git", "status", "--porcelain"], cwd=ROOT, capture_output=True, text=True).stdout
        self.assertEqual(before, after)


@unittest.skipUnless((C / "include" / "hack.h").is_file() and shutil.which("patch"), "no C tree or no patch")
class PatchReport(unittest.TestCase):
    PATCH = ROOT / "scripts" / "oracle" / "rnglog.patch"

    def test_the_kits_patch_applies_to_the_tree_it_was_made_for(self):
        with tempfile.TemporaryDirectory() as d:
            copy_tree(d, ("src", "include", "sys", "dat"))
            self.assertEqual(pr.report(d, self.PATCH), [])

    def test_a_hunk_that_does_not_apply_is_named_with_its_function(self):
        import json
        with tempfile.TemporaryDirectory() as d:
            copy_tree(d, ("src", "include", "sys", "dat"))
            edit(d, "src/mon.c", "\nmpickstuff(struct monst *mtmp)\n", "\nmpickstuff(struct monst *mtmp, int flags)\n")
            index = json.loads((nhv.data_dir(ROOT) / "logic-index.json").read_text())
            bad = pr.report(d, self.PATCH, index)
        self.assertEqual(len(bad), 1, bad)
        self.assertIn("src/mon.c", bad[0])
        self.assertIn("mpickstuff", bad[0])
        self.assertIn("does not apply", bad[0])


class Version(unittest.TestCase):
    def test_the_default_tree_and_data_folder(self):
        with tempfile.TemporaryDirectory() as d:
            (Path(d) / "include").mkdir()
            self.assertIsNone(nhv.version(d))
            self.assertEqual(nhv.data_name(d), nhv.DEFAULT_DATA)       # no tree: the default folder
            (Path(d) / "include" / "patchlevel.h").write_text(
                "#define VERSION_MAJOR 5\n#define VERSION_MINOR 1\n#define PATCHLEVEL 2\n")
            self.assertEqual(nhv.version(d), (5, 1, 2))
            self.assertEqual(nhv.data_name(d), "nethack-5.1")
            self.assertEqual(nhv.tag(d), "NetHack-5.1.2_Released")

    def test_netrust_env_wins_over_the_default(self):
        old = os.environ.get("NETHACK_SRC")
        os.environ["NETHACK_SRC"] = "/somewhere/else"
        try:
            self.assertEqual(nhv.tree(ROOT), Path("/somewhere/else"))
        finally:
            if old is None:
                del os.environ["NETHACK_SRC"]
            else:
                os.environ["NETHACK_SRC"] = old

    @unittest.skipUnless((C / "include" / "patchlevel.h").is_file(), "no C tree")
    def test_the_data_folder_of_the_tree_exists(self):
        self.assertTrue(nhv.data_dir(ROOT).is_dir())


if __name__ == "__main__":
    unittest.main()

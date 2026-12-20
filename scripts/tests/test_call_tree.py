#!/usr/bin/env python3
"""scripts/plan/call_tree.py on a small C graph and a small crate (no clang, no cargo)."""
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "plan"))
import call_tree as ct  # noqa: E402

C_SRC = textwrap.dedent("""\
    int
    attack(int x)
    {
        hit(x);
        if (u.uundetected) {
            hide(x);
        }
        if (x)
            sting(x);
        return grab(x);
    }
    void hit(int x) { pline("hit"); }
    void hide(int x) { }
    void sting(int x) { pline("ow"); }
    int grab(int x) { return deep(x); }
    int deep(int x) { return rn2(x); }
    """)


def fn(name, line, end, calls, rng=0, msg=0, sites=None, file="a.c", static=False):
    return {"name": name, "file": file, "line": line, "end": end, "static": static, "ret": "int",
            "rng": rng, "msg": msg, "prompts": [], "calls": calls, "refs": [], "indirect": [],
            "sites": sites or {}}


GRAPH = {"functions": [
    fn("attack", 2, 11, ["grab", "hide", "hit", "sting"],
       sites={"hit": [4], "hide": [6], "sting": [9], "grab": [10]}),
    fn("hit", 12, 12, [], msg=1),
    fn("hide", 13, 13, []),
    fn("sting", 14, 14, [], msg=1),
    fn("grab", 15, 15, ["deep"], sites={"deep": [15]}),
    fn("deep", 16, 16, [], rng=1, file="b.c"),
], "tables": []}

RUST = textwrap.dedent("""\
    /// C `attack(x)` (a.c): the attack.
    // not modelled: u.uundetected, hiding (M7)
    pub fn attack() {
        helper();
    }

    fn helper() {
        hit();
    }

    // C: a.c hit
    pub fn hit() {}

    pub fn sting() {}

    #[cfg(test)]
    mod tests {
        // C: a.c grab
        fn grab_test() {}
    }
    """)


def rust_fns():
    """What tools/rust-calls prints for RUST."""
    return [
        {"file": "x/src/lib.rs", "name": "attack", "owner": None, "start": 3, "sig": 3, "end": 5, "test": False,
         "calls": ["helper"]},
        {"file": "x/src/lib.rs", "name": "helper", "owner": None, "start": 7, "sig": 7, "end": 9, "test": False,
         "calls": ["hit"]},
        {"file": "x/src/lib.rs", "name": "hit", "owner": None, "start": 12, "sig": 12, "end": 12, "test": False,
         "calls": []},
        {"file": "x/src/lib.rs", "name": "sting", "owner": None, "start": 14, "sig": 14, "end": 14, "test": False,
         "calls": []},
        {"file": "x/src/lib.rs", "name": "grab_test", "owner": None, "start": 19, "sig": 19, "end": 19,
         "test": True, "calls": []},
    ]


class CallTreeTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        d = Path(self.tmp.name)
        (d / "src").mkdir()
        (d / "src" / "a.c").write_text(C_SRC)
        (d / "crates" / "x" / "src").mkdir(parents=True)
        (d / "crates" / "x" / "src" / "lib.rs").write_text(RUST)
        self.c = ct.C(GRAPH, d)
        self.r = ct.Rust(rust_fns(), d / "crates", self.c)
        plan = d / "plan.md"
        plan.write_text("### Task A1: the attack (Opus)\n\n**Ports:** a.c `attack`\n\nIt calls `grab`.\n")
        ms = {"files": {"a.c": "done", "b.c": "M7"}, "functions": {}}
        self.t = ct.Tree(self.c, self.r, ms, plan)

    def tearDown(self):
        self.tmp.cleanup()

    def test_tags(self):
        self.assertTrue(self.r.ports[("a.c", "attack")])   # C `attack(x)` (a.c)
        self.assertTrue(self.r.ports[("a.c", "hit")])      # // C: a.c hit
        self.assertTrue(self.r.ports[("a.c", "sting")])    # the same name
        self.assertFalse(self.r.ports.get(("a.c", "grab")))  # only a test cites it
        self.assertTrue(self.r.tests[("a.c", "grab")])

    def test_missing_calls(self):
        miss = {g[1]: (excused, obs) for g, _, excused, obs in self.t.missing_calls(("a.c", "attack"))}
        self.assertNotIn("hit", miss)        # made through the untagged helper
        self.assertEqual(miss["sting"], (False, True))  # ported, never called, prints
        self.assertNotIn("hide", miss)       # unported: the closure lists it, not the missing calls

    def test_guard_excuses(self):
        self.assertIn("u.uundetected", self.c.guards(("a.c", "attack"), 6))
        self.assertEqual(self.c.guards(("a.c", "attack"), 4), set())

    def test_closure_and_owners(self):
        roots = {("a.c", "attack")}
        clo = self.t.closure(roots)
        self.assertIn(("a.c", "grab"), clo)
        self.assertIn(("a.c", "hide"), clo)
        self.assertEqual(self.t.owner(("a.c", "grab")), "M5b card A1")  # the plan names it
        self.assertEqual(self.t.owner(("a.c", "hide")), "M7")           # its marker
        self.assertEqual(self.t.owner(("b.c", "deep")), "M7")           # its file
        self.assertEqual(clo[("b.c", "deep")][0], 2)

    def test_closure_stops_at_later_milestones(self):
        self.t.fn_owners = {"a.c grab": "M8"}
        clo = self.t.closure({("a.c", "attack")})
        self.assertIn(("a.c", "grab"), clo)
        self.assertNotIn(("b.c", "deep"), clo)

    def test_tag_beside_marker(self):
        lines = ["// not modelled: the trap (M6)", "// C: a.c hit", "// more of the marker"]
        blocks = ct.comment_blocks(lines, 1, 3)
        self.assertEqual([t for _, t in blocks], ["not modelled: the trap (M6)", "C: a.c hit", "more of the marker"])

    def test_live_owners(self):
        ct._STATUS.clear()
        ct._STATUS.update({"F9": "open; M6 (the regions)", "F8": "fixed (Q2, 9834da71)", "F7": "open; M5b card A1"})
        try:
            self.assertTrue(self.t.live("M7"))
            self.assertTrue(self.t.live("interface"))
            self.assertTrue(self.t.live("F9"))
            self.assertFalse(self.t.live("F8"))           # fixed: owns nothing
            self.assertFalse(self.t.live("F7"))           # still on a card of the plan
            self.assertFalse(self.t.live("V1"))           # a closed card
            self.assertFalse(self.t.live("M5b card A1"))  # the plan's own card
            self.assertFalse(self.t.live(None))
        finally:
            ct._STATUS.clear()

    def test_closed_owner_does_not_excuse(self):
        d = Path(self.tmp.name)
        for owner, excused in (("V1", False), ("M7", True)):
            (d / "crates" / "x" / "src" / "lib.rs").write_text(
                RUST.replace("// not modelled: u.uundetected, hiding (M7)",
                             f"// not modelled: sting, the sting ({owner})"))
            r = ct.Rust(rust_fns(), d / "crates", self.c)
            t = ct.Tree(self.c, r, {"files": {"a.c": "done", "b.c": "M7"}, "functions": {}}, d / "plan.md")
            miss = {g[1]: e for g, _, e, _ in t.missing_calls(("a.c", "attack"))}
            self.assertEqual(miss["sting"], excused, owner)

    def test_error_paths_and_drawing_text(self):
        g = {"functions": [
            fn("an", 1, 1, ["panic"]),
            fn("panic", 2, 2, [], rng=1),
            fn("currency", 3, 3, [], rng=1),
            fn("talk", 4, 4, ["an", "currency"]),
        ], "tables": []}
        for f in g["functions"]:
            if f["name"] in ("an", "currency"):
                f["ret"] = "const char *"
        c = ct.C(g, Path(self.tmp.name))
        self.assertFalse(c.observable(("a.c", "an")))  # only through panic
        self.assertFalse(c.draws(("a.c", "an")))
        callees = {k[1] for k, _ in c.edges(c.by_key[("a.c", "talk")])}
        self.assertEqual(callees, {"currency"})       # a text builder that draws stays; one that does not goes

    def test_unowned(self):
        self.t.ms["b.c"] = "done"
        self.assertIsNone(self.t.owner(("b.c", "deep")))


if __name__ == "__main__":
    unittest.main()

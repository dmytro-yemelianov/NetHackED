#!/usr/bin/env python3
"""scripts/plan/call_tree.py on a small C graph and a small crate (no clang, no cargo)."""
import sys
import tempfile
import textwrap
import tomllib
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
    // not modelled: u.uundetected, hiding (M8)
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
        ms = {"files": {"a.c": "done", "b.c": "M8"}, "functions": {}}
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

    def test_the_first_port_in_the_files_names_the_owner(self):
        k, g = ("a.c", "attack"), ("a.c", "hide")
        for ports in ((8, 1), (1, 8), (33, 8), (8, 33)):  # sets of these ints iterate in different orders
            self.t.r.ports[k] = set(ports)
            self.t.r.marker_texts.clear()
            for i in ports:
                self.t.r.marker_texts[i] = [("not modelled: u.uundetected", f"M{i}")]
            self.assertEqual(self.t.guard_marker(k, g), f"M{min(ports)}")

    def test_closure_and_owners(self):
        roots = {("a.c", "attack")}
        clo = self.t.closure(roots)
        self.assertIn(("a.c", "grab"), clo)
        self.assertIn(("a.c", "hide"), clo)
        self.assertEqual(self.t.owner(("a.c", "grab")), "M5b card A1")  # the plan names it
        self.assertEqual(self.t.owner(("a.c", "hide")), "M8")           # its marker
        self.assertEqual(self.t.owner(("b.c", "deep")), "M8")           # its file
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
            self.assertTrue(self.t.live("M8"))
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
        for owner, excused in (("V1", False), ("M8", True)):
            (d / "crates" / "x" / "src" / "lib.rs").write_text(
                RUST.replace("// not modelled: u.uundetected, hiding (M8)",
                             f"// not modelled: sting, the sting ({owner})"))
            r = ct.Rust(rust_fns(), d / "crates", self.c)
            t = ct.Tree(self.c, r, {"files": {"a.c": "done", "b.c": "M8"}, "functions": {}}, d / "plan.md")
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

    def test_open_calls(self):
        self.t.card_ports = {"A1": {"attack"}}
        got = [(card, k[1], g[1]) for card, k, g, how in self.t.open_calls()]
        self.assertEqual(got, [("A1", "attack", "sting")])  # observable, ported, never called, no owner
        self.r.marked_by[next(iter(self.r.ports[("a.c", "attack")]))]["sting"].add("M8")
        self.assertEqual(self.t.open_calls(), [])           # a live owner excuses it

    def test_open_calls_read_the_cards_the_board_marks_done(self):
        self.t.card_ports = {"A1": {"attack"}}
        self.assertEqual(self.t.open_calls(done=set()), [])  # A1 not done: its calls are its work
        self.assertEqual(len(self.t.open_calls(done={"A1"})), 1)
        board = Path(self.tmp.name) / "status.md"
        board.write_text("# Status\n\n**M5b — x** (v0): y\n\n| Task | Lane | Model | State | Commit | Note |\n"
                         "|---|---|---|---|---|---|\n| X0 → X1 | sim | Sonnet | done | a | b |\n"
                         "| A1 | sim | Opus | in flight | | done soon |\n| Q1 | fix | Opus | Done | c | |\n")
        self.assertEqual(ct.board_done("M5b", board), {"X0", "X1", "Q1"})
        self.assertIsNone(ct.board_done("M5c", board))      # a board of another plan: every card counts

    def test_part_of_makes_the_call(self):
        names = lambda: {g[1] for g, *_ in self.t.missing_calls(("a.c", "attack"))}
        self.assertIn("sting", names())  # ported, never reached
        self.r.parts[("a.c", "sting")] = {next(i for i, f in enumerate(self.r.fns) if f["name"] == "helper")}
        self.assertNotIn("sting", {g[1] for g, *_ in self.t.missing_calls(("a.c", "attack"))})

    def test_unowned(self):
        self.t.ms["b.c"] = "done"
        self.assertIsNone(self.t.owner(("b.c", "deep")))


SIG_C = textwrap.dedent("""\
    void
    walk(int some_flag, int other_flag)
    {
        first(some_flag);
        if (rare_cond(other_flag))
            second(other_flag);
        third();
    }
    """)


class K4Test(unittest.TestCase):
    """GR12-8, -19, -9, -10 and the tags that name several functions."""

    def c(self, src, funcs, tmp):
        (Path(tmp) / "src").mkdir()
        (Path(tmp) / "src" / "a.c").write_text(src)
        return ct.C({"functions": funcs, "tables": []}, tmp)

    def test_signature_is_no_guard(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = self.c(SIG_C, [fn("walk", 2, 8, [])], tmp)
            self.assertEqual(c.guards(("a.c", "walk"), 4), set())  # `some_flag`, `other_flag` guard nothing

    def test_braceless_if_guards_the_line_below(self):
        with tempfile.TemporaryDirectory() as tmp:
            c = self.c(SIG_C, [fn("walk", 2, 8, [])], tmp)
            self.assertIn("rare_cond", c.guards(("a.c", "walk"), 6))
            self.assertEqual(c.guards(("a.c", "walk"), 7), set())  # the line after the guarded statement

    def test_doc_comment_and_marker_are_two_blocks(self):
        lines = ["/// Does the thing.", "// not modelled: x (M8)", "fn f() {}"]
        self.assertEqual(ct.comment_blocks(lines, 1, 3),
                         [(1, "Does the thing."), (2, "not modelled: x (M8)")])

    def rust(self, text, fns, graph):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = Path(d.name)
        (root / "src").mkdir()
        (root / "src" / "a.c").write_text("\n" * 40)
        (root / "crates" / "x" / "src").mkdir(parents=True)
        (root / "crates" / "x" / "src" / "lib.rs").write_text(text)
        c = ct.C({"functions": graph, "tables": []}, root)
        return ct.Rust(fns, root / "crates", c)

    def test_tag_naming_two_functions(self):
        text = "// C: a.c hit, sting\nfn side() {}\n"
        f = [{"file": "x/src/lib.rs", "name": "side", "owner": None, "start": 2, "sig": 2, "end": 2,
              "test": False, "calls": []}]
        r = self.rust(text, f, [fn("hit", 1, 1, []), fn("sting", 2, 2, [])])
        self.assertTrue(r.ports[("a.c", "hit")])
        self.assertTrue(r.ports[("a.c", "sting")])

    def test_test_status_is_the_items_own(self):
        text = ("#[cfg(test)]\nuse std::fmt;\n\n// C: a.c hit\nfn real_port() { helper_t(); }\n\n"
                "fn helper_t() {}\n")
        def item(name, start, test):
            return {"file": "x/src/lib.rs", "name": name, "owner": None, "start": start, "sig": start,
                    "end": start, "test": test, "calls": []}
        f = [item("real_port", 5, False), item("helper_t", 7, True), item("render", 9, False)]
        r = self.rust(text, f, [fn("hit", 1, 1, [])])
        self.assertTrue(r.ports[("a.c", "hit")])        # a `#[cfg(test)] use` marks nothing after it
        self.assertNotIn("helper_t", r.by_name)         # a test fn is no hop of reaches()
        self.assertIn("render", r.by_name)

    def test_part_of_tag_reaches_but_ports_nothing(self):
        text = "// C: part of `hit` (a.c)\nfn view() {}\n\nfn root() { view(); }\n"
        def item(name, start, calls):
            return {"file": "x/src/lib.rs", "name": name, "owner": None, "start": start, "sig": start,
                    "end": start, "test": False, "calls": calls}
        r = self.rust(text, [item("view", 2, []), item("root", 4, ["view"])], [fn("hit", 1, 1, [])])
        self.assertFalse(r.ports.get(("a.c", "hit")))              # no port
        self.assertEqual(len(r.parts[("a.c", "hit")]), 1)          # a share of one
        root = {i for i, f in enumerate(r.fns) if f["name"] == "root"}
        self.assertTrue(r.reaches(root, r.parts[("a.c", "hit")]))

    def test_the_tables_for_lua_name_their_functions(self):
        text = ('const DES: HostFns = &[\n    ("map", lspo_map),\n    ("room", World::lspo_room),\n];\n'
                'const OTHER: Names = &[("door", lspo_door)];\n// C: a.c hit\nfn lspo_map() {}\n')
        f = [{"file": "x/src/lib.rs", "name": "lspo_map", "owner": None, "start": 7, "sig": 7, "end": 7,
              "test": False, "calls": []}]
        r = self.rust(text, f, [fn("hit", 1, 1, [])])
        self.assertEqual(r.host_fns, {"lspo_map", "lspo_room"})

    def test_src_file_name_decides_nothing(self):
        text = "// C: a.c hit\nfn real_port() {}\n"
        f = [{"file": "x/src/mon_tests.rs", "name": "real_port", "owner": None, "start": 2, "sig": 2, "end": 2,
              "test": False, "calls": []}]
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = Path(d.name)
        (root / "src").mkdir()
        (root / "src" / "a.c").write_text("\n" * 5)
        (root / "crates" / "x" / "src").mkdir(parents=True)
        (root / "crates" / "x" / "src" / "mon_tests.rs").write_text(text)
        c = ct.C({"functions": [fn("hit", 1, 1, [])], "tables": []}, root)
        r = ct.Rust(f, root / "crates", c)
        self.assertTrue(r.ports[("a.c", "hit")])

    def test_message_crate_ports_text_and_shares_logic(self):
        """A fn of nethacked-i18n ports a C text builder; its tag of any other function is a share."""
        text = "// C: a.c name_of\nfn y_name() {}\n\n// C: a.c dismount\nfn dismount_line() {}\n"
        def item(name, start):
            return {"file": "nethacked-i18n/src/lib.rs", "name": name, "owner": None, "start": start,
                    "sig": start, "end": start, "test": False, "calls": []}
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        root = Path(d.name)
        (root / "src").mkdir()
        (root / "src" / "a.c").write_text("\n" * 5)
        (root / "crates" / "nethacked-i18n" / "src").mkdir(parents=True)
        (root / "crates" / "nethacked-i18n" / "src" / "lib.rs").write_text(text)
        name_of = dict(fn("name_of", 1, 1, []), ret="char *")
        c = ct.C({"functions": [name_of, fn("dismount", 2, 2, [])], "tables": []}, root)
        r = ct.Rust([item("y_name", 2), item("dismount_line", 5)], root / "crates", c)
        self.assertTrue(r.ports[("a.c", "name_of")])             # a text builder: its port
        self.assertFalse(r.ports.get(("a.c", "dismount")))       # the steed's logic is not ported by its line
        self.assertEqual(len(r.parts[("a.c", "dismount")]), 1)   # a share of it
        self.assertIn("y_name", r.by_name)                       # the message crate's fns are hops


class PlanMilestone(unittest.TestCase):
    def test_label_from_the_plan_file(self):
        self.assertEqual(ct.milestone_of(Path("docs/superpowers/plans/2026-12-20-m5c-shops.md")), "M5c")
        self.assertEqual(ct.milestone_of(Path("2026-12-21-m6-dungeon.md")), "M6")
        self.assertEqual(ct.milestone_of(None), "M5b")

    def test_the_plans_own_milestone_excuses_nothing(self):
        self.assertEqual(ct.later_owners("M5b"), ("M7b", "M7c", "M7", "M8", "interface"))
        self.assertEqual(ct.later_owners("M7a"), ("M7b", "M7c", "M7", "M8", "interface"))
        self.assertEqual(ct.later_owners("M8"), ("interface",))

    def test_no_function_is_left_to_a_shipped_m6a(self):
        ms = tomllib.loads(ct.MILESTONES.read_text())
        for name in ("dig", "fountain", "lock", "mklev", "region", "sit", "teleport", "trap"):
            self.assertEqual(ms["files"][f"{name}.c"], "done", name)
        self.assertNotIn("M6a", [*ms["files"].values(), *ms["functions"].values()])
        self.assertNotIn("M6a", ct.MILESTONES_AHEAD)

    def test_a_bare_m7_excuses_no_function_of_a_card(self):
        t = ct.Tree.__new__(ct.Tree)
        t.plan_label, t.later = "M7a", ct.later_owners("M7a")
        t.card_ports, t.named, t.ported_by = {"T1": {"dotrap"}}, {}, {"dotrap": "T1"}
        self.assertFalse(t.excuses("M7", ("trap.c", "dotrap")))
        self.assertTrue(t.excuses("M7", ("sp_lev.c", "fill_special_room")))
        self.assertTrue(t.excuses("M8", ("trap.c", "dotrap")))
        self.assertFalse(t.excuses("M7a", ("sp_lev.c", "fill_special_room")))

    def test_a_card_of_another_plan_owns_nothing(self):
        t = ct.Tree.__new__(ct.Tree)
        t.plan_label, t.later = "M5c", ct.later_owners("M5c")
        t.card_ports, t.named = {"H0": {"inhishop"}, "A1": set()}, {}
        self.assertEqual(t.norm_owner("M5c card H0"), "M5c card H0")
        self.assertEqual(t.norm_owner("M5b card H0"), "M5b card H0")  # M5b's H0, not this plan's
        self.assertEqual(t.norm_owner("A1"), "A1")                    # a bare id: an older plan's card
        self.assertFalse(t.live("M5b card H0"))
        self.assertTrue(t.live("M7"))
        self.assertFalse(t.live("M6"))
        self.assertEqual(ct.marker_owner("not modelled: x (M5b card H0)"), "M5b card H0")



class StubsAndSeams(unittest.TestCase):
    """A stub is no port; the plan's lanes need a stub where a card calls one that has not landed."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        d = Path(self.tmp.name)
        (d / "src").mkdir()
        (d / "src" / "a.c").write_text(C_SRC)
        (d / "crates" / "x" / "src" / "oracle").mkdir(parents=True)
        (d / "crates" / "x" / "src" / "lib.rs").write_text(
            "// C: a.c grab\npub fn grab(&self) {\n    self.entered_stub(\"grab\");\n}\n")
        (d / "crates" / "nethacked-sim" / "src" / "oracle").mkdir(parents=True)
        (d / "crates" / "nethacked-sim" / "src" / "oracle" / "rooms.rs").write_text("// C: a.c sting\nfn sting() {}\n")
        fns = [
            {"file": "x/src/lib.rs", "name": "grab", "owner": None, "start": 2, "sig": 2, "end": 4, "test": False,
             "calls": ["entered_stub"]},
            {"file": "nethacked-sim/src/oracle/rooms.rs", "name": "sting", "owner": None, "start": 2, "sig": 2,
             "end": 2, "test": False, "calls": []},
        ]
        self.c = ct.C(GRAPH, d)
        self.r = ct.Rust(fns, d / "crates", self.c)
        self.plan = d / "plan.md"
        self.plan.write_text(
            "## Wave 0\n\n### Task H0: helpers (Opus, lane `sim`)\n\n**Ports** `hit`\n\n"
            "## Wave 1\n\n### Task A1: the attack (Opus, lane `fight`)\n\n**Ports** `attack`\n\n"
            "### Task G1: the grab (Opus, lane `grab`)\n\n**Ports** `grab`, `hide`\n\n"
            "## Wave 2\n\n### Task S1: the sting (Opus, lane `fight`)\n\n**Ports** `sting`\n\n"
            "### Task F1: fixtures (Sonnet, main checkout)\n")
        self.t = ct.Tree(self.c, self.r, {"files": {"a.c": "M5c", "b.c": "M8"}, "functions": {}}, self.plan, "M5c")

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_stub_is_no_port(self):
        self.assertEqual(self.t.status(("a.c", "grab")), "unported")
        self.assertTrue(self.r.stubs[("a.c", "grab")])

    def test_the_trace_loader_ports_nothing(self):
        self.assertEqual(self.t.status(("a.c", "sting")), "unported")

    def test_wave_and_lane_from_the_card_heads(self):
        meta = ct.card_meta(self.plan)
        self.assertEqual(meta["H0"][:2], (0, "sim"))
        self.assertEqual(meta["G1"][:2], (1, "grab"))
        self.assertEqual(meta["S1"][:2], (2, "fight"))
        self.assertEqual(meta["F1"][:2], (2, None))

    def test_a_call_needs_a_stub_until_its_card_lands(self):
        calls, stubs, done = ct.seams(self.t, ct.card_meta(self.plan))
        how = {(g[1], y): h for g, y, h in calls["A1"]}
        self.assertEqual(how[("hit", "H0")], "landed")    # wave 0: merged before A1 starts
        self.assertEqual(how[("hide", "G1")], "stub")     # the same wave, another lane
        self.assertEqual(how[("grab", "G1")], "engine")   # a function (here G1's stub) of C's name stands
        self.assertEqual(how[("sting", "S1")], "stub")    # a later wave, A1's own lane
        self.assertEqual(stubs[("a.c", "hide")], ("G1", {"A1"}))
        self.assertNotIn(("a.c", "hit"), stubs)

    def test_a_ports_line_beats_an_older_marker(self):
        self.r.markers[("a.c", "hide")] = [(1, "M6", "x/src/lib.rs:1")]
        self.assertEqual(self.t.owner(("a.c", "hide")), "M5c card G1")

    def test_a_call_into_a_later_milestone_that_draws(self):
        self.assertEqual(ct.later_draws(self.t)["G1"], [(("a.c", "grab"), ("b.c", "deep"), "M8")])

    def test_the_calls_lines_and_the_stub_table_are_checked(self):
        self.plan.write_text(self.plan.read_text().replace(
            "**Ports** `attack`\n", "**Ports** `attack`\n\n**Calls into other lanes:** `hide` (G1); `bite` (G1).\n")
            + "\n| Stub | Card | Body until then |\n|---|---|---|\n| `sting` | S1 | nothing |\n")
        t = ct.Tree(self.c, self.r, {"files": {"a.c": "M5c", "b.c": "M8"}, "functions": {}}, self.plan, "M5c")
        bad = ct.check_seams(t, ct.card_meta(self.plan), self.plan)
        self.assertIn("card A1: calls `sting` of another lane, and its Calls line does not name it", bad)
        self.assertIn("card A1: its Calls line names `bite`, which its ports do not call", bad)
        self.assertTrue(any(b.startswith("stub `hide` (G1, called by A1)") for b in bad))
        self.assertFalse(any("`sting`" in b and b.startswith("stub") for b in bad))
        self.assertIn("card A1: calls `grab` of another lane, and its Calls line does not name it", bad)  # (engine)
        self.assertFalse(any("`hit`" in b for b in bad))  # H0's landed: named only as a card

    def done_caller(self, body, marker="", caller=False, check=False, table="", stub=True):
        d = Path(self.tmp.name)
        extra = "// C: a.c hide\npub fn upper() {\n    attack();\n    grab();\n}\n" if caller else ""
        (d / "crates" / "x" / "src" / "done.rs").write_text(
            f"{marker}// C: a.c attack\npub fn attack() {{\n{body}\n}}\n{extra}")
        fns = [{"file": "x/src/lib.rs", "name": "grab", "owner": None, "start": 2, "sig": 2, "end": 4, "test": False,
                "calls": ["entered_stub"] if stub else []},
               {"file": "x/src/done.rs", "name": "attack", "owner": None, "start": 2, "sig": 2, "end": 4,
                "test": False, "calls": ["grab"] if body else []}]
        if caller:
            fns.append({"file": "x/src/done.rs", "name": "upper", "owner": None, "start": 6, "sig": 6, "end": 9,
                        "test": False, "calls": ["attack", "grab"]})
        if not stub:
            (d / "crates" / "x" / "src" / "lib.rs").write_text("// C: a.c grab\npub fn grab(&self) {\n    1;\n}\n")
        r = self.done_rust = ct.Rust(fns, d / "crates", self.c)
        plan = d / "done.md"
        plan.write_text("## Wave 1\n\n### Task G1: the grab (Opus, lane `grab`)\n\n**Ports** `grab`\n" + table)
        t = ct.Tree(self.c, r, {"files": {"a.c": "M5c", "b.c": "M8"}, "functions": {}}, plan, "M5c")
        if check:
            return [b for b in ct.check_seams(t, ct.card_meta(plan), plan) if b.startswith("done port")]
        if table:
            return [b for b in ct.check_seams(t, ct.card_meta(plan), plan) if "done port" in b]
        return ct.seams(t, ct.card_meta(plan))[2]

    def test_the_plans_table_gives_the_call_to_the_callees_card_until_it_lands(self):
        table = "\n| Callee (card) | Callers (C line of the call) |\n|---|---|\n| `grab` (G1) | `attack` (a.c:3) |\n"
        self.assertEqual(self.done_caller("", table=table), [])
        left = self.done_caller("", table=table, stub=False)  # `grab` is ported now
        self.assertEqual(len(left), 1, left)
        self.assertIn("`attack` still does not call it", left[0])
        self.assertEqual(self.done_caller("    grab();", table=table, stub=False), [])

    def test_a_done_port_owes_its_call_to_a_wave_0_card_too_and_no_stub(self):
        self.done_caller("")  # writes done.md and done.rs
        plan = Path(self.tmp.name) / "done.md"
        plan.write_text(plan.read_text().replace("## Wave 1", "## Wave 0"))
        t = ct.Tree(self.c, self.done_rust, {"files": {"a.c": "M5c", "b.c": "M8"}, "functions": {}}, plan, "M5c")
        _, stubs, done = ct.seams(t, ct.card_meta(plan))
        self.assertIn(("a.c", "grab"), done)
        self.assertNotIn(("a.c", "grab"), stubs)
        self.assertIn("| `grab` (G1) | `attack`", ct.render_seams(t, ct.card_meta(plan)))

    def test_a_body_that_reads_one_field_of_a_table_calls_only_that_fields_functions(self):
        src = Path(self.tmp.name) / "tab" / "src"
        src.mkdir(parents=True)
        (src / "t.c").write_text("stop() { if (timeout_funcs[i].cleanup) x(); }\n"
                                 "run() { (*timeout_funcs[i].f)(a); }\nrot() { }\ncleanup_burn() { }\n")
        fns = [{"file": "t.c", "name": n, "line": i, "end": i, "calls": [], "refs": [], "sites": {}}
               for i, n in enumerate(("stop", "run", "rot", "cleanup_burn"), 1)]
        table = {"var": "timeout_funcs", "file": "t.c", "line": 1, "funcs": ["rot", "cleanup_burn"]}
        users = ct.C({"functions": fns, "tables": [table]}, src.parent).table_users()
        self.assertEqual(users[("t.c", "stop")], {("t.c", "cleanup_burn")})
        self.assertEqual(users[("t.c", "run")], {("t.c", "rot"), ("t.c", "cleanup_burn")})

    def test_shared_callers_with_an_owner_column(self):
        """`| Function | Owner | Calls it makes |`: the owner owes every call until its row is done."""
        with tempfile.TemporaryDirectory() as tmp:
            plan = Path(tmp) / "p.md"
            plan.write_text("| Function | Owner | Calls it makes |\n|---|---|---|\n| `makerooms` | C2 | `nhl_init` |\n")
            shared = ct.shared_callers(plan)
        self.assertTrue(ct.still_owed(shared, set(), "makerooms", "nhl_init"))
        self.assertFalse(ct.still_owed(shared, {"C2"}, "makerooms", "nhl_init"))
        self.assertFalse(ct.still_owed(shared, set(), "makelevel", "nhl_init"))

    def test_a_shared_caller_owes_its_calls_until_its_card_is_done(self):
        plan = Path(self.tmp.name) / "shared.md"
        plan.write_text("| Function | Wave 1 | Calls of other cards it makes | Wave 2 |\n|---|---|---|---|\n"
                        "| `dodown`, `hurtle` | E1, then R1 | `dotrap` (T1) | D2: `reset_pick` (L1) |\n"
                        "| `polymon` | – | – | D2: `selftouch` (H0) |\n\n| Other | x |\n")
        shared = ct.shared_callers(plan)
        self.assertEqual(shared["hurtle"], ({"E1", "R1"}, {"D2"}, {"reset_pick"}))
        self.assertTrue(ct.still_owed(shared, {"E1"}, "dodown", "dunlev"))
        self.assertFalse(ct.still_owed(shared, {"E1", "R1"}, "dodown", "dunlev"))
        self.assertTrue(ct.still_owed(shared, {"E1", "R1"}, "dodown", "reset_pick"))
        self.assertTrue(ct.still_owed(shared, set(), "polymon", "selftouch"))
        self.assertFalse(ct.still_owed(shared, {"D2"}, "polymon", "selftouch"))
        self.assertFalse(ct.still_owed(shared, set(), "elsewhere", "dunlev"))
        self.assertFalse(ct.still_owed(shared, None, "dodown", "dunlev"))  # a board of another plan

    def test_a_done_call_counts_once_it_reaches_the_stub(self):
        self.assertIn(("a.c", "grab"), self.done_caller(""))
        self.assertNotIn(("a.c", "grab"), self.done_caller("    grab();"))

    def test_a_later_owners_marker_or_a_caller_that_makes_the_call_drops_the_row(self):
        self.assertNotIn(("a.c", "grab"), self.done_caller("", marker="// not modelled: grab (M8)\n"))
        self.assertIn(("a.c", "grab"), self.done_caller("", marker="// not modelled: grab (M5c)\n"))
        self.assertNotIn(("a.c", "grab"), self.done_caller("", caller=True))

    def test_the_seams_check_fails_on_a_row_left(self):
        left = self.done_caller("", check=True)
        self.assertEqual(len(left), 1)
        self.assertIn("`grab`", left[0])
        self.assertEqual(self.done_caller("    grab();", check=True), [])


if __name__ == "__main__":
    unittest.main()

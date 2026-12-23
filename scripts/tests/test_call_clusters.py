#!/usr/bin/env python3
"""Tests for scripts/plan/call_clusters.py on a small synthetic index (no C tree needed)."""
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "plan"))
import call_clusters as cc  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import milestones  # noqa: E402

BIG = {"functions": 100, "lines": 10000, "draws": 100, "messages": 100}


def fn(name, file, line, end, calls=(), area="items", ported=False, rng=0, msg=0):
    return {"name": name, "file": file, "line": line, "end": end, "area": area, "parser": "clang",
            "rng": rng, "msg": msg, "prompts": [], "calls": list(calls), "cases": [], "flags": [],
            "rust_src": ["sim/x.rs"] if ported else [], "rust_test": []}


FUNCS = [
    fn("doa", "a.c", 10, 60, ["helper", "ported_fn", "You", "shared"], rng=2, msg=3),
    fn("helper", "a.c", 70, 90),
    fn("ported_fn", "a.c", 100, 120, ["after_port"], ported=True),
    fn("after_port", "b.c", 10, 30),
    fn("ping", "c.c", 10, 40, ["pong", "shared"]),
    fn("pong", "c.c", 50, 80, ["ping", "leaf"]),
    fn("leaf", "d.c", 10, 20),
    fn("shared", "e.c", 10, 20),
    fn("lonely1", "f.c", 10, 20),
    fn("lonely2", "f.c", 30, 40),
    fn("mob", "g.c", 10, 20, area="monsters"),
    fn("You", "pline.c", 1, 5),
]
ROADMAP = """# Roadmap
### M1 — Done thing · M · v0.1.0
**Scope:**
- old.c
### M2 — Ping things · L
**Scope:**
- the ping loop (`c.c`)
**Exit criteria.** rows.
### M3 — More things · L
**Scope:**
- stuff.
### M5 — Monsters · XL
**Scope:**
- monsters.
## Order
"""
HERO = """# Hero
| Mechanic | C reference | Status | Evidence | Impact |
|---|---|---|---|---|
| **Things (a.c)** | | | | |
| Doing a | a.c:doa (10) | ❌ MISSING | none | - |
| Old row | old.c:5 | ✅ PRESENT | x | - |
"""
PLAN = """# Plan
### Task S1: Engine (Opus, lane `sim`)
- [ ] Card `doa` and `ping`. Sheet:
  - `pong`, `c.c leaf`;
  - `python3 scripts/extract/c_logic.py --sheet helper`
- [ ] Tests: `shared` is not named here.
### Task A1: Agent (Opus, lane `agent`)
- [ ] Sheet `lonely1`.
### Task T1 and W1: Frontends (Sonnet, lanes `terminal` and `browser`)
- [ ] Sheet `lonely2`.
"""
RULES = {"ROW_RULES": {"hero.md": [("Old row", None)]},
         "SECTION_RULES": {"hero.md": [("Things", "M3")]},
         "PARITY_DOCS": ("hero.md",), "AREA_SCOPE": {"monsters": "M5"}}


REAL_RULES = (cc.ROW_RULES, cc.SECTION_RULES, cc.PARITY_DOCS)  # before Base patches them


class Base(unittest.TestCase):
    rules = REAL_RULES

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        for k, v in RULES.items():
            p = mock.patch.object(cc, k, v)
            p.start()
            self.addCleanup(p.stop)
        self.index = {f["name"]: f for f in FUNCS}
        (self.tmp / "index.json").write_text(json.dumps({"version": 2, "files": {}, "functions": FUNCS}))
        (self.tmp / "roadmap.md").write_text(ROADMAP)
        (self.tmp / "hero.md").write_text(HERO)
        (self.tmp / "plan.md").write_text(PLAN)

    def build(self):
        return cc.build(self.tmp / "index.json", self.tmp / "roadmap.md", self.tmp, [self.tmp / "plan.md"])

    def where(self, m):
        return {n: c for c in m["cs"] for n in c["names"]}


class GraphTests(Base):
    def test_ported_and_primitive_functions_cut_the_graph(self):
        free, adj = cc.graph(self.index)
        self.assertNotIn("ported_fn", free)
        self.assertNotIn("You", free)
        self.assertEqual(adj["doa"], ["helper", "shared"])
        self.assertEqual(adj["after_port"], [])

    def test_sccs_are_callees_first(self):
        free, adj = cc.graph(self.index)
        comps = cc.sccs(free, adj)
        self.assertIn(["ping", "pong"], comps)
        self.assertLess(comps.index(["leaf"]), comps.index(["ping", "pong"]))

    def test_oversized_cycle_is_cut_to_the_cap(self):
        ring = {f"r{i}": fn(f"r{i}", "r.c" if i < 3 else "s.c", 10 * i, 10 * i + 5, [f"r{(i + 1) % 5}"])
                for i in range(5)}
        free, adj = cc.graph(ring)
        cap = dict(BIG, functions=2)
        pieces = cc.split(cc.sccs(free, adj)[0], adj, ring, cap)
        self.assertEqual(sorted(n for p in pieces for n in p), sorted(ring))
        self.assertTrue(all(len(p) <= 2 for p in pieces))
        self.assertTrue(all(len({ring[n]["file"] for n in p}) == 1 for p in pieces))


class ClusterTests(Base):
    def hint(self, names):
        return None, "", []

    def test_single_caller_and_same_file_merges(self):
        clusters, _, _ = cc.cluster(self.index, BIG, self.hint)
        self.assertIn(["leaf", "ping", "pong"], clusters)  # leaf has one caller group
        self.assertIn(["doa", "helper"], clusters)
        self.assertIn(["lonely1", "lonely2"], clusters)     # same file, no calls
        self.assertIn(["shared"], clusters)                 # two callers: stays alone

    def test_the_cap_cuts_cycles_and_blocks_merges(self):
        cap = dict(BIG, lines=35)
        clusters, _, _ = cc.cluster(self.index, cap, self.hint)
        for c in (["ping"], ["pong"], ["leaf"], ["doa"], ["helper"]):
            self.assertIn(c, clusters)
        self.assertTrue(all(cc.fits(c, self.index, cap) or len(c) == 1 for c in clusters))

    def test_same_file_packing_keeps_milestone_hints_apart(self):
        def hint(names):
            return ("M3" if "lonely1" in names else None), "", []
        clusters, _, _ = cc.cluster(self.index, BIG, hint)
        self.assertIn(["lonely1"], clusters)
        self.assertIn(["lonely2"], clusters)


class SourceTests(Base):
    def test_cited_names_lines_slashes_and_globs(self):
        idx = {f["name"]: f for f in FUNCS + [fn("trapeffect_pit", "t.c", 1, 9), fn("trapeffect_web", "t.c", 10, 20),
                                               fn("do_one", "h.c", 1, 50), fn("do_two", "h.c", 60, 80)]}
        self.assertEqual(cc.cited("a.c:doa (10), helper (70)", idx), {"doa", "helper"})
        self.assertEqual(cc.cited("t.c dotrap/trapeffect_*", idx), {"trapeffect_pit", "trapeffect_web"})
        self.assertEqual(cc.cited("h.c do_one/two", idx), {"do_one", "do_two"})
        self.assertEqual(cc.cited("h.c:5, 61-62", idx), {"do_one", "do_two"})
        self.assertEqual(cc.cited("h.c:65 do_one", idx), {"do_one"})  # the name wins over a stale line
        self.assertEqual(cc.cited("c.c; a ping of the shared kind", idx), set())  # words, not citations
        self.assertEqual(cc.cited("`shared`, pline.c You", idx), {"shared"})  # primitives are not cited

    def test_parity_rows_take_section_and_row_rules(self):
        rows = cc.load_rows(self.index, self.tmp)
        self.assertEqual([(r["feature"], r["milestone"], r["cites"]) for r in rows],
                         [("Doing a", "M3", ["doa"]), ("Old row", None, [])])
        self.assertEqual(cc.idle_rules(rows), [])
        self.assertEqual(cc.split_cells("| `|` x | `\\`` | y |"), ["`|` x", "`\\``", "y"])

    def test_roadmap_milestones(self):
        ms = cc.milestones(ROADMAP)
        self.assertEqual(ms["M1"], ("Done thing", True, ["old.c"]))
        self.assertEqual(ms["M2"], ("Ping things", False, ["c.c"]))

    def test_m6_splits_into_its_parts(self):
        text = ROADMAP.replace("## Order", "### M6 — Dungeons · XL\n**Scope:**\n- levels.\n## Order")
        # the Done table releases a part; the milestone's own release table does not
        ms = cc.milestones("## Done\n| v0.11.0 | M6a traps |\n" + text + "| v0.12.0 | M6b | rooms |\n")
        self.assertEqual([m for m in ms if m.startswith("M6")], ["M6a", "M6b", "M6c"])
        self.assertEqual([ms[m][1] for m in ("M6a", "M6b", "M6c")], [True, False, False])
        self.assertEqual(ms["M6a"][2], [])  # shipped: its files are done in c_file_milestones.toml
        self.assertIn("sp_lev.c", ms["M6b"][2])
        self.assertIn("mkmaze.c", ms["M6c"][2])

    def test_the_exit_rows_of_m6a_are_placed_in_m6a(self):
        import exit_rows
        spec = Path(cc.ROOT) / "docs" / "superpowers" / "specs" / "2026-12-22-m6a-terrain-design.md"
        with mock.patch.multiple(cc, ROW_RULES=self.rules[0], SECTION_RULES=self.rules[1],
                                 PARITY_DOCS=self.rules[2]):
            rows = cc.load_rows(cc.load_index())
        docs = {"flow-ui", "hero", "objects-dungeon"}
        for page, title in exit_rows.spec_rows(spec):
            self.assertIn(page, docs)
            want = " ".join(title.replace("`", "").split())
            got = [r["milestone"] for r in rows if r["doc"] == f"{page}.md" and r["feature"] == want]
            self.assertEqual(got, ["M6a"], f"{page} {title}")

    def test_plan_slices_and_median(self):
        slices = cc.plan_slices(PLAN, self.index)
        self.assertEqual(slices[0], ("S1", "sim", ["doa", "ping", "pong", "leaf", "helper"]))
        self.assertEqual([s[:2] for s in slices[1:]], [("A1", "agent"), ("T1 and W1", "")])
        rows, cap = cc.calibrate([self.tmp / "plan.md"], self.index)
        self.assertEqual([r[1] for r in rows], ["S1"])  # engine lanes only
        self.assertEqual(cap, {"functions": 5, "lines": 50 + 20 + 30 + 10 + 30, "draws": 2, "messages": 3})


class M4Tests(Base):
    def test_m4_lanes_ports_line_and_not_a_slice(self):
        plan = ("### Task X1: Seams (Sonnet, lane `sim`)\n\n- [ ] Sheet `doa`.\n\n"
                "### Task N1: Names (Opus, lane `names`)\n\n**Ports** (card and sheet each): `ping`, `pong`.\n")
        slices = cc.plan_slices(plan, self.index)
        self.assertEqual(slices, [("X1", "sim", ["doa"]), ("N1", "names", ["ping", "pong"])])
        self.assertTrue({"ident", "names", "grammar", "mkobj", "stacks", "wish", "invent"} <= cc.ENGINE_LANES)
        self.assertTrue({"X1", "X2", "X3"} <= cc.not_a_slice("2026-12-11-m4-identification.md"))
        (self.tmp / "2026-12-11-m4-x.md").write_text(plan)
        rows, _ = cc.calibrate([self.tmp / "2026-12-11-m4-x.md"], self.index)
        self.assertEqual([r[1] for r in rows], ["N1"])

    def test_ports_line_reads_the_c_source_and_counts_end_minus_line_plus_one(self):
        class C:  # the index, then the C source: `ghost` is only in the C source
            recs = {"ping": dict(self.index["ping"], file="c.c"),
                    "ghost": {"name": "ghost", "file": "z.c", "line": 5, "end": 14, "calls": []}}
            resolved = staticmethod(lambda n: n in C.recs)
            resolve = staticmethod(lambda n: [C.recs[n]] if n in C.recs else [])
        plan = ("### Task N1: Names (Opus, lane `names`)\n\n- [ ] Card `doa`.\n"
                "**Ports** (card and sheet each): `ping`, `ghost`, `nothere`.\n")
        self.assertEqual(cc.plan_slices(plan, self.index), [("N1", "names", ["ping"])])  # index only
        self.assertEqual(cc.plan_slices(plan, self.index, C), [("N1", "names", ["ghost", "ping"])])
        (self.tmp / "p.md").write_text(plan)
        rows, cap = cc.calibrate([self.tmp / "p.md"], self.index, C)
        self.assertEqual(rows[0][2]["functions"], 2)
        self.assertEqual(rows[0][2]["lines"], 31 + 10)  # ping 10-40 and ghost 5-14, both ends counted
        self.assertEqual(cap["lines"], 41)

    def test_not_a_slice_is_per_plan(self):
        plan = ("### Task X1: Kits (Opus, lane `sim`)\n\n- [ ] Sheet `doa`.\n"
                "### Task S9: Rest (Opus, lane `sim`)\n\n- [ ] Sheet `ping`.\n")
        for name, kept in (("2026-12-11-m3-equipment.md", ["X1", "S9"]), ("2026-12-11-m4-identification.md", ["S9"])):
            (self.tmp / name).write_text(plan)
            rows, _ = cc.calibrate([self.tmp / name], self.index)
            self.assertEqual([r[1] for r in rows], kept, name)
        self.assertEqual(cc.not_a_slice("2026-12-11-m3-equipment.md"), {"X0"})

    def test_page_text_follows_plans_lanes_and_exclusions(self):
        (self.tmp / "2026-12-11-m4-x.md").write_text(
            "### Task X0: Seams (Sonnet, lane `sim`)\n\n- [ ] Sheet `doa`.\n"
            "### Task N1: Names (Opus, lane `names`)\n\n**Ports**: `ping`.\n")
        m = cc.build(self.tmp / "index.json", self.tmp / "roadmap.md", self.tmp, [self.tmp / "2026-12-11-m4-x.md"],
                     c=None)
        text = cc.render(m)
        self.assertIn("the M4 plans", text)
        self.assertIn("M4 X0, X1, X2 and X3", text)
        self.assertIn("`grammar`, `hero`, `hit`, `ident`", text)
        self.assertNotIn("M2 and M3", text)


class AssignTests(Base):
    def test_rows_then_file_then_area_else_unassigned(self):
        m = self.build()
        w = self.where(m)
        self.assertEqual((w["doa"]["milestone"], w["doa"]["why"]), ("M3", "rows"))
        self.assertEqual((w["ping"]["milestone"], w["ping"]["why"]), ("M2", "file"))
        self.assertEqual((w["mob"]["milestone"], w["mob"]["why"]), ("M5", "area"))
        self.assertIsNone(w["shared"]["milestone"])
        self.assertEqual(w["shared"]["needed"], "M2")  # called from M3 and M2: M2 needs it first
        self.assertIsNone(w["after_port"]["needed"])  # only a ported function calls it

    def test_earliest_row_wins(self):
        rows = [{"doc": "hero.md", "section": "S", "section_ms": None, "milestone": ms, "cites": ["doa"]}
                for ms in ("M5", "M3")]
        hint = cc.hinter(self.index, rows, cc.milestones(ROADMAP))
        self.assertEqual(hint(["doa"])[:2], ("M3", "rows"))

    def test_callees_come_first_and_ids_follow(self):
        cs = [{"names": ["a"], "callees": [1], "milestone": "M3", "needed": "M3"},
              {"names": ["b"], "callees": [2], "milestone": "M3", "needed": "M3"},
              {"names": ["c"], "callees": [], "milestone": "M3", "needed": "M3"},
              {"names": ["d"], "callees": [], "milestone": None, "needed": None}]
        self.assertEqual(cc.order(cs, [0, 1, 2]), [2, 1, 0])
        self.assertEqual(cc.label(cs, ["M3"]), [2, 1, 0, 3])
        self.assertEqual([c["id"] for c in cs], ["M3-03", "M3-02", "M3-01", "U-01"])


class PageTests(Base):
    def test_page_and_check(self):
        m = self.build()
        text = cc.render(m)
        self.assertIn("## M3 — More things", text)
        self.assertIn("| M3-01 | a.c: doa, helper | 70 | 2 | 3 | rows | hero: Doing a | U-", text)
        self.assertIn("## Unassigned", text)
        out = self.tmp / "page.md"
        out.write_text(text)
        self.assertEqual(cc.render(self.build()), out.read_text())  # deterministic

    def test_compare_reports_spans_and_ties(self):
        m = self.build()
        lines = cc.compare(m, PLAN, "M3")
        text = "\n".join(lines)
        self.assertIn("named mechanics functions: 5", text)
        self.assertIn("elsewhere: ping -> M2-", text)
        self.assertIn("shared (U-", text)  # a callee no card names


class M5PartsTests(Base):
    """M5 ships as three parts: files `2026-12-13-m5a-monsters.md`, lanes of new names."""

    PLAN5 = ("### Task S1: Monsters (Opus, lane `monsters`)\n\n- [ ] Sheet `doa`.\n"
             "### Task A1: API (Sonnet, lane `agent`)\n\n- [ ] Sheet `ping`.\n")

    def test_label_keeps_the_part_letter(self):
        self.assertEqual(cc.plan_label("docs/x/2026-12-13-m5a-monsters.md"), "M5A")
        self.assertEqual(cc.plan_label("2026-12-11-m3-equipment.md"), "M3")

    def test_plans_are_found_by_name_and_sorted_by_milestone_and_part(self):
        d = self.tmp / "docs" / "superpowers" / "plans"
        d.mkdir(parents=True)
        for n in ("2026-12-13-m5b-x.md", "2026-12-13-m5a-monsters.md", "2026-12-11-m4-i.md", "2026-12-09-m1-c.md", "2026-10-04-old.md"):
            (d / n).write_text("# p\n")
        self.assertEqual([p.name for p in milestones.plans(self.tmp)],
                         ["2026-12-11-m4-i.md", "2026-12-13-m5a-monsters.md", "2026-12-13-m5b-x.md"])

    def test_a_new_lane_that_names_functions_stops_with_the_line_to_change(self):
        (self.tmp / "2026-12-13-m5a-monsters.md").write_text(self.PLAN5)
        with self.assertRaises(SystemExit) as e:
            cc.calibrate([self.tmp / "2026-12-13-m5a-monsters.md"], self.index)
        msg = str(e.exception)
        self.assertIn("lane `monsters`", msg)
        self.assertIn(f"call_clusters.py:{cc.source_line('ENGINE_LANES')}", msg)
        self.assertGreater(cc.source_line("ENGINE_LANES"), 0)

    def test_once_the_lane_is_listed_the_plan_counts(self):
        (self.tmp / "2026-12-13-m5a-monsters.md").write_text(self.PLAN5)
        with mock.patch.object(cc, "ENGINE_LANES", cc.ENGINE_LANES | {"monsters"}):
            rows, _ = cc.calibrate([self.tmp / "2026-12-13-m5a-monsters.md"], self.index)
        self.assertEqual([r[1] for r in rows], ["S1"])

    def test_an_unlisted_plan_with_an_x_task_that_names_functions_stops(self):
        name = "2026-12-13-m5b-x.md"
        (self.tmp / name).write_text("### Task X0: Seams (Sonnet, lane `sim`)\n\n- [ ] Sheet `doa`.\n")
        with self.assertRaises(SystemExit) as e:
            cc.calibrate([self.tmp / name], self.index)
        self.assertIn(f"call_clusters.py:{cc.source_line('NOT_A_SLICE')}", str(e.exception))
        self.assertIn('"2026-12-13-m5b"', str(e.exception))
        with mock.patch.object(cc, "NOT_A_SLICE", dict(cc.NOT_A_SLICE, **{"2026-12-13-m5b": set()})):
            rows, _ = cc.calibrate([self.tmp / name], self.index)
        self.assertEqual([r[1] for r in rows], ["X0"])

    def test_the_committed_plans_pass_the_checks(self):
        for p in cc.PLANS:
            cc.check_lanes(p, cc.plan_tasks(p.read_text(), cc.load_index()))


if __name__ == "__main__":
    unittest.main()

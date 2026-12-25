#!/usr/bin/env python3
"""Tests of scripts/plan/gate_metrics.py on a temporary repository and a small cargo test log."""
import importlib.util
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("gate_metrics", REPO / "scripts" / "plan" / "gate_metrics.py")
gm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gm)
gr = gm.sibling("gate_reviews")

FINDINGS = """\
## Gate 1 review of M7a (GR28)

| # | Where | Finding | Severity | Status |
|---|---|---|---|---|
| GR28-1 | a.rs | x | high | fixed (Y1, abc) |
| GR28-2 | a.rs | x | medium (in part) | fixed (Y1, abc) |

## Final review of M7a (GR29)

| GR29-1 | a.rs | x | low | fixed (Y3, abc) |

## Gate 1 review of M7b (GR30)

| GR30-1 | a.rs | x | high | open |
"""

BEFORE_A = """\
#[test]
fn keeps() {}

#[test]
fn goes_away() {
    assert_eq!(1, 1);
}

#[test]
fn moves() {}

#[test]
fn will_be_ignored() {}
"""
AFTER_A = """\
#[test]
fn keeps() {}

#[test]
#[ignore]
fn will_be_ignored() {}
"""
AFTER_B = """\
#[test]
fn moves() {}
"""

LOG = """\
   Compiling x v0.1.0
     Running unittests src/lib.rs (target/debug/deps/nethacked_sim-0123456789abcdef)

running 3 tests
test a::fast ... ok
test a::broken ... FAILED
test a::other ... ok

failures:
    a::broken

test result: FAILED. 2 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.50s

     Running tests/golden_tests.rs (target/debug/deps/golden_tests-fedcba9876543210)

running 2 tests
test golden_run ... ok
test golden_two ... ok
dog_move: 120 calls, 118 agreed, held back by {}
postmov: 40 calls, 40 agreed, held back []

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 31.25s

   Doc-tests nethacked_sim

running 1 test
test src/lib.rs - f (line 3) ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
"""


def run(cwd, *args):
    env = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t",
               GIT_COMMITTER_EMAIL="t@t")
    return subprocess.run(["git", "-C", cwd, *args], check=True, capture_output=True, text=True, env=env).stdout


class GateMetrics(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = self.tmp.name
        run(self.root, "init", "-q", "-b", "main")
        (Path(self.root) / "a.rs").write_text(BEFORE_A)
        run(self.root, "add", "-A")
        run(self.root, "commit", "-qm", "base")
        run(self.root, "tag", "gate-1")

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_removed_test_an_ignored_test_and_a_moved_test(self):
        (Path(self.root) / "a.rs").write_text(AFTER_A)
        run(self.root, "add", "-A")
        run(self.root, "commit", "-qm", "fix: tidy the tests")
        (Path(self.root) / "b.rs").write_text("")
        run(self.root, "add", "-A")
        run(self.root, "commit", "-qm", "test: an empty file")
        run(self.root, "tag", "head")
        self.assertEqual(gm.count_at(self.root, "gate-1"), (4, 0))
        self.assertEqual(gm.count_at(self.root, "head"), (2, 1))
        ch = gm.between(self.root, "gate-1", "head")
        self.assertEqual(len(ch), 1)
        sha, subject, removed, ignored = ch[0]
        self.assertEqual(subject, "fix: tidy the tests")
        # `moves` is gone from a.rs and added nowhere: it is removed as well as `goes_away`
        self.assertEqual(sorted(n for _, n in removed), ["goes_away", "moves"])
        self.assertEqual([n for _, n in ignored], ["will_be_ignored"])

    def test_a_test_moved_to_another_file_in_one_commit_is_not_removed(self):
        (Path(self.root) / "a.rs").write_text(AFTER_A.replace("#[ignore]\n", "") + "\n#[test]\nfn goes_away() {}\n")
        (Path(self.root) / "b.rs").write_text(AFTER_B)
        run(self.root, "add", "-A")
        run(self.root, "commit", "-qm", "split: move")
        run(self.root, "tag", "head")
        ch = gm.between(self.root, "gate-1", "head")
        self.assertEqual(ch, [])

    def test_the_log_by_binary(self):
        bins, agree = gm.parse_log(LOG)
        self.assertEqual([b["name"] for b in bins], ["nethacked_sim", "golden_tests", "doc-tests nethacked_sim"])
        self.assertEqual(bins[0]["failed"], ["a::broken"])
        self.assertEqual(bins[0]["tests"], 3)
        self.assertEqual(bins[1]["secs"], 31.25)
        self.assertEqual(agree, [("dog_move", 120, 118), ("postmov", 40, 40)])
        text, _, _ = gm.log_section(LOG)
        self.assertIn("`nethacked_sim` (1): `a::broken`", text)
        self.assertIn("32 s in all", text)
        self.assertLess(text.index("golden_tests"), text.index("| `nethacked_sim` |"))
        self.assertIn("| dog_move | 120 | 118 | 98% |", text)

    def test_the_merges_and_the_files_that_recur(self):
        r = self.root
        for n in (1, 2):
            run(r, "checkout", "-q", "-b", f"side{n}", "gate-1")
            (Path(r) / "shared.rs").write_text(f"side {n}\n")
            (Path(r) / f"own{n}.rs").write_text("x\n")
            run(r, "add", "-A")
            run(r, "commit", "-qm", f"lane {n}")
        run(r, "checkout", "-q", "main")
        (Path(r) / "shared.rs").write_text("main\n")
        run(r, "add", "-A")
        run(r, "commit", "-qm", "main moves")
        run(r, "merge", "-q", "--no-edit", "-s", "ours", "side1")  # a merge that overlaps in shared.rs
        run(r, "merge", "-q", "--no-edit", "-s", "ours", "side2")
        ms = gm.merges(r, "gate-1", "main")
        self.assertEqual([m[2] for m in ms], [["shared.rs"], ["shared.rs"]])
        out = gm.merges_section(r, "gate-1", "main")
        self.assertIn("| 1 |", out)
        self.assertIn("- `shared.rs`: 2 of 2", out)
        self.assertNotIn("own1.rs", out)

    def test_the_quiet_log_of_the_one_engine_binary(self):
        text = (REPO / "scripts" / "tests" / "fixtures" / "sim-after-wizard.log").read_text()
        bins, _ = gm.parse_log(text)
        self.assertEqual(len(bins), 1)
        b = bins[0]
        self.assertEqual((b["tests"], len(b["failed"]), b["ignored"], b["secs"]), (2043, 17, 13, 40.17))
        self.assertIn("wizard_tests::nasty_in_gehennom_summons", b["failed"])
        out, _, _ = gm.log_section(text)
        self.assertIn("2013 passed, 17 failed, 13 ignored", out)

    def test_the_stamps_of_check_all_with_times_and_without(self):
        d = Path(self.root) / ".git" / "nethacked-checked"
        d.mkdir()
        (d / "aaaaaaaa00000000").write_text("2026-12-19T10:00:00Z\n1 fmt PASS 3s | 2 test PASS 200s | 3 page SKIP\n")
        (d / "bbbbbbbb00000000").write_text("2026-12-14T10:00:00Z\n1 fmt PASS | 2 test PASS\n")
        rows = {r[0]: r for r in gm.stamps(self.root)}
        self.assertEqual(rows["aaaaaaaa"][2:], (3, 203.0))
        self.assertEqual(rows["bbbbbbbb"][2:], (2, None))
        out = gm.stamps_section(self.root)
        self.assertIn("| bbbbbbbb | 2026-12-14T10:00:00Z | 2 | n/a |", out)
        self.assertIn("carries no time", out)

    def test_the_stamps_of_check_all(self):
        d = Path(self.root) / ".git" / "nethacked-checked"
        d.mkdir()
        (d / "abcdef0123456789").write_text("2026-12-14T10:00\nfmt 3s\ntests 200s\n")
        rows = gm.stamps(self.root)
        self.assertEqual(rows, [("abcdef01", "2026-12-14T10:00", 2, 203.0)])  # the older, one step a line


    def test_the_outcome_table_gives_dollars_per_1000_c_lines(self):
        with tempfile.TemporaryDirectory() as d:
            sub = Path(d) / "s" / "subagents"
            sub.mkdir(parents=True)
            line = {"type": "assistant", "timestamp": "2026-12-12T08:00:00Z", "message": {
                "id": "m1", "model": "claude-sonnet-5-5", "content": [{"type": "text", "text": "ok"}],
                "usage": {"input_tokens": 0, "cache_read_input_tokens": 1_000_000, "output_tokens": 0}}}
            (sub / "agent-a.jsonl").write_text(json.dumps(line))
            (sub / "agent-a.meta.json").write_text(json.dumps({"description": "M5 batch Walk: W1"}))
            plan = Path(d) / "plan.md"
            plan.write_text("### Task W1: walk\n")
            gm.card_lines = lambda root, plan, card: 500
            gm.stubs_left = lambda root, plan: {}
            out = gm.outcome_section(d, str(plan), str(sub))
        self.assertIn("| M5 batch Walk: W1 | W1 | 500 | 0 | 0 | 0.1 | 0.2 |", out)

    def test_a_repair_card_is_priced_per_closed_finding(self):
        with tempfile.TemporaryDirectory() as d:
            sub = Path(d) / "s" / "subagents"
            sub.mkdir(parents=True)
            line = {"type": "assistant", "timestamp": "2026-12-12T08:00:00Z", "message": {
                "id": "m1", "model": "claude-sonnet-5-5", "content": [{"type": "text", "text": "ok"}],
                "usage": {"input_tokens": 0, "cache_read_input_tokens": 1_000_000, "output_tokens": 0}}}
            (sub / "agent-a.jsonl").write_text(json.dumps(line))
            (sub / "agent-a.meta.json").write_text(json.dumps({"description": "M5B repair tools S3"}))
            plan = Path(d) / "plan.md"
            plan.write_text("### Task S3: repair\n")
            (Path(d) / "docs").mkdir()
            (Path(d) / "docs" / "findings.md").write_text(
                "| F1 | x | y | z | port | fixed (S3 abc123) |\n| F2 | x | y | z | port | fixed (S3, K1) |\n"
                "| F3 | x | y | z | port | open |\n"
                "| GR10-1 | x | y | z | port | fixed (S3 abc123) |\n| T7 | x | y | z | tool | fixed (S3) |\n")
            gm.card_lines = lambda root, plan, card: 500
            gm.stubs_left = lambda root, plan: {}
            out = gm.outcome_section(d, str(plan), str(sub))
        self.assertIn("| M5B repair tools S3 | S3 | 4 | 0.1 | 0.03 |", out)

    def test_only_the_card_of_the_plan_s_milestone_is_priced(self):
        with tempfile.TemporaryDirectory() as d:
            sub = Path(d) / "s" / "subagents"
            sub.mkdir(parents=True)
            for n, desc in (("a", "M5B batch Walk: W1"), ("b", "M7A batch Wands W1"), ("c", "Sim W1")):
                line = {"type": "assistant", "timestamp": "2026-12-12T08:00:00Z", "message": {
                    "id": "m" + n, "model": "claude-sonnet-5-5", "content": [{"type": "text", "text": "ok"}],
                    "usage": {"input_tokens": 0, "cache_read_input_tokens": 1_000_000, "output_tokens": 0}}}
                (sub / f"agent-{n}.jsonl").write_text(json.dumps(line))
                (sub / f"agent-{n}.meta.json").write_text(json.dumps({"description": desc}))
            plan = Path(d) / "2026-12-24-m7a-magic.md"
            plan.write_text("### Task W1: walk\n")
            gm.card_lines = lambda root, plan, card: 500
            gm.stubs_left = lambda root, plan: {}
            span = (gm.dt.datetime.fromisoformat("2026-12-13T00:00+00:00"),
                    gm.dt.datetime.fromisoformat("2026-12-14T00:00+00:00"))
            old, gm.window = gm.window, lambda root, prev, head: span
            try:
                out = gm.outcome_section(d, str(plan), str(sub))
            finally:
                gm.window = old
        self.assertIn("| M7A batch Wands W1 | W1 | 500 |", out)
        self.assertNotIn("M5B batch", out)
        self.assertNotIn("Sim W1", out)  # no prefix, and it started before the previous gate

    def test_a_port_card_with_the_id_s_or_i_is_not_a_repair(self):
        rows = [{"desc": "M7A batch Spells S1", "start": "2026-12-24T16:00+00:00", "output_tokens": 1000,
                 "dollars": 2.0}]
        out = "\n".join(gm.agent_tables(rows, {"S1": 100}, {"S1": " Spells (Opus)"}, {"S1": ["F1"]}))
        self.assertIn("| M7A batch Spells S1 | S1 | 100 | 1 | 10 | 2.0 | 20.0 |", out)
        self.assertNotIn("Repair and meet", out)

    def test_a_finding_that_an_earlier_milestone_s_card_fixed_is_not_counted(self):
        r = self.root
        old = subprocess.run(["git", "-C", r, "rev-parse", "--short", "gate-1"], capture_output=True,
                             text=True, check=True).stdout.strip()
        (Path(r) / "b.rs").write_text(AFTER_B)
        run(r, "add", "-A")
        run(r, "commit", "-qm", "next")
        new = subprocess.run(["git", "-C", r, "rev-parse", "--short", "main"], capture_output=True,
                             text=True, check=True).stdout.strip()
        (Path(r) / "docs").mkdir(exist_ok=True)
        (Path(r) / "docs" / "findings.md").write_text(
            f"| F1 | a | b | c | port | fixed (Y1, {old}) |\n| F2 | a | b | c | port | fixed (Y1, {new}) |\n")
        self.assertEqual(gm.closed_findings(r, "gate-1", "main")["Y1"], ["F2"])

    def test_reviews_of_the_milestone_with_dollars_per_finding(self):
        rows = [{"desc": "m7a-gate1-review: find:a", "dollars": 3.0},
                {"desc": "m7a-gate1-review: verify:a", "dollars": 1.0},
                {"desc": "m7a-final-review: find:a", "dollars": 5.0},
                {"desc": "m7a-plan-review: find:a", "dollars": 9.0}]
        out = gr.reviews_section(FINDINGS, "m7a", rows)
        self.assertIn("| gate1 (GR28) | 2 | 1 | 1 | 0 | 0 | 2 | 4.0 | 2.00 |", out)
        self.assertIn("| final (GR29) | 1 | 0 | 0 | 1 | 0 | 1 | 5.0 | 5.00 |", out)
        self.assertIn("| total | 3 | 1 | 1 | 1 | 0 | 3 | 9.0 | 3.00 |", out)
        self.assertIn("- gate1 (GR28) caught high: GR28-1; medium: GR28-2", out)
        self.assertNotIn("GR30", out)
        self.assertIn("| n/a | n/a |", gr.reviews_section(FINDINGS, "m7a", None))

    def test_the_share_of_scenes_that_replay_whole_at_both_refs(self):
        d = Path(self.root) / "tests" / "oracle" / "magic"
        d.mkdir(parents=True)
        (d / "W1.tsv").write_text("a\twhole\t2\nb\tstub doapply\t1\n")
        run(self.root, "add", "-A")
        run(self.root, "commit", "-qm", "one of two")
        out = gr.replay_section(self.root, "gate-1", "main")
        self.assertIn("| W1 | n/a | 1/2 (50.0%) |", out)
        self.assertIn("| total | n/a | 1/2 (50.0%) |", out)

    def test_a_defect_with_a_review_row_and_a_tracker_row_is_counted_once(self):
        (Path(self.root) / "docs").mkdir(exist_ok=True)
        (Path(self.root) / "docs" / "findings.md").write_text(
            "| F1 | a | b | c | port | fixed (Y3) |\n| F2 | a | b | c | port | fixed (Y3) |\n"
            "| GR29-5 | a.rs | heals no form (F1). | medium | fixed (Y3) |\n")
        self.assertEqual(gm.closed_findings(self.root)["Y3"], ["F2", "GR29-5"])


if __name__ == "__main__":
    unittest.main()

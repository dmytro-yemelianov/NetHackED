#!/usr/bin/env python3
"""Tests of scripts/plan/brief.py against the M3 plan."""
import importlib.util
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BRIEF = REPO / "scripts" / "plan" / "brief.py"
PLAN = "docs/superpowers/plans/2026-12-11-m3-equipment.md"
FIXTURES = REPO / "scripts" / "tests" / "fixtures" / "reports"


def brief(*args):
    return subprocess.run([sys.executable, str(BRIEF), "--plan", PLAN, "--reports", str(FIXTURES), *args],
                          capture_output=True, text=True, cwd=REPO)


class BriefTests(unittest.TestCase):
    def test_sim_batch(self):
        r = brief("--card", "S3,S4", "--lane", "sim", "--model", "opus", "--base", "abc1234")
        self.assertEqual(r.returncode, 0, r.stderr)
        out = r.stdout
        self.assertIn("### Task S3:", out)
        self.assertIn("### Task S4:", out)
        self.assertIn("nethacked-m3/maps/S3S4.md", out)
        self.assertIn("### Handoff from", out)
        self.assertIn("S3S4.md", out.split("## Handoffs")[1].split("## Open findings")[0])
        self.assertIn("## Rules", out)
        self.assertIn("scripts/update-goldens.py", out)
        rules = out.split("## Rules")[1].split("## Report")[0]
        self.assertIn("Do not run `scripts/check-lane.sh`", rules)
        self.assertNotIn("Run `bash scripts/check-lane.sh`", rules)
        self.assertNotIn("Run `bash scripts/check-all.sh`", rules)
        for rule in ("pgrep -f cargo", "/bin/ls", "cp -RL", "<scratchpad>/s3s4/",
                     "only through a replay up to its first stub", "does not assert what the stub returns",
                     "a tape does not end where another card's stub draws nothing",
                     "scripts/check-exception-owners.py --check"):
            self.assertIn(rule, rules)
        self.assertIn("Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>", out)
        self.assertIn("M3 batch Wear S3,S4", out)
        self.assertIn("Agent type: `porter`.", out)
        self.assertIn("branch `lane/sim`, base commit `abc1234`", out)
        for title in ("Global Constraints", "Batching", "Engine map before each batch", "Review Focus"):
            self.assertIn(title, out)
        self.assertLess(out.index("## Where"), out.index("## Read once"))
        # the worker's part of workflow.md and the plan's common sections are in the brief, two levels down
        once = out.split("## Read once")[1].split("### Task S3:")[0]
        for title in ("#### If you are a worker", "#### Tests and status marks", "#### Code shape", "#### Global Constraints"):
            self.assertIn(title, once)
        self.assertIn("open neither file", once)
        self.assertNotIn("#### Checks", once)
        # the map is an index of its parts, not a copy of its head: each skeleton prints its function's part
        engine = out.split("## Engine map")[1].split("## Read once")[0]
        self.assertIn("Do not read it whole", engine)
        self.assertRegex(engine, r"Parts of the map \(line, part\):\n\n- 1: `Engine map: card S3`\n- \d+: `\w+\.c:\w+`")
        self.assertNotIn("lines of the map:", engine)
        self.assertLess(out.index("## Rules"), out.index("## Report"))
        report = out.split("## Report")[1]
        self.assertIn("-> <status> | <note> | <evidence>", report)
        self.assertIn("lower: 🟡", report)
        self.assertIn("apply_rows.py", report)
        self.assertLess(report.index("`gaps:`"), report.index("`map:`"))  # K6: between gaps and the handoff
        self.assertIn("- <C name> -> <Rust expression> (<file> <symbol>)", report)

    def test_agent_batch_has_api_flow(self):
        r = brief("--card", "A1,A2", "--lane", "agent", "--model", "sonnet")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("API flows appended to the map", r.stdout)
        mapfile = Path.home() / ".cache" / "nethacked-m3" / "maps" / "A1A2.md"
        self.assertIn("API flow: Command::", mapfile.read_text())
        self.assertIn("# flow Command::", mapfile.read_text())
        self.assertIn("Claude Sonnet 5.5", r.stdout)
        self.assertIn("Agent type: `worker`.", r.stdout)
        self.assertIn("- 1: `Engine map: card A1`", r.stdout)

    def test_unknown_card_fails(self):
        r = brief("--card", "S3,ZZ9", "--lane", "sim", "--model", "opus")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("unknown card ZZ9", r.stderr)

    def test_deterministic(self):
        a = brief("--card", "S3", "--lane", "sim", "--model", "opus", "--base", "x").stdout
        b = brief("--card", "S3", "--lane", "sim", "--model", "opus", "--base", "x").stdout
        self.assertEqual(a, b)

    def test_a_card_without_c_functions_has_no_map_and_no_usage_error(self):
        plan = REPO / "docs/superpowers/plans/2026-12-13-m5a-monsters.md"
        if not plan.exists():
            self.skipTest("no M5a plan on this branch")
        with tempfile.TemporaryDirectory() as tmp:
            r = subprocess.run([sys.executable, str(BRIEF), "--plan", str(plan), "--card", "X0", "--lane", "sim",
                                "--model", "sonnet", "--base", "abc"], capture_output=True, text=True, cwd=REPO,
                               env=dict(os.environ, HOME=tmp))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn("usage:", r.stdout)
        self.assertNotIn("name --functions", r.stdout)
        self.assertIn("Card X0 ports no C function: no engine map, no size table.", r.stdout)
        self.assertNotIn("Size of the batch", r.stdout)
        self.assertNotIn("lines of the map:", r.stdout)


class FindingsRowsTests(unittest.TestCase):
    def test_a_status_with_a_plan_label_belongs_to_that_plans_card(self):
        spec = importlib.util.spec_from_file_location("brief_mod", BRIEF)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        rows = [
            "| F1 | a | b | c | open; M5b Q3 (old) |",
            "| F2 | a | b | c | open; M5c Q3 (new) |",
            "| F3 | a | b | c | open; M5c Q1 (other card) |",
            "| F4 | a | b | c | fixed (M5c Q3, abc) |",
        ]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "findings.md"
            path.write_text("\n".join(rows) + "\n")
            got = mod.findings_rows(["Q3"], "Fixes", "M5c", path)
            self.assertEqual([r.split()[1] for r in got], ["F2"])
            got = mod.findings_rows(["Q3"], "Fixes", "M5b", path)
            self.assertEqual([r.split()[1] for r in got], ["F1"])

    def test_a_row_tagged_with_another_milestone_is_not_this_ones(self):
        spec = importlib.util.spec_from_file_location("brief_mod", BRIEF)
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        rows = ["| O6 | `table mhitm` (M5b) | H0 tests the cancelled attacker (report O7) |",
                "| O8 | `shop-01` (M5c) | H0 tests the keeper from C |"]
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "findings.md"
            path.write_text("\n".join(rows) + "\n")
            self.assertEqual([r.split()[1] for r in mod.findings_rows(["H0"], "Sim", "M5c", path)], ["O8"])
            self.assertEqual([r.split()[1] for r in mod.findings_rows(["H0"], "Sim", "M5b", path)], ["O6"])


class RhythmTests(unittest.TestCase):
    """The batch ends with the commit and the report; the report is in the worktree, git-ignored."""

    def test_report_path_in_the_worktree_and_no_check_lane(self):
        r = brief("--card", "S3,S4", "--lane", "sim", "--model", "opus", "--base", "abc1234")
        self.assertEqual(r.returncode, 0, r.stderr)
        rules, report = r.stdout.split("## Rules")[1].split("## Report")
        self.assertIn("/.worktrees/sim/.reports/S3S4.md", report)
        self.assertNotIn("nethacked-m3/reports/S3S4.md", report)
        self.assertIn("(git-ignored", report)
        self.assertIn("orchestrator runs it on your commit", rules)
        self.assertNotIn("check-lane result", report)
        self.assertIn("Commit, write the report, and stop.", report)

    def test_the_report_folder_is_ignored_through_the_common_exclude(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            subprocess.run(["git", "init", "-q", repo], check=True)
            subprocess.run(["git", "-C", repo, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q",
                            "--allow-empty", "-m", "x"], check=True)
            wt = Path(tmp) / "wt"
            subprocess.run(["git", "-C", repo, "worktree", "add", "-q", wt], check=True)
            spec = importlib.util.spec_from_file_location("brief_mod", BRIEF)
            mod = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(mod)
            mod.exclude_reports(wt)
            mod.exclude_reports(wt)  # once
            exclude = (repo / ".git" / "info" / "exclude").read_text().splitlines()
            self.assertEqual(exclude.count(".reports/"), 1)
            (wt / ".reports").mkdir()
            (wt / ".reports" / "X.md").write_text("r\n")
            status = subprocess.run(["git", "-C", wt, "status", "--porcelain"], capture_output=True, text=True).stdout
            self.assertEqual(status, "")


class StubTestsInBriefTests(unittest.TestCase):
    def test_a_card_lists_the_tests_that_assert_its_stubs(self):
        plan = REPO / "docs/superpowers/plans/2026-12-13-m5a-monsters.md"
        if not plan.exists():
            self.skipTest("no M5a plan on this branch")
        spec = importlib.util.spec_from_file_location("stubs_mod", REPO / "scripts" / "plan" / "stubs.py")
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        # brief.py reads the tests of the lane's worktree when there is one: compare with the same tree
        bspec = importlib.util.spec_from_file_location("brief_mod", BRIEF)
        bmod = importlib.util.module_from_spec(bspec)
        bspec.loader.exec_module(bmod)
        wt = bmod.MAIN / ".worktrees" / "sim"
        at = mod.stub_tests(plan.read_text(), wt if wt.is_dir() else REPO)
        card = next((c for c in ("D1", "P1", "T2") if at.get(c)), None)
        if card is None:
            self.skipTest("no test of this checkout asserts a stub of D1, P1 or T2")
        with tempfile.TemporaryDirectory() as tmp:
            r = subprocess.run([sys.executable, str(BRIEF), "--plan", str(plan), "--card", card, "--lane", "sim",
                                "--model", "sonnet", "--base", "abc"], capture_output=True, text=True, cwd=REPO,
                               env=dict(os.environ, HOME=tmp))
        self.assertEqual(r.returncode, 0, r.stderr)
        name, where = at[card][0]
        self.assertIn(f"Tests that assert the stubs of card {card} were entered", r.stdout)
        self.assertIn(f"- `{name}`: {where}", r.stdout)


class PartsTests(unittest.TestCase):
    """M5 ships in parts: a plan `2026-12-13-m5a-monsters.md` and lanes of new names."""

    PLAN = ("# M5a plan\n\n## Global Constraints\n\nrules\n\n### Task S1: Monsters (Opus, lane `monsters`)\n\n"
            "**Files:** `crates/nethacked-sim/src/a.rs`.\n\n- [ ] do it\n")

    def run_brief(self, tmp, name):
        plan = Path(tmp) / name
        plan.write_text(self.PLAN)
        env = dict(os.environ, HOME=str(tmp))
        return subprocess.run([sys.executable, str(BRIEF), "--plan", str(plan), "--card", "S1", "--lane", "monsters",
                               "--model", "opus", "--base", "abc"], capture_output=True, text=True, cwd=REPO, env=env)

    def test_a_part_plan_and_a_new_lane(self):
        with tempfile.TemporaryDirectory() as tmp:
            sib = Path(tmp) / ".cache" / "nethacked-m5b" / "reports"
            sib.mkdir(parents=True)
            (sib / "S1.md").write_text("## Handoff for S1 monsters\n\nuse the table\n")
            r = self.run_brief(tmp, "2026-12-13-m5a-monsters.md")
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertIn("(M5A, lane `monsters`, Opus)", r.stdout)
            self.assertTrue((Path(tmp) / ".cache" / "nethacked-m5a" / "maps" / "S1.md").exists())
            self.assertIn("use the table", r.stdout)  # the handoff of another part of the milestone

    def test_the_handoff_of_the_card_before_comes_without_naming_this_card(self):
        with tempfile.TemporaryDirectory() as tmp:
            reports = Path(tmp) / "reports"
            reports.mkdir()
            (reports / "X0.md").write_text("gaps:\n* none\nhandoff:\n* the words are in mflags\n* the circles too\n")
            (reports / "X9.md").write_text("handoff:\n* nobody asked\n")
            (reports / "K1.md").write_text("handoff:\n- asked by hand\n")
            plan = Path(tmp) / "2026-12-13-m5a-monsters.md"
            plan.write_text(self.PLAN.replace("lane `monsters`)", "lane `monsters`, after X0)"))
            r = subprocess.run([sys.executable, str(BRIEF), "--plan", str(plan), "--card", "S1", "--lane", "monsters",
                                "--model", "opus", "--base", "abc", "--reports", str(reports), "--handoff", "K1"],
                               capture_output=True, text=True, cwd=REPO, env=dict(os.environ, HOME=tmp))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("the words are in mflags", r.stdout)
        self.assertIn("the circles too", r.stdout)
        self.assertIn("asked by hand", r.stdout)
        self.assertNotIn("nobody asked", r.stdout)

    def test_a_card_of_a_wave_gets_the_wave_preamble_and_no_other(self):
        text = ("# M5b plan\n\n## Global Constraints\n\nrules\n\n## Wave 1\n\nwave one shares a.rs\n\n"
                "### Task S1: Monsters (Opus, lane `monsters`)\n\n**Files:** `crates/nethacked-sim/src/a.rs`.\n\n- [ ] do it\n\n"
                "## Wave 2\n\nwave two shares b.rs\n\n### Task S2: More (Opus, lane `more`)\n\n- [ ] do more\n")
        with tempfile.TemporaryDirectory() as tmp:
            plan = Path(tmp) / "2026-12-13-m5b-monsters.md"
            plan.write_text(text)
            r = subprocess.run([sys.executable, str(BRIEF), "--plan", str(plan), "--card", "S1", "--lane", "monsters",
                                "--model", "opus", "--base", "abc"], capture_output=True, text=True, cwd=REPO,
                               env=dict(os.environ, HOME=tmp))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("The preamble of Wave 1", r.stdout)
        self.assertIn("wave one shares a.rs", r.stdout)
        self.assertNotIn("wave two shares b.rs", r.stdout)

    def test_a_plan_name_without_a_milestone_says_how_it_should_look(self):
        with tempfile.TemporaryDirectory() as tmp:
            r = self.run_brief(tmp, "monsters.md")
            self.assertEqual(r.returncode, 2)
            self.assertIn("-m<number>[<part letter>]-", r.stderr)


class MainBriefTests(unittest.TestCase):
    PLAN = "docs/superpowers/plans/2026-12-19-m5b-attacks.md"

    def run_plan(self, *args):
        return subprocess.run([sys.executable, str(BRIEF), "--plan", self.PLAN, "--card", "K0", *args],
                              capture_output=True, text=True, cwd=REPO)

    def test_main_brief_names_no_worktree(self):
        r = self.run_plan("--main", "--model", "sonnet")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("`MAIN`", r.stdout)
        self.assertNotIn("Worktree `", r.stdout)
        self.assertNotIn("branch `lane/", r.stdout)

    def test_lane_is_needed_without_main(self):
        self.assertNotEqual(self.run_plan("--model", "sonnet").returncode, 0)

    def test_every_brief_inlines_lane_ownership(self):
        # F1's card does not name the section, so only SECTIONS can put it in the brief
        for args in (("--main",), ("--lane", "tools")):
            r = subprocess.run([sys.executable, str(BRIEF), "--plan", self.PLAN, "--card", "F1", *args, "--model", "sonnet"],
                               capture_output=True, text=True, cwd=REPO)
            self.assertEqual(r.returncode, 0, r.stderr)
            self.assertIn("#### Lane ownership", r.stdout)

    def test_main_brief_lets_the_card_touch_its_files(self):
        r = subprocess.run([sys.executable, str(BRIEF), "--plan", self.PLAN, "--card", "Cw", "--main", "--model", "haiku"],
                           capture_output=True, text=True, cwd=REPO)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertNotIn("Do not touch `docs/status.md`, the parity tables", r.stdout)
        self.assertIn("apply_rows.py", r.stdout.split("## Rules")[1])
        self.assertIn("Commit in the main checkout", r.stdout)


if __name__ == "__main__":
    unittest.main()

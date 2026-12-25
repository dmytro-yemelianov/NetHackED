#!/usr/bin/env python3
"""Tests of scripts/plan/pipeline_metrics.py on synthetic agent transcripts."""
import datetime as dt
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("pipeline_metrics", REPO / "scripts" / "plan" / "pipeline_metrics.py")
pm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pm)
pm.read_sleeps = lambda: ()  # the machine's own log is never read by a test

T0 = dt.datetime(2026, 12, 12, 8, 0, tzinfo=dt.timezone.utc)


class Transcript:
    def __init__(self):
        self.lines, self.n = [], 0

    def at(self, minutes):
        return (T0 + dt.timedelta(minutes=minutes)).isoformat().replace("+00:00", "Z")

    def call(self, minute, name, inp):
        self.n += 1
        cid = f"toolu_{self.n}"
        self.lines.append({"type": "assistant", "timestamp": self.at(minute), "message": {
            "usage": {"output_tokens": 10}, "content": [{"type": "tool_use", "id": cid, "name": name, "input": inp}]}})
        return cid

    def result(self, minute, cid):
        self.lines.append({"type": "user", "timestamp": self.at(minute), "message": {
            "content": [{"type": "tool_result", "tool_use_id": cid, "content": "ok"}]}})

    def text(self, minute, body="done"):
        self.lines.append({"type": "assistant", "timestamp": self.at(minute), "message": {
            "usage": {"output_tokens": 5}, "content": [{"type": "text", "text": body}]}})

    def prompt(self, minute, body="go on"):
        self.lines.append({"type": "user", "timestamp": self.at(minute), "message": {"content": body}})

    def notify(self, minute, cid):
        self.lines.append({"type": "attachment", "timestamp": self.at(minute), "attachment": {
            "type": "queued_command", "prompt": f"<task-notification><tool-use-id>{cid}</tool-use-id></task-notification>"}})

    def msg(self, minute, mid, cw=0, cr=0, inp=1, out=10, content=None, lines=1, model="claude-sonnet-5-5", extra=None):
        """One assistant message with token usage, written as `lines` lines with the same id."""
        for _ in range(lines):
            self.lines.append({"type": "assistant", "timestamp": self.at(minute), "message": {
                "id": mid, "model": model,
                "usage": {"input_tokens": inp, "cache_creation_input_tokens": cw,
                          "cache_read_input_tokens": cr, "output_tokens": out, **(extra or {})},
                "content": content or [{"type": "text", "text": "ok"}]}})

    def error(self, minute, text, error):
        self.lines.append({"type": "assistant", "timestamp": self.at(minute), "isApiErrorMessage": True,
                           "error": error, "message": {"id": f"err{minute}", "model": "<synthetic>",
                                                       "usage": {"input_tokens": 0, "output_tokens": 0},
                                                       "content": [{"type": "text", "text": text}]}})

    def write(self, path):
        Path(path).write_text("\n".join(json.dumps(x) for x in self.lines))

    def analyse(self, sleeps=None):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "agent-x.jsonl"
            p.write_text("\n".join(json.dumps(x) for x in self.lines))
            return pm.analyse(str(p), sleeps=sleeps)


class Metrics(unittest.TestCase):
    def test_bash_edit_forms(self):
        yes = ["sed -i '' 's/a/b/' crates/x/src/lib.rs", "cat > crates/x/src/new.rs <<'EOF'\nfn a() {}\nEOF",
               "python3 - <<'EOF'\nfrom pathlib import Path\nPath('crates/x/src/a.rs').write_text('x')\nEOF",
               "perl -pi -e 's/a/b/' crates/x/src/a.rs", "printf 'x' | tee crates/x/src/a.rs", "echo x >> a.rs",
               "git apply fix.patch crates/x/src/a.rs", "cp /tmp/a.rs crates/x/src/a.rs"]
        no = ["cargo test -p x 2>&1 | tail -5", "grep -rn fn crates/x/src > /dev/null", "cargo clippy 2>&1 | head",
              "python3 - <<'EOF'\nprint(open('crates/x/src/a.rs').read())\nEOF", "git log --oneline | head -3",
              "sed -n '1,10p' crates/x/src/a.rs", "cat crates/x/src/a.rs", "cargo test 2>&1 | tee out.log",
              "cat docs/x.md > notes.md"]
        for c in yes:
            self.assertTrue(pm.bash_edits(c, rs_only=True), c)
        for c in no:
            self.assertFalse(pm.bash_edits(c, rs_only=True), c)

    def test_first_rs_edit_through_bash_and_edit_tool(self):
        t = Transcript()
        c = t.call(1, "Bash", {"command": "ls"})
        t.result(2, c)
        c = t.call(5, "Bash", {"command": "python3 - <<'EOF'\nopen('crates/a/src/x.rs','w').write('x')\nEOF"})
        t.result(6, c)
        c = t.call(8, "Edit", {"file_path": "/r/crates/a/src/y.rs"})
        t.result(9, c)
        r = t.analyse()
        self.assertEqual(r["to_first_rs_edit_min"], 4.0)
        t = Transcript()
        c = t.call(0, "Edit", {"file_path": "/r/docs/a.md"})
        t.result(1, c)
        self.assertIsNone(t.analyse()["to_first_rs_edit_min"])

    def test_sleep_gap_is_idle_and_not_in_first_edit_time(self):
        t = Transcript()
        c = t.call(1, "Bash", {"command": "ls"})
        t.result(2, c)
        t.text(3, "API Error: Can't reach the API server")
        t.prompt(153, "The network dropped")
        c = t.call(154, "Edit", {"file_path": "a.rs"})
        t.result(155, c)
        r = t.analyse()
        self.assertEqual(r["idle_min"], 150.0)
        self.assertEqual(r["wall_min"], 154.0)
        self.assertEqual(r["active_min"], 4.0)
        self.assertEqual(r["buckets_min"]["idle"], 150.0)
        self.assertEqual(r["to_first_rs_edit_min"], 3.0)

    def test_own_test_run_and_background_command_are_not_idle(self):
        t = Transcript()
        c = t.call(0, "Bash", {"command": "cargo test --workspace"})
        t.result(30, c)  # a 30 minute foreground test run
        b = t.call(31, "Bash", {"command": "bash scripts/check-all.sh", "run_in_background": True})
        t.result(31.1, b)
        t.text(60, "waiting")  # the agent thinks while the command runs
        t.notify(90, b)
        r = t.analyse()
        self.assertEqual(r["idle_min"], 0.0)
        t = Transcript()
        c = t.call(0, "Bash", {"command": "sleep 900"})
        t.result(15, c)
        self.assertEqual(t.analyse()["idle_min"], 15.0)

    def test_background_command_that_never_reports_does_not_hide_a_gap(self):
        t = Transcript()
        b = t.call(0, "Bash", {"command": "cargo test --workspace", "run_in_background": True})
        t.result(0.1, b)
        t.text(1, "API Error")
        t.prompt(121, "back")
        self.assertEqual(t.analyse()["idle_min"], 120.0)


    def test_tokens_are_counted_once_by_message_id(self):
        t = Transcript()
        t.msg(0, "m1", cw=1000, cr=0, inp=5, out=30, lines=3)  # one message, three lines
        t.msg(1, "m2", cw=100, cr=1000, inp=5, out=20)
        r = t.analyse()
        self.assertEqual((r["input_tokens"], r["cache_read_tokens"], r["cache_write_tokens"], r["output_tokens"]),
                         (10, 1000, 1100, 50))
        self.assertEqual(r["peak_context"], 1105)
        self.assertEqual(r["cache_rewrites"], 0)

    def test_full_cache_rewrite_after_a_12_minute_gap(self):
        t = Transcript()
        t.msg(0, "m1", cw=1000, cr=0)
        t.msg(1, "m2", cw=50, cr=1000, content=[{"type": "tool_use", "id": "toolu_a", "name": "Bash",
                                                  "input": {"command": "sleep 700"}}])
        t.result(13, "toolu_a")  # a 12 minute wait: the 5 minute cache is gone
        t.msg(13.1, "m3", cw=1200, cr=0)
        t.msg(14, "m4", cw=10, cr=1200)
        r = t.analyse()
        self.assertEqual(r["cache_rewrites"], 1)
        self.assertEqual(r["rewrite_gaps_min"], [12.0])
        self.assertEqual(r["peak_context"], 1211)

    def test_a_limit_gap_is_split_from_other_idle(self):
        t = Transcript()
        t.msg(0, "m1", cw=100)
        t.error(1, "You've hit your individual spend limit · resets 7:40pm", "rate_limit")
        t.prompt(181, "The usage limit stopped you; it is reset now. Continue.")
        t.msg(182, "m2", cw=100)
        r = t.analyse()
        self.assertEqual(r["idle_min"], 180.0)
        self.assertEqual(r["idle_by_cause_min"], {"limit": 180.0, "bg": 0.0, "msg": 0.0, "unexpl": 0.0, "sleep": 0.0})
        t = Transcript()  # a run of overloaded errors, then the agent goes on by itself
        t.msg(0, "m1", cw=100)
        t.error(1, "API Error: Overloaded", "overloaded")
        t.error(2, "API Error: Overloaded", "overloaded")
        t.msg(122, "m2", cw=100)
        self.assertEqual(t.analyse()["idle_by_cause_min"]["limit"], 120.0)

    def test_waiting_on_a_background_command_that_never_reports(self):
        t = Transcript()
        b = t.call(0, "Bash", {"command": "cargo test --workspace", "run_in_background": True})
        t.result(0.1, b)
        t.error(1, "API Error: Can't reach the API server", "server_error")
        t.msg(121, "m9", cw=1)
        r = t.analyse()
        self.assertEqual(r["idle_by_cause_min"]["bg"], 120.0)
        self.assertEqual(r["idle_by_cause_min"]["unexpl"], 0.0)

    def test_waiting_on_a_coordinator_message_and_unexplained(self):
        t = Transcript()
        t.text(0, "Done; waiting for the next card.")
        t.prompt(90, "Run card K3.")
        t.error(91, "API Error: Your computer went to sleep", "server_error")
        t.msg(200, "m1", cw=1)
        r = t.analyse()
        self.assertEqual(r["idle_by_cause_min"], {"limit": 0.0, "bg": 0.0, "msg": 90.0, "unexpl": 109.0, "sleep": 0.0})
        self.assertEqual(r["idle_min"], 199.0)

    def test_collect_finds_workflow_agents_and_the_main_session(self):
        with tempfile.TemporaryDirectory() as d:
            sess = Path(d) / "sess"
            (sess / "subagents" / "workflows" / "wf_1").mkdir(parents=True)
            (sess / "workflows").mkdir()
            (sess / "workflows" / "wf_1.json").write_text(json.dumps(
                {"script": "export const meta = {\n  name: 'gate2-review',\n}"}))
            a = Transcript()
            a.msg(0, "a1", cw=10)
            a.write(sess / "subagents" / "agent-aa.jsonl")
            (sess / "subagents" / "agent-aa.meta.json").write_text(json.dumps({"description": "M5 batch Turn"}))
            w = Transcript()
            w.msg(1, "w1", cw=20)
            w.msg(2, "w2", cw=20)
            w.write(sess / "subagents" / "workflows" / "wf_1" / "agent-bb.jsonl")
            (sess / "subagents" / "workflows" / "wf_1" / "agent-bb.meta.json").write_text(
                json.dumps({"description": "find:gear"}))
            m = Transcript()
            m.msg(0, "o1", cw=30)
            m.write(Path(d) / "sess.jsonl")
            rows = {r["desc"]: r for r in pm.collect(str(sess / "subagents"))}
            self.assertEqual(sorted(rows), ["M5 batch Turn", "gate2-review: find:gear", "orchestrator"])
            self.assertEqual(rows["gate2-review: find:gear"]["workflow"], "gate2-review")
            self.assertEqual(rows["orchestrator"]["cache_write_tokens"], 30)
            self.assertEqual(rows["gate2-review: find:gear"]["cache_write_tokens"], 40)
            self.assertEqual(len(pm.collect(str(sess / "subagents"), main=False)), 2)

    def test_since_cuts_a_transcript_and_keeps_the_orchestrator(self):
        with tempfile.TemporaryDirectory() as d:
            sess = Path(d) / "sess"
            (sess / "subagents").mkdir(parents=True)
            a = Transcript()
            a.msg(0, "a1", cw=10)
            a.write(sess / "subagents" / "agent-aa.jsonl")
            m = Transcript()
            m.msg(0, "o1", cw=30)
            m.msg(60, "o2", cw=7)
            m.write(Path(d) / "sess.jsonl")
            since = m.at(30)
            rows = {r["desc"]: r for r in pm.collect(str(sess / "subagents"), since=since)}
            self.assertEqual(sorted(rows), ["orchestrator"])  # the agent ended before the window
            self.assertEqual(rows["orchestrator"]["cache_write_tokens"], 7)
            self.assertGreaterEqual(rows["orchestrator"]["start"], since[:16])


PMSET = """\
2026-12-24 21:32:55 +0200 Sleep               \tEntering Sleep state due to 'Idle Sleep':TCPKeepAlive=active
2026-12-24 21:32:56 +0200 Wake Requests       \t[process=dasd request=SleepService]
2026-12-24 21:36:48 +0200 DarkWake            \tDarkWake from Deep Idle [CDNP]
2026-12-24 21:36:54 +0200 Sleep               \tEntering Sleep state due to 'Maintenance Sleep'
2026-12-24 23:50:07 +0200 Wake                \tWake from Hibernate [CDNVA]
2026-12-25 01:00:00 +0200 Sleep               \tEntering Sleep state due to 'Idle Sleep'
"""


class SleepTests(unittest.TestCase):
    def test_a_sleep_runs_to_a_full_wake_and_a_dark_wake_does_not_end_it(self):
        spans = pm.parse_pmset(PMSET)
        self.assertEqual([(a.isoformat(), b.isoformat()) for a, b in spans],
                         [("2026-12-24T21:32:55+02:00", "2026-12-24T23:50:07+02:00")])

    def slept(self, a, b):
        return [(T0 + dt.timedelta(minutes=a), T0 + dt.timedelta(minutes=b))]

    def test_the_slept_part_of_a_gap_is_its_own_cause(self):
        t = Transcript()
        t.text(0)
        t.text(100)
        r = t.analyse(sleeps=self.slept(10, 70))
        self.assertEqual(r["idle_by_cause_min"]["sleep"], 60.0)
        self.assertEqual(r["idle_by_cause_min"]["unexpl"], 40.0)
        self.assertEqual(r["idle_min"], 100.0)

    def test_sleep_is_idle_in_a_gap_that_a_command_explains(self):
        t = Transcript()
        c = t.call(0, "Bash", {"command": "cargo test -p x"})
        t.result(100, c)
        r = t.analyse(sleeps=self.slept(10, 70))
        self.assertEqual((r["idle_min"], r["active_min"]), (60.0, 40.0))
        self.assertEqual(r["buckets_min"]["tool:check:crate-tests"], 40.0)

    def test_a_machine_without_pmset_has_no_sleep(self):
        real = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(real)
        path, os.environ["PATH"] = os.environ.get("PATH", ""), ""
        try:
            self.assertEqual(real.read_sleeps(), ())
        finally:
            os.environ["PATH"] = path

    def test_until_cuts_a_transcript(self):
        lines = [json.dumps({"timestamp": f"2026-12-12T0{h}:00:00Z"}) for h in (7, 8, 9)]
        self.assertEqual(pm.after(lines, "2026-12-12T08", "2026-12-12T09"), lines[1:2])


class ByDayTests(unittest.TestCase):
    def setUp(self):
        self.old = os.environ.get("TZ")
        os.environ["TZ"] = "Etc/GMT-2"  # local time is UTC+2: T0 is 10:00 on 12 December
        time.tzset()

    def tearDown(self):
        if self.old is None:
            del os.environ["TZ"]
        else:
            os.environ["TZ"] = self.old
        time.tzset()

    def test_dollars_and_limit_minutes_per_local_day_and_a_gap_cut_at_midnight(self):
        t = Transcript()
        t.msg(780, "m1", cw=1_000_000, inp=0, out=0)  # 23:00 local, 12 December: 2.5 dollars
        t.error(781, "You've hit your individual spend limit · resets 7:40pm", "rate_limit")
        t.prompt(960, "The usage limit stopped you; it is reset now. Continue.")  # 01:00 on the 13th
        t.msg(961, "m2", cr=1_000_000, inp=0, out=0)  # 0.10 dollars
        with tempfile.TemporaryDirectory() as d:
            sub = Path(d) / "s" / "subagents"
            sub.mkdir(parents=True)
            t.write(sub / "agent-a.jsonl")
            out = subprocess.run([sys.executable, str(REPO / "scripts" / "plan" / "pipeline_metrics.py"),
                                  str(sub), "--no-main", "--by-day"], capture_output=True, text=True,
                                 env=dict(os.environ)).stdout
        self.assertIn("| 2026-12-12 | 2.50 | 59 |", out)
        self.assertIn("| 2026-12-13 | 0.10 | 120 |", out)
        self.assertIn("| total | 2.60 | 179 |", out)


class CostTests(unittest.TestCase):
    def analyse(self, t, run=None):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "agent-x.jsonl"
            t.write(p)
            return pm.analyse(str(p), run=run)

    def test_one_hour_and_five_minute_writes_are_priced_apart(self):
        t = Transcript()
        t.msg(0, "a", cw=1_000_000, inp=0, out=0,
              extra={"cache_creation": {"ephemeral_1h_input_tokens": 400_000, "ephemeral_5m_input_tokens": 600_000}})
        r = self.analyse(t)
        self.assertAlmostEqual(r["cost"][1], 0.6 * 2.5 + 0.4 * 4)
        t = Transcript()
        t.msg(0, "b", cw=1_000_000, inp=0, out=0)  # no cache_creation object: all 5 minutes
        self.assertAlmostEqual(self.analyse(t)["cost"][1], 2.5)

    def test_a_haiku_request_over_100k_costs_five_times(self):
        t = Transcript()
        t.msg(0, "a", cr=100_001, inp=0, out=0, model="claude-haiku-5-5")
        t.msg(1, "b", cr=100_000, inp=0, out=0, model="claude-haiku-5-5")
        r = self.analyse(t)
        self.assertAlmostEqual(r["cost"][2], 100_001 * 0.05 / 1e6 + 100_000 * 0.01 / 1e6)

    def test_an_unknown_model_stops_the_run_and_a_synthetic_one_is_skipped(self):
        t = Transcript()
        t.msg(0, "a", model="<synthetic>")
        self.assertEqual(self.analyse(t)["requests"], 0)
        t.msg(1, "b", model="gpt-9")
        with self.assertRaises(SystemExit) as e:
            self.analyse(t)
        self.assertEqual(e.exception.code, 2)

    def test_the_unknown_model_exits_2(self):
        with tempfile.TemporaryDirectory() as d:
            sub = Path(d) / "s" / "subagents"
            sub.mkdir(parents=True)
            t = Transcript()
            t.msg(0, "b", model="gpt-9")
            t.write(sub / "agent-x.jsonl")
            r = subprocess.run([sys.executable, str(REPO / "scripts/plan/pipeline_metrics.py"), str(sub)],
                               capture_output=True, text=True)
            self.assertEqual(r.returncode, 2)
            self.assertIn("gpt-9", r.stderr)

    def test_a_message_in_two_sessions_is_counted_once(self):
        with tempfile.TemporaryDirectory() as d:
            for s in ("a", "b"):
                sub = Path(d) / s / "subagents"
                sub.mkdir(parents=True)
                t = Transcript()
                t.msg(0, "same", cr=1_000_000, inp=0, out=0)
                if s == "b":
                    t.msg(1, "own", cr=1_000_000, inp=0, out=0)
                t.write(sub / "agent-x.jsonl")
            run = pm.Run()
            rows = pm.collect(str(Path(d) / "a" / "subagents"), main=False, run=run)
            rows += pm.collect(str(Path(d) / "b" / "subagents"), main=False, run=run)
            self.assertEqual(sum(r["requests"] for r in rows), 2)
            self.assertAlmostEqual(sum(r["dollars"] for r in rows), 2 * 0.1)
            self.assertEqual(run.dropped, 1)

    def test_a_compaction_and_two_tool_calls_in_one_request(self):
        t = Transcript()
        two = [{"type": "tool_use", "id": "u1", "name": "Read", "input": {}},
               {"type": "tool_use", "id": "u2", "name": "Read", "input": {}}]
        t.msg(0, "a", cr=100_000, inp=0, content=two[:1])
        t.msg(0, "a", cr=100_000, inp=0, content=two[1:])  # the transcript writes a block per line
        t.msg(1, "b", cr=60_000, inp=0)
        t.msg(2, "c", cr=70_000, inp=0)
        t.msg(3, "d", cr=40_000, inp=0)
        r = self.analyse(t)
        self.assertEqual(r["requests"], 4)
        self.assertEqual(r["compactions"], 2)  # 100k -> 60k, 70k -> 40k; 60k -> 70k is growth
        self.assertAlmostEqual(r["calls_per_request"], 0.5)
        self.assertEqual(r["first_ctx"], 100_000)

    def test_rewrite_dollars_by_gap(self):
        t = Transcript()
        t.msg(0, "a", cw=10, cr=0, inp=0, out=0, content=[{"type": "tool_use", "id": "u", "name": "Bash",
                                                            "input": {"command": "sleep 5000"}}])
        t.result(90, "u")
        t.msg(90.1, "b", cw=1_000_000, cr=0, inp=0, out=0)
        r = self.analyse(t)
        self.assertAlmostEqual(r["rewrite_cost"][">60 min"], 2.5)
        self.assertEqual(r["rewrite_cost"]["<5 min"], 0)


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests of scripts/plan/pipeline_metrics.py on synthetic agent transcripts."""
import datetime as dt
import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
spec = importlib.util.spec_from_file_location("pipeline_metrics", REPO / "scripts" / "plan" / "pipeline_metrics.py")
pm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pm)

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

    def analyse(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "agent-x.jsonl"
            p.write_text("\n".join(json.dumps(x) for x in self.lines))
            return pm.analyse(str(p))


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


if __name__ == "__main__":
    unittest.main()

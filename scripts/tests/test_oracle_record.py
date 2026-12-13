#!/usr/bin/env python3
"""Tests for scripts/oracle/record.py: seeds, the clock, @calls, @want checks.
The last test records a scenario twice in C and needs the built kit
(scripts/oracle/build.sh); it is skipped without it."""
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "scripts" / "oracle"))
import record  # noqa: E402


class SeedTests(unittest.TestCase):
    def test_name_seed_does_not_depend_on_the_platform_or_hash_randomisation(self):
        # SHA-256 of the name, not Python's hash()
        out = subprocess.run(
            [sys.executable, "-c", "import sys; sys.path.insert(0, 'scripts/oracle'); "
             "import record; print(record.name_seed('walk-room'))"],
            cwd=ROOT, capture_output=True, text=True,
            env=dict(os.environ, PYTHONHASHSEED="12345"))
        self.assertEqual(out.stdout.strip(), str(record.name_seed("walk-room")))

    def test_seed_of(self):
        meta = dict(record.META)
        self.assertEqual(record.seed_of(meta, "x", 1, 0), record.name_seed("x"))
        self.assertEqual(record.seed_of(meta, "x", 1, 2), record.name_seed("x") + 2)
        meta["seed"] = "50"
        self.assertEqual(record.seed_of(meta, "x-02", 2, 1), 50 + 1000 + 1)

    def test_now(self):
        self.assertEqual(record.epoch_of(""), record.epoch_of(record.DEFAULT_NOW))
        self.assertEqual(record.epoch_of("1970-01-02"), 86400)
        self.assertEqual(record.epoch_of("86400"), 86400)
        with self.assertRaises(record.RecordError):
            record.epoch_of("tomorrow")

    def test_unknown_call_is_refused(self):
        meta = dict(record.META, calls="m_move clone_mon")
        with self.assertRaises(record.RecordError):
            record.check_calls(meta, "x")
        record.check_calls(dict(record.META, calls="m_move onscary"), "x")


@unittest.skipUnless((record.DRIVER).exists(), "the oracle kit is not built")
class SameGameTwice(unittest.TestCase):
    def test_two_recordings_are_the_same_bytes(self):
        outs = []
        for _ in range(2):
            d = tempfile.mkdtemp(prefix="o6-")
            subprocess.run([sys.executable, str(ROOT / "scripts/oracle/record.py"), "walk-room"],
                           env=dict(os.environ, NETHACKED_OUT=d, TZ="Asia/Tokyo",
                                    USER="someone", PYTHONHASHSEED="9"),
                           check=True, capture_output=True)
            outs.append((Path(d) / "traces" / "walk-room.trace").read_bytes())
        self.assertEqual(outs[0], outs[1])


class StoredTraceTests(unittest.TestCase):
    """O6: every stored trace shows the subject its scenario names in `@want`."""

    def test_every_stored_trace_shows_its_subject(self):
        traces = sorted((ROOT / "tests" / "oracle" / "traces").glob("*.trace"))
        self.assertTrue(traces)
        for path in traces:
            with self.subTest(trace=path.name):
                record.check_subject(path)

    def test_every_monster_scenario_names_a_subject(self):
        # a scenario whose trace has a `# seed:` line is a monster trace of O5/O6
        missing = []
        for path in sorted((ROOT / "tests" / "oracle" / "traces").glob("*.trace")):
            name = record.scenario_of(path.stem)
            if name is None or "# seed:" not in path.read_text()[:4000]:
                continue
            meta, _ = record.expand(name, record.SCENARIOS / f"{name}.script")
            if not meta["want"]:
                missing.append(name)
        self.assertEqual(missing, [])


if __name__ == "__main__":
    unittest.main()

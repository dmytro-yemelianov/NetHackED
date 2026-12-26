#!/usr/bin/env python3
"""Tests for scripts/oracle/record.py: seeds, the clock, @calls, @want checks.
The last test records a scenario twice in C and needs the built kit
(scripts/oracle/build.sh); it is skipped without it."""
import os
import re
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


@unittest.skipUnless(record.DRIVER.exists() and (record.nhv.tree(ROOT) / "include").is_dir(),
                     "the oracle kit is not built, or no C tree")
class SameGameTwice(unittest.TestCase):
    def test_two_recordings_are_the_same_bytes(self):
        outs = []
        # the second account has an rc file that turns verbose off: C must not read it
        # (cfgfiles.c rcfile: the default file is found through HOME)
        home = tempfile.mkdtemp(prefix="q1-home-")
        (Path(home) / ".nethackrc").write_text("OPTIONS=!verbose,!safe_pet\n")
        for extra in ({}, {"HOME": home}):
            d = tempfile.mkdtemp(prefix="o6-")
            subprocess.run([sys.executable, str(ROOT / "scripts/oracle/record.py"), "walk-room"],
                           env=dict(os.environ, NETHACKED_OUT=d, TZ="Asia/Tokyo",
                                    USER="someone", PYTHONHASHSEED="9",
                                    # the kit stays where it was built: a HOME of the test's own
                                    # moved it (2026-12-20, `no driver at <home>/.cache/...`)
                                    NETHACKED_ORACLE=str(record.ORACLE), **extra),
                           check=True, capture_output=True)
            outs.append((Path(d) / "traces" / "walk-room.trace").read_bytes())
        self.assertEqual(outs[0], outs[1])


class FlagTests(unittest.TestCase):
    def test_every_bare_switch_of_a_scenario_is_known(self):
        unknown = {}
        for script in sorted(record.SCENARIOS.glob("*.script")):
            for line in script.read_text().splitlines():
                word = line.strip()
                if word.startswith("@") and " " not in word and word[1:] not in record.SWITCHES:
                    unknown.setdefault(word, script.stem)
        self.assertEqual(unknown, {})

    def test_a_bare_switch_of_the_driver_is_on(self):
        # M7c O2: `@forms` without a value read as "", so no scene told its fields
        with tempfile.TemporaryDirectory() as d:
            script = Path(d) / "s.script"
            for key in ("magic", "forms", "endgame", "nowizard"):
                script.write_text(f"@{key}\n")
                meta, _ = record.expand("s", script)
                self.assertTrue(meta[key], key)


class SubjectTests(unittest.TestCase):
    """GR29-12: the header's words are not the trace's subject."""

    def test_want_is_not_found_in_the_header(self):
        name = "pray-crown-wiz"
        with tempfile.TemporaryDirectory(prefix="y4-") as tmp:
            trace = Path(tmp) / f"{name}.trace"
            trace.write_text(f"# scenario: {name}\n# race: human\nmsg You are pleased.\n")
            with self.assertRaises(record.RecordError):
                record.check_subject(trace)
            trace.write_text(f"# scenario: {name}\nmsg Thou art the chosen.\n")
            record.check_subject(trace)

    def test_a_magic_trace_shows_its_subject_before_the_death_she_outlives(self):
        name = "l1-swallowed"
        hero = "hero spells=[]\n"
        died = "msg OK, so you don't die.\n"
        wanted = "msg You can't leash the purple worm from inside.\n"
        with tempfile.TemporaryDirectory(prefix="f2-") as tmp:
            trace = Path(tmp) / f"{name}.trace"
            trace.write_text(hero + died + wanted)
            with self.assertRaises(record.RecordError):
                record.check_subject(trace)
            trace.write_text(hero + wanted + died)
            record.check_subject(trace)


class RetryTests(unittest.TestCase):
    """Q1 (GR5-21): only a missed `@want` takes the next seed."""

    def run_with(self, error, want=False):
        calls = []

        def fake(name, trace, meta, items, seed=None):
            calls.append(seed)
            if not want:
                raise error
            return []

        saved = record.run_driver, record.TRACES, record.build_trace
        record.run_driver, record.TRACES = fake, Path(tempfile.mkdtemp(prefix="q1-"))
        record.build_trace = lambda *a: "no want here"
        try:
            with self.assertRaises(record.RecordError):
                record.record("walk-room")
        finally:
            record.run_driver, record.TRACES, record.build_trace = saved
        return calls

    def test_a_driver_failure_does_not_take_the_next_seed(self):
        self.assertEqual(len(self.run_with(record.RecordError("driver exit 4: !! timeout"))), 1)

    def test_a_missed_want_takes_the_next_seed(self):
        meta, _ = record.expand("walk-room", record.SCENARIOS / "walk-room.script")
        tries = self.run_with(record.RecordError("x"), want=True)
        self.assertEqual(len(tries), int(meta["retry"]))


class ScriptHashTests(unittest.TestCase):
    """A trace whose header has `script-hash` was made from the script of today."""

    def test_every_hashed_trace_matches_its_scenario(self):
        stale, hashed = [], 0
        for path in sorted((ROOT / "tests" / "oracle" / "traces").glob("*.trace")):
            found = re.search(r"^# script-hash: (\w+)$", path.read_text()[:8000], re.M)
            name = record.scenario_of(path.stem)
            if found and name:
                hashed += 1
                if found.group(1) != record.script_hash(name):
                    stale.append(name)
        self.assertTrue(hashed)
        self.assertEqual(stale, [], "record these again")

    def hash_of(self, script, lua="des.level_flags()\n"):
        with tempfile.TemporaryDirectory() as tmp:
            Path(tmp, "h.script").write_text(script)
            Path(tmp, "h.lua").write_text(lua)
            saved, record.SCENARIOS = record.SCENARIOS, Path(tmp)
            try:
                return record.script_hash("h")
            finally:
                record.SCENARIOS = saved

    def test_comments_and_the_want_line_do_not_count(self):
        plain = self.hash_of("@turns\nkey l\n")
        self.assertEqual(plain, self.hash_of("; new\n@turns\n@want You\nkey l\n",
                                             "-- new\ndes.level_flags()\n"))
        self.assertNotEqual(plain, self.hash_of("@turns\nkey h\n"))
        self.assertNotEqual(plain, self.hash_of("@turns\nkey l\n", "des.map()\n"))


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


class LooseWantTests(unittest.TestCase):
    """A `@want` that other traces meet too proves nothing about its own."""

    SAMPLE = ROOT / "scripts" / "tests" / "oracle_want_sample.txt"
    # Scenes whose stored trace does not show what they are named for, so no line can say it.
    # Each needs a new script and recording; take its entry out with it.
    NOT_SHOWN = {
        "poly-states-engulfed": "the hero is never engulfed",
        "potion-breathe-were-blessed-werejackal": "no run shows the vapour reach her",
        "potion-breathe-were-blessed-werewolf": "no run shows the vapour reach her",
        "potion-breathe-were-cursed-werejackal": "the three runs share no event",
        "tele-T-trap": "^T answers that she does not know the spell",
        "lt-water": "she stops at the edge and never steps in",
        "lt-water-candle": "she stops at the edge and never steps in",
        "tn-trapped-2": "the tin does not explode",
        "tn-trapped-3": "the tin does not explode",
        "potion-breathe-gremlin": "the vapour never reaches her",
    }

    # the fields only an `@forms` recording prints (orcforms.h): a scene without the
    # switch never sees them, so its `@want` is not measured against them
    FORMS = re.compile(r" (?:unweapon|ucreamed|ugallop|hitmon|snickersnee_turn|hero_seq|"
                       r"stethoscope_seq|bcrestriction|trapinfo|leader_m_id|leader_is_dead|"
                       r"got_thanks|qcompleted)=\S+")

    def halves(self):
        """The sample: traces of the newest kit and earlier ones, each under its own `#` line."""
        halves = []
        for line in self.SAMPLE.read_text().splitlines():
            if line in ("# wave M7c", "# earlier"):
                halves.append({})
            elif line and not line.startswith("#"):
                path = ROOT / "tests" / "oracle" / "traces" / f"{line}.trace"
                halves[-1][line] = record.body_of(path.read_text())
        return halves

    def test_no_want_is_met_by_a_quarter_of_the_sample(self):
        halves = self.halves()
        self.assertEqual([len(half) for half in halves], [60, 60])
        loose = {}
        for script in sorted(record.SCENARIOS.glob("*.script")):
            meta = record.expand(script.stem, script)[0]
            want = meta["want"]
            if not want:
                continue
            pattern = re.compile(want, re.M | re.S)
            # A pattern of lookaheads holds at the start or nowhere: do not try every position.
            anchored = want.startswith(("\\A", "(?=.*"))
            meets = pattern.match if anchored else pattern.search
            for half in halves:
                others = [b for s, b in half.items() if record.scenario_of(s) != script.stem]
                if not meta["forms"]:
                    others = [self.FORMS.sub("", body) for body in others]
                share = sum(1 for body in others if meets(body)) / len(others)
                if share > 0.25:
                    loose[script.stem] = f"{share:.0%} of other traces meet {want}"
                    break
        new = [f"{name}: {why}" for name, why in loose.items() if name not in self.NOT_SHOWN]
        self.assertEqual(new, [], "\n".join(new))
        self.assertEqual(sorted(set(self.NOT_SHOWN) - set(loose)), [], "no longer loose")


class CompactTests(unittest.TestCase):
    def test_no_hashed_run_holds_getbones_and_the_games_draws(self):
        text = ("rng rn2(100)=1 @obj_resists zap.c:1\n"
                "rng rn2(3)=0 @getbones bones.c:2\n"
                "rng rn2(5)=2 @makelevel mklev.c:3\n")
        out = record.levels.compact(text, 0).splitlines()
        self.assertEqual([ln.split()[1][:5] for ln in out],
                         ["drawh", "rn2(3", "drawh"])

    def test_a_hashed_run_hashes_a_draw_through_a_pointer_as_rn2(self):
        lines = [record.levels.compact(f"rng {f}(5)=1 @? ?:0\n", 0)
                 for f in ("RND", "rn2")]
        self.assertEqual(lines[0], lines[1])

    def test_a_hashed_run_has_a_short_hash_of_every_draw(self):
        text = "".join(f"rng rn2(5)={i} @makelevel mklev.c:3\n"
                       for i in (1, 2))
        line = record.levels.compact(text, 0).strip()
        each = line.split(" each=")[1]
        self.assertEqual(len(each), 4)
        self.assertNotEqual(each[:2], each[2:])
        self.assertEqual(each[:2], record.levels.short("rn2(5)=1\n"))


class TerrainSubjects(unittest.TestCase):
    """O1 (M6a): `@nowizard` leaves C's own behaviour in the teleport traces."""

    def lines(self, name, tag):
        text = (ROOT / "tests" / "oracle" / "traces" / f"{name}.trace").read_text()
        return [ln for ln in text.splitlines() if ln.startswith(tag + " ")]

    def test_a_forbidden_teleport_meets_the_mysterious_force(self):
        self.assertIn("msg A mysterious force prevents you from teleporting!",
                      self.lines("tele-forbidden", "msg"))

    def test_a_random_teleport_asks_nothing_but_the_scroll(self):
        asked = self.lines("tele-random", "ask")
        self.assertTrue(asked)
        for ln in asked:
            self.assertTrue(ln.startswith("ask What do you want to read?"), ln)


class HeaderTests(unittest.TestCase):
    def test_every_header_tells_the_flags_of_the_included_libraries_too(self):
        wrong = []
        for trace in sorted((ROOT / "tests" / "oracle" / "traces").glob("*.trace")):
            with open(trace, errors="replace") as f:
                head = dict(ln[2:].rstrip("\n").split(": ", 1) for ln in f
                            if ln.startswith("# ") and ": " in ln)
            setup = record.SCENARIOS / head.get("setup", "none")
            if not setup.is_file() or "debug_flags" not in head:
                continue
            text = record.include_libs(setup.read_text())
            if head["debug_flags"] != record.debug_flags(text):
                wrong.append(trace.name)
        self.assertEqual(wrong, [])


if __name__ == "__main__":
    unittest.main()

#!/usr/bin/env python3
"""Tests for scripts/check-lane.py and scripts/ci_steps.py (no cargo, no git needed)."""
# reads: crates/
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ci_steps  # noqa: E402
import importlib.util  # noqa: E402

spec = importlib.util.spec_from_file_location("check_lane", Path(__file__).resolve().parents[1] / "check-lane.py")
cl = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cl)

WS = {
    "t": {"dir": "crates/t", "deps": set()},
    "sim": {"dir": "crates/sim", "deps": {"t"}},
    "agent": {"dir": "crates/agent", "deps": {"sim"}},
    "i18n": {"dir": "crates/i18n", "deps": set()},
    "wasm": {"dir": "crates/wasm", "deps": {"agent", "i18n"}},
    "pack": {"dir": "crates/pack", "deps": set()},   # sim is only a dev-dependency of pack: listed in deps too
}
WS["pack"]["deps"] = {"sim"}

WORKFLOW = """jobs:
  verify-lean:
    steps:
      - run: lake build
  fmt:
    steps:
      - run: cargo fmt --all --check
      - run: git fetch origin main --depth=1
      - run: python3 scripts/x.py --check
  test:
    steps:
      - uses: actions/checkout@v4
      - run: cargo test --workspace --exclude py --locked
      - name: Pack
        run: |
          cargo run -p pack --locked -- validate a
          rm a.nhpack
"""


class Steps(unittest.TestCase):
    def test_parser(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "w.yml"
            p.write_text(WORKFLOW)
            s = ci_steps.steps(p)
        self.assertEqual([x["name"] for x in s], ["cargo fmt --all --check", "python3 scripts/x.py --check",
                                                  "cargo test --workspace --exclude", "Pack"])
        self.assertTrue(s[2]["slow"])
        self.assertIn("rm a.nhpack", s[3]["cmd"])

    def test_the_real_workflow_has_the_steps_check_all_lists(self):
        names = [x["name"] for x in ci_steps.steps(Path(__file__).resolve().parents[2] / cl.WORKFLOW)]
        self.assertIn("cargo fmt --all --check", names)
        self.assertIn("Validate, build and simulate example rule pack", names)


class Packages(unittest.TestCase):
    def affected(self, files):
        with mock.patch.object(cl, "references", return_value=set()):
            return cl.plan_packages(WS, files)

    def test_dependents_are_transitive(self):
        aff, _, why = self.affected(["crates/t/src/lib.rs"])
        self.assertEqual(aff, {"t", "sim", "agent", "wasm", "pack"})
        self.assertIsNone(why)

    def test_leaf_with_one_dependent(self):
        self.assertEqual(self.affected(["crates/i18n/src/lib.rs"])[0], {"i18n", "wasm"})

    def test_root_files_take_everything_and_say_so(self):
        for f in ("Cargo.lock", "Cargo.toml", "rust-toolchain.toml", ".cargo/config.toml"):
            aff, _, why = self.affected([f])
            self.assertEqual(aff, set(WS))
            self.assertIn(f, why)

    def test_docs_and_scripts_touch_no_crate(self):
        aff, _, why = self.affected(["docs/x.md", "scripts/a.py", "README.md"])
        self.assertEqual((aff, why), (set(), None))

    def test_unknown_place_takes_everything(self):
        aff, _, why = self.affected(["mystery/file.bin"])
        self.assertEqual(aff, set(WS))
        self.assertIn("cannot be decided", why)

    def test_a_data_file_goes_to_the_crates_that_name_it(self):
        with mock.patch.object(cl, "references", return_value={"sim"}):
            aff, _, _ = cl.plan_packages(WS, ["data/nethack-5.0/monsters.toml"])
        self.assertEqual(aff, {"sim", "agent", "wasm", "pack"})

    def test_nested_package_dir_wins(self):
        ws = dict(WS, inner={"dir": "crates/sim/inner", "deps": set()})
        self.assertEqual(cl.owner(ws, "crates/sim/inner/src/a.rs"), "inner")
        self.assertEqual(cl.owner(ws, "crates/sim/src/a.rs"), "sim")


class Narrow(unittest.TestCase):
    def test_workspace_becomes_packages_and_exclude_is_honoured(self):
        cmd = "cargo test --workspace --exclude py --locked"
        self.assertEqual(cl.narrow(cmd, {"a", "b", "py"}, False), "cargo test -p a -p b --locked")
        self.assertIsNone(cl.narrow(cmd, {"py"}, False))

    def test_everything_keeps_the_ci_command(self):
        cmd = "cargo clippy --workspace --all-targets --locked -- -D warnings"
        self.assertEqual(cl.narrow(cmd, {"a"}, True), cmd)

    def test_other_lines_stay(self):
        self.assertEqual(cl.narrow("echo hi", set(), False), "echo hi")


class Plan(unittest.TestCase):
    def plan(self, files):
        steps = ci_steps.steps(self._wf)
        with mock.patch.object(cl, "references", return_value=set()):
            return cl.build_plan(files, WS, steps)[3]

    def setUp(self):
        self._d = tempfile.TemporaryDirectory()
        self._wf = Path(self._d.name) / "w.yml"
        self._wf.write_text(WORKFLOW)

    def tearDown(self):
        self._d.cleanup()

    def actions(self, files):
        return {p["name"]: p["action"] for p in self.plan(files)}

    def test_pack_step_follows_the_pack_package(self):
        self.assertEqual(self.actions(["crates/i18n/a.rs"])["Pack"], "skip")
        self.assertEqual(self.actions(["crates/t/a.rs"])["Pack"], "run")

    def test_script_steps_run_always_and_cargo_steps_follow_the_set(self):
        a = self.actions(["docs/x.md"])
        self.assertEqual(a["python3 scripts/x.py --check"], "run")
        self.assertEqual(a["cargo test --workspace --exclude"], "skip")

    def test_a_script_test_that_reads_the_crates_follows_them(self):
        steps = [{"name": n, "cmd": f"python3 scripts/tests/test_{n}.py"} for n in ("c_rust_map", "apply_rows")]
        with mock.patch.object(cl, "references", return_value=set()):
            def actions(files):
                return [p["action"] for p in cl.build_plan(files, WS, steps)[3][:2]]
            self.assertEqual(actions(["crates/t/a.rs"]), ["run", "skip"])
            self.assertEqual(actions(["docs/x.md"]), ["skip", "skip"])
            self.assertEqual(actions(["scripts/x.py"]), ["run", "run"])

    def test_the_handbook_data_alone_runs_the_tests_that_compare_it(self):
        # the real crates: their sources name the folder, which is how it is found
        ws = {n: {"dir": f"crates/{n}", "deps": set()} for n in ("nethacked-handbook", "nethacked-types")}
        steps = [{"name": "test", "cmd": "cargo test --workspace --locked"}]
        for f in ("counts.json", "words.json", "ways.json", "items.json"):
            step = cl.build_plan([f"web/handbook/data/{f}"], ws, steps)[3][0]
            self.assertEqual((step["action"], step["cmd"]), ("run", "cargo test -p nethacked-handbook --locked"), f)


if __name__ == "__main__":
    unittest.main()

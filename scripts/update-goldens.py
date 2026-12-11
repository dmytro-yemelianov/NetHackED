#!/usr/bin/env python3
"""Rewrite the golden fingerprints of crates/nethacked-agent/tests/golden_determinism.rs.

  update-goldens.py            run the test, rewrite EXPECTED_RUNS / EXPECTED_LOGS / EXPECTED_COMBAT
  update-goldens.py --check    only report what would change (exit 1 if anything would)
  update-goldens.py --output F read the failure output of a test run from file F instead of running it

The actual values come from the `assert_eq!` failure of each family's test (left = actual).
Prints `family: old -> new` per changed value; exit 0 when nothing changed.
Standard library only.
"""
import argparse
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
TEST_FILE = "crates/nethacked-agent/tests/golden_determinism.rs"
CMD = ["cargo", "test", "-p", "nethacked-agent", "--test", "golden_determinism", "--locked"]
FAMILIES = {  # const -> (test name, short family name)
    "EXPECTED_RUNS": ("golden_vanilla_runs_are_unchanged", "runs"),
    "EXPECTED_LOGS": ("golden_vanilla_event_logs_are_unchanged", "logs"),
    "EXPECTED_COMBAT": ("golden_vanilla_bestiary_combat_is_unchanged", "combat"),
}


def group(n):
    s = str(n)
    parts = []
    while len(s) > 3:
        parts.insert(0, s[-3:])
        s = s[:-3]
    return "_".join([s] + parts)


def parse_output(text):
    """Failure output -> {const: [actual values]} for every family whose assert_eq failed."""
    out = {}
    for const, (test, _) in FAMILIES.items():
        m = re.search(rf"---- {test} stdout ----\n(.*?)(?=\n---- |\n\nfailures:|\Z)", text, re.S)
        if not m:
            continue
        left = re.search(r"left:\s*\[([\d,\s]*)\]", m.group(1))
        if left:
            out[const] = [int(x) for x in re.findall(r"\d+", left.group(1))]
    return out


def parse_consts(src):
    """-> {const: (span of the array body, [values])}."""
    out = {}
    for const in FAMILIES:
        m = re.search(rf"const {const}: \[u64; (\d+)\] = \[\n(.*?)\];", src, re.S)
        if m:
            vals = [int(x.replace("_", "")) for x in re.findall(r"\d[\d_]*", m.group(2))]
            out[const] = (m.span(2), vals)
    return out


def rewrite(src, actual):
    """-> (new source, [(family, index, old, new)])."""
    consts = parse_consts(src)
    changes, edits = [], []
    for const, new in actual.items():
        if const not in consts:
            continue
        span, old = consts[const]
        if len(new) != len(old):
            raise SystemExit(f"{const}: the test has {len(new)} values, the file {len(old)}; change the array length by hand")
        if new == old:
            continue
        fam = FAMILIES[const][1]
        changes += [(fam, i, o, n) for i, (o, n) in enumerate(zip(old, new)) if o != n]
        edits.append((span, "".join(f"    {group(n)},\n" for n in new)))
    for (a, b), body in sorted(edits, reverse=True):
        src = src[:a] + body + src[b:]
    return src, changes


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--check", action="store_true", help="only report")
    ap.add_argument("--output", help="a saved test output to parse instead of running cargo")
    ap.add_argument("--root", default=str(REPO), help="the tree to work in (default: this repo)")
    a = ap.parse_args(argv)
    root = Path(a.root)
    path = root / TEST_FILE
    if a.output:
        text = Path(a.output).read_text()
    else:
        p = subprocess.run(CMD, cwd=root, capture_output=True, text=True)
        text = p.stdout + p.stderr
        if p.returncode and not parse_output(text):
            sys.stderr.write(text[-3000:])
            print("the test failed without a parseable assert_eq failure", file=sys.stderr)
            return 2
    src = path.read_text()
    new_src, changes = rewrite(src, parse_output(text))
    for fam, i, o, n in changes:
        print(f"{fam}[{i}]: {group(o)} -> {group(n)}")
    if changes and not a.check:
        path.write_text(new_src)
    return 1 if changes and a.check else 0


if __name__ == "__main__":
    sys.exit(main())

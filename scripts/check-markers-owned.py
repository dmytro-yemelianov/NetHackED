#!/usr/bin/env python3
"""A `not modelled` / `not ported` comment that a diff adds names an owner (GR11-2, GR11-3).

  check-markers-owned.py [--root DIR] [--plan PLAN] [--base REV] [--baseline FILE] [--check]

A marker is a plain `//` comment line (not `///` or `//!`) of crates/**/*.rs that says `not modelled` or `not ported`. Its owner is
named in that line or in the comment lines right after it: an F, GR or T row of docs/findings.md
(`F183`, `GR11-2`, `T3`), a card of the newest plan (`### Task S9:`), or a later milestone (M5c to M8).
Two rules: (1) a marker added since REV names an owner; REV is --base, else $CHECK_BASE (check-lane.py
sets it to the lane's base), else the last `*-gate-*` tag (none: this rule is skipped);
(2) the markers without an owner (the baseline) do not grow: scripts/markers-owned-baseline.txt holds
their count. --check exits 1 on a finding. Standard library only.
"""
import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
MARK = re.compile(r"(?<![/!])//(?![/!]).*\bnot (?:modelled|ported)\b", re.I)
COMMENT = re.compile(r"^\s*//(?![/!])")
TASK = re.compile(r"^### Task ([A-Za-z0-9-]+):", re.M)
FIXED_OWNER = r"F\d+|GR\d+(?:-\d+)?|T\d+|M5c|M[678]"


def owner_rx(plan_text):
    cards = "|".join(sorted({re.escape(c) for c in TASK.findall(plan_text)}, key=len, reverse=True))
    return re.compile(rf"\b(?:{FIXED_OWNER}{'|' + cards if cards else ''})\b")


def markers(path, rx):
    """[(line number, owned)] of the markers of one Rust file."""
    lines = path.read_text(errors="replace").splitlines()
    out = []
    for i, ln in enumerate(lines):
        if MARK.search(ln):
            block = [ln]
            for nxt in lines[i + 1:]:
                if not COMMENT.match(nxt):
                    break
                block.append(nxt)
            out.append((i + 1, bool(rx.search(" ".join(block)))))
    return out


def rust_files(root):
    return sorted((root / "crates").rglob("*.rs"))


def last_gate_tag(root):
    p = subprocess.run(["git", "tag", "--list", "*-gate-*", "--sort=v:refname"], cwd=root, capture_output=True, text=True)
    tags = p.stdout.split()
    return tags[-1] if tags else None


def added_lines(root, base):
    """{file: set of added line numbers} of the .rs files under crates/ changed since BASE (working tree included)."""
    p = subprocess.run(["git", "diff", "-U0", "--no-renames", base, "--", "crates"], cwd=root, capture_output=True, text=True)
    out, cur = {}, None
    for ln in p.stdout.splitlines():
        if ln.startswith("+++ b/"):
            cur = ln[6:] if ln.endswith(".rs") else None
        elif ln.startswith("@@") and cur:
            m = re.search(r"\+(\d+)(?:,(\d+))?", ln)
            start, n = int(m.group(1)), int(m.group(2) or 1)
            out.setdefault(cur, set()).update(range(start, start + n))
    return out


def find(root, plan=None, base=None):
    """(unowned markers added since base [(file, line)], count of unowned markers, base used)."""
    root = Path(root)
    plan = Path(plan) if plan else sorted((root / "docs/superpowers/plans").glob("*.md"))[-1]
    rx = owner_rx(plan.read_text())
    base = base or os.environ.get("CHECK_BASE") or last_gate_tag(root)
    added = added_lines(root, base) if base else {}
    new, total = [], 0
    for p in rust_files(root):
        rel = str(p.relative_to(root))
        for line, owned in markers(p, rx):
            if owned:
                continue
            total += 1
            if line in added.get(rel, ()):
                new.append((rel, line))
    return new, total, base


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--root", default=str(ROOT))
    ap.add_argument("--plan")
    ap.add_argument("--base")
    ap.add_argument("--baseline")
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args(argv)
    new, total, base = find(a.root, a.plan, a.base)
    bl = Path(a.baseline) if a.baseline else Path(a.root) / "scripts/markers-owned-baseline.txt"
    limit = int(next((x for x in bl.read_text().split("\n") if x.strip().isdigit()), "0")) if bl.is_file() else 0
    bad = 0
    for f, line in new:
        bad += 1
        print(f"{f}:{line}: a marker added since {base} names no owner (an F, GR or T row, a card of the plan, or M5c to M8)")
    if total > limit:
        bad += 1
        print(f"{total} markers without an owner, the baseline is {limit}: a marker is new; name its owner")
    print(f"check-markers-owned: {bad} problem(s), {total} without an owner (baseline {limit}), base {base or 'none'}")
    return 1 if (bad and a.check) else 0


if __name__ == "__main__":
    sys.exit(main())

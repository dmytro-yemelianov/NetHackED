#!/usr/bin/env python3
"""A `not modelled` / `not ported` comment that a diff adds names an owner (GR11-2, GR11-3).

  check-markers-owned.py [--root DIR] [--plan PLAN] [--base REV] [--baseline FILE] [--check]

A marker is a plain `//` comment line (not `///` or `//!`) of crates/**/*.rs that says `not modelled` or `not ported`. Its owner is
named in that line or in the comment lines right after it: an F, GR or T row of docs/findings.md
(`F183`, `GR11-2`, `T3`), a card of the newest plan (`### Task S9:`), or a later milestone (M6a to M8).
Two rules: (1) a marker added since REV names an owner; REV is --base, else $CHECK_BASE (check-lane.py
sets it to the lane's base), else the nearest `*-gate-*` or release `v*` tag that HEAD reaches (a
release closes its milestone's gates, so M5b's last gate tag is not M5c's base; none: this rule is skipped);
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
sys.path.insert(0, str(HERE / "plan"))
from marker_defs import MARKER_RE, owner_rx as _owner_rx  # one definition with call_tree.py (GR12-20)

MARK = re.compile(r"(?<![/!])//(?![/!]).*\b" + MARKER_RE.pattern + r"\b", re.I)
COMMENT = re.compile(r"^\s*//(?![/!])")
TASK = re.compile(r"^### Task ([A-Za-z0-9-]+):", re.M)
def owner_rx(plan_text):
    return _owner_rx(TASK.findall(plan_text))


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


def last_base_tag(root):
    """The nearest gate or release tag that HEAD reaches, else None."""
    p = subprocess.run(["git", "describe", "--tags", "--abbrev=0", "--match", "*-gate-*", "--match", "v[0-9]*", "HEAD"],
                       cwd=root, capture_output=True, text=True)
    return p.stdout.strip() or None if p.returncode == 0 else None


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
    base = base or os.environ.get("CHECK_BASE") or last_base_tag(root)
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
        print(f"{f}:{line}: a marker added since {base} names no owner (an F, GR or T row, a card of the plan, or M6a to M8)")
    if total > limit:
        bad += 1
        print(f"{total} markers without an owner, the baseline is {limit}: a marker is new; name its owner")
    print(f"check-markers-owned: {bad} problem(s), {total} without an owner (baseline {limit}), base {base or 'none'}")
    return 1 if (bad and a.check) else 0


if __name__ == "__main__":
    sys.exit(main())
